use std::fmt;

/// A source payload or mapping file could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IngestError(String);

impl IngestError {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for IngestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for IngestError {}
