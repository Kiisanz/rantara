//! Application error type, mapped onto HTTP problem responses.

use domain::DomainError;
use rustnx::web::WebError;
use store::StoreError;

#[derive(Debug)]
pub enum ApiError {
    BadRequest(String),
    NotFound(String),
    Internal(String),
}

impl From<StoreError> for ApiError {
    fn from(error: StoreError) -> Self {
        Self::Internal(error.to_string())
    }
}

impl From<DomainError> for ApiError {
    fn from(error: DomainError) -> Self {
        Self::BadRequest(error.to_string())
    }
}

impl From<serde_json::Error> for ApiError {
    fn from(error: serde_json::Error) -> Self {
        Self::Internal(error.to_string())
    }
}

impl From<ApiError> for WebError {
    fn from(error: ApiError) -> Self {
        match error {
            ApiError::BadRequest(message) => WebError::BadRequest(message),
            ApiError::NotFound(message) => WebError::NotFound(message),
            ApiError::Internal(message) => WebError::Internal(message),
        }
    }
}
