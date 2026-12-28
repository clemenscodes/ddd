mod addition;
mod aggregates;
mod error;
mod identities;
mod synchronous_repository;

use crate::aggregate_root::AggregateRoot;
use crate::command::Command;
use crate::dispatch::Dispatch;
use core::future::Future;

pub use addition::Addition;
pub use aggregates::Aggregates;
pub use error::RepositoryError;
pub use identities::Identities;
pub use synchronous_repository::SynchronousRepository;

pub trait Repository<Aggregate: AggregateRoot> {
    type RepositoryError;

    fn try_read_aggregate(
        &self,
        identity: &Aggregate::Identity,
    ) -> impl Future<
        Output = Result<Aggregate, RepositoryError<Aggregate::Identity, Self::RepositoryError>>,
    > + Send;

    fn try_read_aggregates(
        &self,
        identities: &Identities<Aggregate::Identity>,
    ) -> impl Future<Output = Result<Aggregates<Aggregate>, Self::RepositoryError>> + Send;

    fn try_add_aggregate(
        &self,
        aggregate: &Aggregate,
    ) -> impl Future<Output = Result<Addition, Self::RepositoryError>> + Send;

    fn try_save_aggregate(
        &self,
        aggregate: &Aggregate,
    ) -> impl Future<Output = Result<(), Self::RepositoryError>> + Send;

    fn try_change_aggregate<CommandType>(
        &self,
        dispatch: Dispatch<Aggregate::Identity, CommandType>,
    ) -> impl Future<
        Output = Result<
            CommandType::Outcome,
            RepositoryError<Aggregate::Identity, Self::RepositoryError>,
        >,
    > + Send
    where
        CommandType: Command<Aggregate> + Send + 'static,
        CommandType::Outcome: Send + 'static;

    fn try_delete_aggregate(
        &self,
        identity: &Aggregate::Identity,
    ) -> impl Future<
        Output = Result<Aggregate, RepositoryError<Aggregate::Identity, Self::RepositoryError>>,
    > + Send;
}

#[cfg(test)]
pub(crate) mod tests {
    use super::Addition;
    use super::Repository;
    use crate::aggregate_root::tests::fixture::Aggregate;
    use crate::identifier::tests::fixture::Identity;

    pub(crate) mod fixture {
        extern crate std;

        use crate::adapter::Adapter;
        use crate::aggregate_root::tests::fixture::Aggregate;
        use crate::dispatch::Dispatch;
        use crate::entity::Entity;
        use crate::identifier::tests::fixture::Identity;
        use crate::layer::InfrastructureLayer;
        use crate::layer::Layer;
        use crate::repository::Addition;
        use crate::repository::Aggregates;
        use crate::repository::Identities;
        use crate::repository::RepositoryError;
        use alloc::boxed::Box;
        use alloc::collections::BTreeMap;
        use core::fmt;
        use std::eprintln;
        use std::thread;
        use tokio::runtime::Builder;
        use tokio::sync::mpsc;
        use tokio::sync::mpsc::error::SendError;
        use tokio::sync::oneshot;
        use tokio::sync::oneshot::error::RecvError;

        pub(crate) type AggregateMap = BTreeMap<Identity, Aggregate>;

        #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Copy)]
        pub(crate) enum ChannelError {
            Sender,
            Receiver,
        }

        impl Layer for ChannelError {
            type Layer = InfrastructureLayer;
        }

        impl fmt::Display for ChannelError {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                match self {
                    Self::Sender => {
                        write!(formatter, "the request cannot reach the repository actor")
                    }
                    Self::Receiver => {
                        write!(
                            formatter,
                            "the repository actor stopped before it responded"
                        )
                    }
                }
            }
        }

        impl core::error::Error for ChannelError {}

        impl From<SendError<Command>> for ChannelError {
            fn from(_: SendError<Command>) -> Self {
                Self::Sender
            }
        }

        impl From<RecvError> for ChannelError {
            fn from(_: RecvError) -> Self {
                Self::Receiver
            }
        }

        pub(crate) struct Command {
            change: Box<dyn FnOnce(&mut AggregateMap) + Send>,
        }

        impl Layer for Command {
            type Layer = InfrastructureLayer;
        }

        impl<ChangeType, Outcome> From<(ChangeType, oneshot::Sender<Outcome>)> for Command
        where
            ChangeType: FnOnce(&mut AggregateMap) -> Outcome + Send + 'static,
            Outcome: Send + 'static,
        {
            fn from(
                (aggregate_change, oneshot_sender): (ChangeType, oneshot::Sender<Outcome>),
            ) -> Self {
                let command_change = move |aggregates: &mut AggregateMap| {
                    let outcome = aggregate_change(aggregates);
                    match oneshot_sender.send(outcome) {
                        Ok(()) => {}
                        Err(..) => {
                            eprintln!("the requester stopped waiting for its response");
                        }
                    }
                };
                let change = Box::new(command_change);
                Self { change }
            }
        }

        #[derive(Clone, Debug)]
        pub(crate) struct ChannelRepository {
            sender: mpsc::Sender<Command>,
        }

