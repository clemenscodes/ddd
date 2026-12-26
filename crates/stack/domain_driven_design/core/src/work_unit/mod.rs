use core::future::Future;

pub trait WorkUnit {
    type WorkUnitError;

    fn try_commit_changes(self) -> impl Future<Output = Result<(), Self::WorkUnitError>> + Send;
}
