use std::{error::Error, fmt};
pub type SessionResult<T> = Result<T, SessionError>;
#[derive(Debug)]
pub struct SessionError {
    operation: &'static str,
    source: Option<String>,
}
impl SessionError {
    pub(crate) fn new(operation: &'static str, source: impl ToString) -> Self {
        Self {
            operation,
            source: Some(source.to_string()),
        }
    }
    pub(crate) fn policy(operation: &'static str) -> Self {
        Self {
            operation,
            source: None,
        }
    }
}
impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.source {
            Some(s) => write!(f, "{}: {}", self.operation, s),
            None => f.write_str(self.operation),
        }
    }
}
impl Error for SessionError {}