        impl ChannelRepository {
            async fn try_dispatch_command<ChangeType, Outcome>(
                &self,
                change: ChangeType,
            ) -> Result<Outcome, ChannelError>
            where
                ChangeType: FnOnce(&mut AggregateMap) -> Outcome + Send + 'static,
                Outcome: Send + 'static,
            {
                let Self { sender } = self;
                let (oneshot_sender, oneshot_receiver) = oneshot::channel();
                let command = Command::from((change, oneshot_sender));
                sender.send(command).await?;
                let outcome = oneshot_receiver.await?;
                Ok(outcome)
            }

            pub(crate) fn try_block_on_command<ChangeType, Outcome>(
                &self,
                change: ChangeType,
            ) -> Result<Outcome, ChannelError>
            where
                ChangeType: FnOnce(&mut AggregateMap) -> Outcome + Send + 'static,
                Outcome: Send + 'static,
            {
                let Self { sender } = self;
                let (oneshot_sender, oneshot_receiver) = oneshot::channel();
                let command = Command::from((change, oneshot_sender));
                sender.blocking_send(command)?;
                let outcome = oneshot_receiver.blocking_recv()?;
                Ok(outcome)
            }
        }

        impl FromIterator<Aggregate> for ChannelRepository {
            fn from_iter<AggregatesType: IntoIterator<Item = Aggregate>>(
                aggregate_sequence: AggregatesType,
            ) -> Self {
                let mut aggregates = AggregateMap::new();
                for aggregate in aggregate_sequence {
                    let identity = *aggregate.identity();
                    aggregates.insert(identity, aggregate);
                }
                let capacity: usize = 8;
                let (sender, mut receiver) = mpsc::channel(capacity);
                let future = async move {
                    while let Some(command) = receiver.recv().await {
                        let Command { change } = command;
                        change(&mut aggregates);
                    }
                };
                let runtime = Builder::new_current_thread().build().unwrap();
                let runtime_thread = move || runtime.block_on(future);
                thread::spawn(runtime_thread);
                Self { sender }
            }
        }

        impl Default for ChannelRepository {
            fn default() -> Self {
                let aggregate_sequence: [Aggregate; 0] = [];
                Self::from_iter(aggregate_sequence)
            }
        }

        impl Layer for ChannelRepository {
            type Layer = InfrastructureLayer;
        }

        impl Adapter for ChannelRepository {}

        impl crate::repository::Repository<Aggregate> for ChannelRepository {
            type RepositoryError = ChannelError;

            async fn try_read_aggregate(
                &self,
                &identity: &Identity,
            ) -> Result<Aggregate, RepositoryError<Identity, Self::RepositoryError>> {
                let aggregate_change = move |aggregates: &mut AggregateMap| {
                    aggregates
                        .get(&identity)
                        .copied()
                        .ok_or(RepositoryError::Absence { identity })
                };
                self.try_dispatch_command(aggregate_change).await?
            }

            async fn try_read_aggregates(
                &self,
                identities: &Identities<Identity>,
            ) -> Result<Aggregates<Aggregate>, Self::RepositoryError> {
                let aggregate_identities = identities.clone();
                let aggregate_change = move |aggregates: &mut AggregateMap| {
                    let repository_aggregate = |identity: &Identity| {
                        aggregates.get(identity).copied()
                    };
                    aggregate_identities
                        .into_iter()
                        .filter_map(repository_aggregate)
                        .collect()
                };
                self.try_dispatch_command(aggregate_change).await
            }

            async fn try_add_aggregate(
                &self,
                &aggregate: &Aggregate,
            ) -> Result<Addition, Self::RepositoryError> {
                let aggregate_change = move |aggregates: &mut AggregateMap| {
                    let identity = *aggregate.identity();
                    match aggregates.get(&identity) {
                        Some(..) => Addition::Collision,
                        None => {
                            aggregates.insert(identity, aggregate);
                            Addition::Insertion
                        }
                    }
                };
                self.try_dispatch_command(aggregate_change).await
            }

            async fn try_save_aggregate(
                &self,
                &aggregate: &Aggregate,
            ) -> Result<(), Self::RepositoryError> {
                let aggregate_change = move |aggregates: &mut AggregateMap| {
                    let identity = *aggregate.identity();
                    aggregates.insert(identity, aggregate);
                };
                self.try_dispatch_command(aggregate_change).await
            }

            async fn try_change_aggregate<CommandType>(
                &self,
                dispatch: Dispatch<Identity, CommandType>,
            ) -> Result<CommandType::Outcome, RepositoryError<Identity, Self::RepositoryError>>
            where
                CommandType: crate::command::Command<Aggregate> + Send + 'static,
                CommandType::Outcome: Send + 'static,
            {
                let aggregate_change = move |aggregates: &mut AggregateMap| {
                    let identity = dispatch.identity();
                    match aggregates.get(&identity).copied() {
                        Some(aggregate) => {
                            let command = dispatch.command();
                            let change = command.change_aggregate(aggregate);
                            let &change_aggregate = change.aggregate();
                            let outcome = change.outcome();
                            aggregates.insert(identity, change_aggregate);
                            Ok(outcome)
                        }
                        None => Err(RepositoryError::Absence { identity }),
                    }
                };
                self.try_dispatch_command(aggregate_change).await?
            }

