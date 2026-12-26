use crate::aggregate_root::AggregateRoot;
use crate::application_service::ApplicationService;
use crate::command::Command;
use crate::dispatch::Dispatch;
use crate::entity::Entity;
use crate::repository::{RepositoryError, SynchronousRepository};

type SynchronousServiceError<ServiceType, Aggregate> = RepositoryError<
    <Aggregate as Entity>::Identity,
    <<ServiceType as SynchronousService<Aggregate>>::Repository as SynchronousRepository<
        Aggregate,
    >>::RepositoryError,
>;

pub trait SynchronousService<Aggregate: AggregateRoot>: ApplicationService {
    type Repository: SynchronousRepository<Aggregate>;

    fn repository(&self) -> &Self::Repository;

    fn try_dispatch_command<CommandType>(
        &self,
        dispatch: Dispatch<Aggregate::Identity, CommandType>,
    ) -> Result<CommandType::Outcome, SynchronousServiceError<Self, Aggregate>>
    where
        CommandType: Command<Aggregate> + Send + 'static,
        CommandType::Outcome: Send + 'static,
    {
        let repository = self.repository();
        repository.try_change_aggregate(dispatch)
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
    use crate::service::tests::fixture::Command;

    pub(crate) mod fixture {
        use crate::aggregate_root::tests::fixture::Aggregate;
        use crate::application_service::ApplicationService;
        use crate::layer::ApplicationLayer;
        use crate::layer::Layer;
        use crate::repository::SynchronousRepository;

        #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Copy, Default)]
        pub(crate) struct SynchronousService<RepositoryType> {
            repository: RepositoryType,
        }

        impl<RepositoryType> From<RepositoryType> for SynchronousService<RepositoryType> {
            fn from(repository: RepositoryType) -> Self {
                Self { repository }
            }
        }

        impl<RepositoryType> Layer for SynchronousService<RepositoryType> {
            type Layer = ApplicationLayer;
        }

        impl<RepositoryType> ApplicationService for SynchronousService<RepositoryType> {}

        impl<RepositoryType: SynchronousRepository<Aggregate>>
            crate::service::SynchronousService<Aggregate> for SynchronousService<RepositoryType>
        {
            type Repository = RepositoryType;

            fn repository(&self) -> &Self::Repository {
                match self {
                    Self { repository } => repository,
                }
            }
        }
    }

    #[test]
    fn a_dispatch_changes_the_repository_aggregate_and_returns_the_outcome() {
        let identifier: u32 = 1;
        let identity = Identity::from(identifier);
        let aggregate = Aggregate::from(identity);
        let aggregate_sequence = [aggregate];
        let synchronous_repository = ChannelRepository::from_iter(aggregate_sequence);
        let service_repository = synchronous_repository.clone();
        let synchronous_service = fixture::SynchronousService::from(service_repository);
        let command = Command;
        let dispatch = Dispatch::from((identity, command));

        let outcome = synchronous_service.try_dispatch_command(dispatch);

        let aggregate_outcome = synchronous_repository.try_read_aggregate(&identity);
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
        let synchronous_repository = ChannelRepository::default();
        let synchronous_service = fixture::SynchronousService::from(synchronous_repository);
        let command = Command;
        let dispatch = Dispatch::from((identity, command));

        let outcome = synchronous_service.try_dispatch_command(dispatch);

        let absence = RepositoryError::Absence { identity };
        let expectation = Err(absence);
        assert_eq!(outcome, expectation);
    }

    #[test]
    fn a_dispatch_leaves_every_aggregate_with_another_identity_as_it_was() {
        let identifier_sequence: [u32; 2] = [1, 2];
        let identity_sequence = identifier_sequence.map(Identity::from);
        let aggregate_sequence = identity_sequence.map(Aggregate::from);
        let synchronous_repository = ChannelRepository::from_iter(aggregate_sequence);
        let service_repository = synchronous_repository.clone();
        let synchronous_service = fixture::SynchronousService::from(service_repository);
        let command = Command;
        let [identity, ..] = identity_sequence;
        let dispatch = Dispatch::from((identity, command));

        let outcome = synchronous_service.try_dispatch_command(dispatch);

        let identities = Identities::from_iter(identity_sequence);
        let aggregates = synchronous_repository.try_read_aggregates(&identities);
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
        let synchronous_service = fixture::SynchronousService::from(error_repository);
        let command = Command;
        let dispatch = Dispatch::from((identity, command));

        let outcome = synchronous_service.try_dispatch_command(dispatch);

        let repository_error = RequestError;
        let error = RepositoryError::Repository {
            error: repository_error,
        };
        let expectation = Err(error);
        assert_eq!(outcome, expectation);
    }
}
