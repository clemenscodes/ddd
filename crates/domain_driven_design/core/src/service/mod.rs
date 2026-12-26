mod synchronous_service;

use crate::aggregate_root::AggregateRoot;
use crate::application_service::ApplicationService;
use crate::command::Command;
use crate::dispatch::Dispatch;
use crate::entity::Entity;
use crate::repository::{Repository, RepositoryError};
use core::future::Future;

pub use synchronous_service::SynchronousService;

type ServiceError<ServiceType, Aggregate> = RepositoryError<
    <Aggregate as Entity>::Identity,
    <<ServiceType as Service<Aggregate>>::Repository as Repository<Aggregate>>::RepositoryError,
>;

pub trait Service<Aggregate: AggregateRoot>: ApplicationService {
    type Repository: Repository<Aggregate>;

    fn repository(&self) -> &Self::Repository;

    fn try_dispatch_command<CommandType>(
        &self,
        dispatch: Dispatch<Aggregate::Identity, CommandType>,
    ) -> impl Future<Output = Result<CommandType::Outcome, ServiceError<Self, Aggregate>>> + Send
    where
        Self: Sync,
        Self::Repository: Sync,
        Aggregate::Identity: Send,
        CommandType: Command<Aggregate> + Send + 'static,
        CommandType::Outcome: Send + 'static,
    {
        async move {
            let repository = self.repository();
            repository.try_change_aggregate(dispatch).await
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::aggregate_root::tests::fixture::Aggregate;
    use crate::identifier::tests::fixture::Identity;
    use crate::repository::Aggregates;
    use crate::repository::Identities;
    use crate::repository::tests::fixture::ChannelRepository;
    use crate::repository::tests::fixture::ErrorRepository;
    use crate::repository::tests::fixture::RequestError;
    use crate::repository::tests::helper::poll_future;

    pub(crate) mod fixture {
        use crate::aggregate_root::tests::fixture::Aggregate;
        use crate::application_service::ApplicationService;
        use crate::change::Change;
        use crate::entity::Entity;
        use crate::layer::ApplicationLayer;
        use crate::layer::Layer;
        use crate::repository::Repository;

        #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Copy, Default)]
        pub(crate) struct Command;

        impl Layer for Command {
            type Layer = ApplicationLayer;
        }

        impl crate::command::Command<Aggregate> for Command {
            type Outcome = u32;

            fn change_aggregate(self, repository_aggregate: Aggregate) -> Change<Aggregate, u32> {
                let identity = *repository_aggregate.identity();
                let value_object = repository_aggregate.value_object() + 1;
                let aggregate = Aggregate::from((identity, value_object));
                Change::from((aggregate, value_object))
            }
        }

        #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Copy, Default)]
        pub(crate) struct Service<RepositoryType> {
            repository: RepositoryType,
        }

        impl<RepositoryType> From<RepositoryType> for Service<RepositoryType> {
            fn from(repository: RepositoryType) -> Self {
                Self { repository }
            }
        }

        impl<RepositoryType> Layer for Service<RepositoryType> {
            type Layer = ApplicationLayer;
        }

        impl<RepositoryType> ApplicationService for Service<RepositoryType> {}

        impl<RepositoryType: Repository<Aggregate>> crate::service::Service<Aggregate>
            for Service<RepositoryType>
        {
            type Repository = RepositoryType;

            fn repository(&self) -> &Self::Repository {
                match self {
                    Self { repository } => repository,
                }
            }
        }
    }

    pub(crate) mod helper {
        use alloc::boxed::Box;
        use core::array;
        use core::future::Future;
        use core::iter;
        use core::task::Context;
        use core::task::Poll;
        use core::task::Waker;

        pub(crate) fn poll_futures<FutureType: Future, const COUNT: usize>(
            futures: [FutureType; COUNT],
        ) -> [FutureType::Output; COUNT] {
            let waker = Waker::noop();
            let mut context = Context::from_waker(waker);
            let mut pins = futures.map(Box::pin);
            let mut outputs: [Option<FutureType::Output>; COUNT] = array::from_fn(|_| None);
            while outputs.iter().any(Option::is_none) {
                for (pin, output) in iter::zip(&mut pins, &mut outputs) {
                    if output.is_none() {
                        let poll = pin.as_mut().poll(&mut context);
                        if let Poll::Ready(ready_output) = poll {
                            *output = Some(ready_output);
                        }
                    }
                }
            }
            outputs.map(Option::unwrap)
        }
    }

    #[test]
    fn a_dispatch_changes_the_repository_aggregate_and_returns_the_outcome() {
        let identifier: u32 = 1;
        let identity = Identity::from(identifier);
        let aggregate = Aggregate::from(identity);
        let aggregate_sequence = [aggregate];
        let repository = ChannelRepository::from_iter(aggregate_sequence);
        let service_repository = repository.clone();
        let service = fixture::Service::from(service_repository);
        let command = fixture::Command;
        let dispatch = Dispatch::from((identity, command));
        let dispatch_future = service.try_dispatch_command(dispatch);

        let outcome = poll_future(dispatch_future);

        let aggregate_future = repository.try_read_aggregate(&identity);
        let aggregate_outcome = poll_future(aggregate_future);
        let value_object: u32 = 1;
        let repository_aggregate = Aggregate::from((identity, value_object));
        let outcome_expectation = Ok(value_object);
        assert_eq!(outcome, outcome_expectation);
        let aggregate_outcome_expectation = Ok(repository_aggregate);
        assert_eq!(aggregate_outcome, aggregate_outcome_expectation);
    }

    #[test]
    fn a_dispatch_to_an_identity_the_repository_does_not_keep_is_an_error() {
        let identifier: u32 = 9;
        let identity = Identity::from(identifier);
        let repository = ChannelRepository::default();
        let service = fixture::Service::from(repository);
        let command = fixture::Command;
        let dispatch = Dispatch::from((identity, command));
        let dispatch_future = service.try_dispatch_command(dispatch);

        let outcome = poll_future(dispatch_future);

        let absence = RepositoryError::Absence { identity };
        let expectation = Err(absence);
        assert_eq!(outcome, expectation);
    }

    #[test]
    fn a_dispatch_leaves_every_aggregate_with_another_identity_as_it_was() {
        let identifier_sequence: [u32; 2] = [1, 2];
        let identity_sequence = identifier_sequence.map(Identity::from);
        let aggregate_sequence = identity_sequence.map(Aggregate::from);
        let repository = ChannelRepository::from_iter(aggregate_sequence);
        let service_repository = repository.clone();
        let service = fixture::Service::from(service_repository);
        let command = fixture::Command;
        let [identity, ..] = identity_sequence;
        let dispatch = Dispatch::from((identity, command));
        let dispatch_future = service.try_dispatch_command(dispatch);

        let outcome = poll_future(dispatch_future);

        let identities = Identities::from_iter(identity_sequence);
        let aggregates_future = repository.try_read_aggregates(&identities);
        let aggregates = poll_future(aggregates_future);
        let value_object: u32 = 1;
        let repository_aggregate = Aggregate::from((identity, value_object));
        let [.., aggregate] = aggregate_sequence;
        let repository_aggregate_sequence = [repository_aggregate, aggregate];
        let expectation = Aggregates::from_iter(repository_aggregate_sequence);
        let outcome_expectation = Ok(value_object);
        assert_eq!(outcome, outcome_expectation);
        let aggregates_expectation = Ok(expectation);
        assert_eq!(aggregates, aggregates_expectation);
    }

    #[test]
    fn a_dispatch_the_repository_fails_on_is_an_error() {
        let identifier: u32 = 1;
        let identity = Identity::from(identifier);
        let error_repository = ErrorRepository;
        let service = fixture::Service::from(error_repository);
        let command = fixture::Command;
        let dispatch = Dispatch::from((identity, command));
        let dispatch_future = service.try_dispatch_command(dispatch);

        let outcome = poll_future(dispatch_future);

        let repository_error = RequestError;
        let error = RepositoryError::Repository {
            error: repository_error,
        };
        let expectation = Err(error);
        assert_eq!(outcome, expectation);
    }

    #[test]
    fn two_concurrent_dispatches_to_the_same_aggregate_both_change_it() {
        let identifier: u32 = 1;
        let identity = Identity::from(identifier);
        let aggregate = Aggregate::from(identity);
        let aggregate_sequence = [aggregate];
        let repository = ChannelRepository::from_iter(aggregate_sequence);
        let service_repository = repository.clone();
        let service = fixture::Service::from(service_repository);
        let command = fixture::Command;
        let dispatch = Dispatch::from((identity, command));
        let first_dispatch_future = service.try_dispatch_command(dispatch);
        let next_dispatch_future = service.try_dispatch_command(dispatch);
        let dispatch_futures = [first_dispatch_future, next_dispatch_future];

        let outcome_sequence = helper::poll_futures(dispatch_futures);

        let aggregate_future = repository.try_read_aggregate(&identity);
        let aggregate_outcome = poll_future(aggregate_future);
        let value_object_sequence: [u32; 2] = [1, 2];
        let expectation = value_object_sequence.map(Ok);
        let [.., value_object] = value_object_sequence;
        let repository_aggregate = Aggregate::from((identity, value_object));
        assert_eq!(outcome_sequence, expectation);
        let aggregate_outcome_expectation = Ok(repository_aggregate);
        assert_eq!(aggregate_outcome, aggregate_outcome_expectation);
    }
}