            async fn try_delete_aggregate(
                &self,
                &identity: &Identity,
            ) -> Result<Aggregate, RepositoryError<Identity, Self::RepositoryError>> {
                let aggregate_change = move |aggregates: &mut AggregateMap| {
                    aggregates
                        .remove(&identity)
                        .ok_or(RepositoryError::Absence { identity })
                };
                self.try_dispatch_command(aggregate_change).await?
            }
        }

        #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Copy, Default)]
        pub(crate) struct RequestError;

        impl Layer for RequestError {
            type Layer = InfrastructureLayer;
        }

        impl fmt::Display for RequestError {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(formatter, "the repository rejects every request")
            }
        }

        impl core::error::Error for RequestError {}

        #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Copy, Default)]
        pub(crate) struct ErrorRepository;

        impl Layer for ErrorRepository {
            type Layer = InfrastructureLayer;
        }

        impl Adapter for ErrorRepository {}

        impl crate::repository::Repository<Aggregate> for ErrorRepository {
            type RepositoryError = RequestError;

            async fn try_read_aggregate(
                &self,
                _: &Identity,
            ) -> Result<Aggregate, RepositoryError<Identity, Self::RepositoryError>> {
                let error = RequestError;
                Err(RepositoryError::from(error))
            }

            async fn try_read_aggregates(
                &self,
                _: &Identities<Identity>,
            ) -> Result<Aggregates<Aggregate>, Self::RepositoryError> {
                let error = RequestError;
                Err(error)
            }

            async fn try_add_aggregate(
                &self,
                _: &Aggregate,
            ) -> Result<Addition, Self::RepositoryError> {
                let error = RequestError;
                Err(error)
            }

            async fn try_save_aggregate(&self, _: &Aggregate) -> Result<(), Self::RepositoryError> {
                let error = RequestError;
                Err(error)
            }

            async fn try_change_aggregate<CommandType>(
                &self,
                _: Dispatch<Identity, CommandType>,
            ) -> Result<CommandType::Outcome, RepositoryError<Identity, Self::RepositoryError>>
            where
                CommandType: crate::command::Command<Aggregate> + Send + 'static,
                CommandType::Outcome: Send + 'static,
            {
                let error = RequestError;
                Err(RepositoryError::from(error))
            }

            async fn try_delete_aggregate(
                &self,
                _: &Identity,
            ) -> Result<Aggregate, RepositoryError<Identity, Self::RepositoryError>> {
                let error = RequestError;
                Err(RepositoryError::from(error))
            }
        }
    }

    pub(crate) mod helper {
        use core::future::Future;
        use core::pin::pin;
        use core::task::Context;
        use core::task::Poll;
        use core::task::Waker;

        pub(crate) fn poll_future<FutureType: Future>(future: FutureType) -> FutureType::Output {
            let waker = Waker::noop();
            let mut context = Context::from_waker(waker);
            let mut pin = pin!(future);
            loop {
                if let Poll::Ready(output) = pin.as_mut().poll(&mut context) {
                    return output;
                }
            }
        }
    }

    #[test]
    fn an_addition_under_a_free_identity_keeps_the_aggregate_and_is_an_insertion() {
        let identifier: u32 = 1;
        let identity = Identity::from(identifier);
        let value_object: u32 = 2;
        let aggregate = Aggregate::from((identity, value_object));
        let repository = fixture::ChannelRepository::default();
        let addition_future = repository.try_add_aggregate(&aggregate);

        let addition = helper::poll_future(addition_future);

        let aggregate_future = repository.try_read_aggregate(&identity);
        let aggregate_outcome = helper::poll_future(aggregate_future);
        let insertion = Addition::Insertion;
        let addition_expectation = Ok(insertion);
        assert_eq!(addition, addition_expectation);
        let aggregate_outcome_expectation = Ok(aggregate);
        assert_eq!(aggregate_outcome, aggregate_outcome_expectation);
    }

    #[test]
    fn an_addition_under_an_occupied_identity_keeps_the_repository_aggregate_and_is_a_collision() {
        let identifier: u32 = 1;
        let identity = Identity::from(identifier);
        let repository_aggregate = Aggregate::from(identity);
        let value_object: u32 = 7;
        let aggregate = Aggregate::from((identity, value_object));
        let aggregate_sequence = [repository_aggregate];
        let repository = fixture::ChannelRepository::from_iter(aggregate_sequence);
        let addition_future = repository.try_add_aggregate(&aggregate);

        let addition = helper::poll_future(addition_future);

        let aggregate_future = repository.try_read_aggregate(&identity);
        let aggregate_outcome = helper::poll_future(aggregate_future);
        let collision = Addition::Collision;
        let addition_expectation = Ok(collision);
        assert_eq!(addition, addition_expectation);
        let aggregate_outcome_expectation = Ok(repository_aggregate);
        assert_eq!(aggregate_outcome, aggregate_outcome_expectation);
    }
}
