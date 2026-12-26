use crate::layer::DomainLayer;
use crate::layer::Layer;
use core::fmt::Debug;
use core::fmt::Display;
use core::fmt::Formatter;
use core::fmt::Result as FormatResult;

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Copy)]
pub enum RepositoryError<Identity, StorageErrorType> {
    Absence { identity: Identity },
    Repository { error: StorageErrorType },
}

impl<Identity, StorageErrorType> From<StorageErrorType>
    for RepositoryError<Identity, StorageErrorType>
{
    fn from(error: StorageErrorType) -> Self {
        Self::Repository { error }
    }
}

impl<Identity, StorageErrorType> Layer for RepositoryError<Identity, StorageErrorType> {
    type Layer = DomainLayer;
}

impl<Identity, StorageErrorType> Display for RepositoryError<Identity, StorageErrorType>
where
    Identity: Display,
    StorageErrorType: Display,
{
    fn fmt(&self, formatter: &mut Formatter) -> FormatResult {
        match self {
            Self::Absence { identity } => {
                write!(
                    formatter,
                    "the repository has no aggregate with the identity {identity}"
                )
            }
            Self::Repository { error } => {
                write!(formatter, "the repository failed: {error}")
            }
        }
    }
}

impl<Identity, StorageErrorType> core::error::Error for RepositoryError<Identity, StorageErrorType>
where
    Identity: Debug + Display,
    StorageErrorType: Debug + Display,
{
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::ToString;

    #[test]
    fn an_absence_names_the_identity_the_repository_does_not_keep() {
        let identity: u32 = 7;
        let error: RepositoryError<u32, &str> = RepositoryError::Absence { identity };

        let error_display = error.to_string();

        let expectation = "the repository has no aggregate with the identity 7";
        assert_eq!(error_display, expectation);
    }

    #[test]
    fn a_repository_error_shows_the_error_it_contains() {
        let repository_error = "the disk is full";
        let error: RepositoryError<u32, &str> = RepositoryError::Repository {
            error: repository_error,
        };

        let error_display = error.to_string();

        let expectation = "the repository failed: the disk is full";
        assert_eq!(error_display, expectation);
    }

    #[test]
    fn a_repository_error_converts_into_a_service_error_that_is_an_error() {
        let repository_error = "the disk is full";

        let error: RepositoryError<u32, &str> = RepositoryError::from(repository_error);

        let expectation = RepositoryError::Repository {
            error: repository_error,
        };
        assert_eq!(error, expectation);
    }
}
