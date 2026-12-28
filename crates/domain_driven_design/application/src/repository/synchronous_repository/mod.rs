use crate::aggregate_root::AggregateRoot;
use crate::command::Command;
use crate::dispatch::Dispatch;
use crate::repository::Addition;
use crate::repository::Aggregates;
use crate::repository::Identities;
use crate::repository::RepositoryError;

pub trait SynchronousRepository<Aggregate: AggregateRoot> {
    type RepositoryError;

    fn try_read_aggregate(
        &self,
        identity: &Aggregate::Identity,
    ) -> Result<Aggregate, RepositoryError<Aggregate::Identity, Self::RepositoryError>>;

    fn try_read_aggregates(
        &self,
        identities: &Identities<Aggregate::Identity>,
    ) -> Result<Aggregates<Aggregate>, Self::RepositoryError>;

    fn try_add_aggregate(&self, aggregate: &Aggregate) -> Result<Addition, Self::RepositoryError>;

    fn try_save_aggregate(&self, aggregate: &Aggregate) -> Result<(), Self::RepositoryError>;

    fn try_change_aggregate<CommandType>(
        &self,
        dispatch: Dispatch<Aggregate::Identity, CommandType>,
    ) -> Result<CommandType::Outcome, RepositoryError<Aggregate::Identity, Self::RepositoryError>>
    where
        CommandType: Command<Aggregate> + Send + 'static,
        CommandType::Outcome: Send + 'static;

    fn try_delete_aggregate(
        &self,
        identity: &Aggregate::Identity,
    ) -> Result<Aggregate, RepositoryError<Aggregate::Identity, Self::RepositoryError>>;
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::aggregate_root::tests::fixture::Aggregate;
    use crate::identifier::tests::fixture::Identity;
    use crate::repository::tests::fixture::ChannelRepository;

    pub(crate) mod fixture {
        use crate::aggregate_root::tests::fixture::Aggregate;
        use crate::dispatch::Dispatch;
        use crate::entity::Entity;
        use crate::identifier::tests::fixture::Identity;
        use crate::repository::Addition;
        use crate::repository::Aggregates;
        use crate::repository::Identities;
        use crate::repository::RepositoryError;
        use crate::repository::SynchronousRepository;
        use crate::repository::tests::fixture::AggregateMap;
        use crate::repository::tests::fixture::ChannelError;
        use crate::repository::tests::fixture::ChannelRepository;
        use crate::repository::tests::fixture::ErrorRepository;
        use crate::repository::tests::fixture::RequestError;

        impl SynchronousRepository<Aggregate> for ChannelRepository {
            type RepositoryError = ChannelError;

            fn try_read_aggregate(
                &self,
                &identity: &Identity,
            ) -> Result<Aggregate, RepositoryError<Identity, Self::RepositoryError>> {
                let aggregate_change = move |aggregates: &mut AggregateMap| {
                    aggregates
                        .get(&identity)
                        .copied()
                        .ok_or(RepositoryError::Absence { identity })
                };
                self.try_block_on_command(aggregate_change)?
            }

            fn try_read_aggregates(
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
                self.try_block_on_command(aggregate_change)
            }

            fn try_add_aggregate(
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
                self.try_block_on_command(aggregate_change)
            }

            fn try_save_aggregate(
                &self,
                &aggregate: &Aggregate,
            ) -> Result<(), Self::RepositoryError> {
                let aggregate_change = move |aggregates: &mut AggregateMap| {
                    let identity = *aggregate.identity();
                    aggregates.insert(identity, aggregate);
                };
                self.try_block_on_command(aggregate_change)
            }

            fn try_change_aggregate<CommandType>(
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
                self.try_block_on_command(aggregate_change)?
            }

            fn try_delete_aggregate(
                &self,
                &identity: &Identity,
            ) -> Result<Aggregate, RepositoryError<Identity, Self::RepositoryError>> {
                let aggregate_change = move |aggregates: &mut AggregateMap| {
                    aggregates
                        .remove(&identity)
                        .ok_or(RepositoryError::Absence { identity })
                };
                self.try_block_on_command(aggregate_change)?
            }
        }

        impl SynchronousRepository<Aggregate> for ErrorRepository {
            type RepositoryError = RequestError;

            fn try_read_aggregate(
                &self,
                _: &Identity,
            ) -> Result<Aggregate, RepositoryError<Identity, Self::RepositoryError>> {
                let error = RequestError;
                Err(RepositoryError::from(error))
            }

            fn try_read_aggregates(
                &self,
                _: &Identities<Identity>,
            ) -> Result<Aggregates<Aggregate>, Self::RepositoryError> {
                let error = RequestError;
                Err(error)
            }

            fn try_add_aggregate(&self, _: &Aggregate) -> Result<Addition, Self::RepositoryError> {
                let error = RequestError;
                Err(error)
            }

            fn try_save_aggregate(&self, _: &Aggregate) -> Result<(), Self::RepositoryError> {
                let error = RequestError;
                Err(error)
            }

            fn try_change_aggregate<CommandType>(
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

            fn try_delete_aggregate(
                &self,
                _: &Identity,
            ) -> Result<Aggregate, RepositoryError<Identity, Self::RepositoryError>> {
                let error = RequestError;
                Err(RepositoryError::from(error))
            }
        }
    }

    #[test]
    fn an_addition_under_a_free_identity_keeps_the_aggregate_and_is_an_insertion() {
        let identifier: u32 = 1;
        let identity = Identity::from(identifier);
        let value_object: u32 = 2;
        let aggregate = Aggregate::from((identity, value_object));
        let synchronous_repository = ChannelRepository::default();

        let addition = synchronous_repository.try_add_aggregate(&aggregate);

        let aggregate_outcome = synchronous_repository.try_read_aggregate(&identity);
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
        let synchronous_repository = ChannelRepository::from_iter(aggregate_sequence);

        let addition = synchronous_repository.try_add_aggregate(&aggregate);

        let aggregate_outcome = synchronous_repository.try_read_aggregate(&identity);
        let collision = Addition::Collision;
        let addition_expectation = Ok(collision);
        assert_eq!(addition, addition_expectation);
        let aggregate_outcome_expectation = Ok(repository_aggregate);
        assert_eq!(aggregate_outcome, aggregate_outcome_expectation);
    }
}
