mod events;

use crate::domain::DomainEvent;
use core::future::Future;

pub use events::Events;

pub trait EventStore<Event: DomainEvent + Clone> {
    type EventStoreError;

    fn try_append_event(
        &self,
        event: &Event,
    ) -> impl Future<Output = Result<(), Self::EventStoreError>> + Send;

    fn try_load_events(
        &self,
    ) -> impl Future<Output = Result<Events<Event>, Self::EventStoreError>> + Send;
}
