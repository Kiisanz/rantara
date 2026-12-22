use std::fmt;

/// A value could not be parsed into a domain type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DomainError {
    kind: &'static str,
    value: String,
}

impl DomainError {
    pub fn invalid(kind: &'static str, value: impl Into<String>) -> Self {
        Self {
            kind,
            value: value.into(),
        }
    }

    pub fn kind(&self) -> &'static str {
        self.kind
    }
}

impl fmt::Display for DomainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid {}: '{}'", self.kind, self.value)
    }
}

impl std::error::Error for DomainError {}
