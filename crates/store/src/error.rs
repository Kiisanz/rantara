use std::fmt;

/// Failure in the persistence layer.
#[derive(Debug)]
pub enum StoreError {
    /// The query or connection failed.
    Database(String),
    /// A stored value does not map to a domain type (bad seed data or schema drift).
    InvalidData(String),
    /// The configured backend cannot run PostGIS queries.
    UnsupportedBackend,
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Database(message) => write!(f, "database error: {message}"),
            Self::InvalidData(message) => write!(f, "invalid stored data: {message}"),
            Self::UnsupportedBackend => {
                f.write_str("a PostgreSQL (PostGIS) connection is required")
            }
        }
    }
}

impl std::error::Error for StoreError {}

impl From<sqlx::Error> for StoreError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error.to_string())
    }
}

impl From<rustnx::data::DataError> for StoreError {
    fn from(error: rustnx::data::DataError) -> Self {
        Self::Database(error.to_string())
    }
}

impl From<domain::DomainError> for StoreError {
    fn from(error: domain::DomainError) -> Self {
        Self::InvalidData(error.to_string())
    }
}
