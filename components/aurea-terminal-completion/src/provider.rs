// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{CompletionCandidate, CompletionError, CompletionRequest};

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct ProviderId(String);

impl ProviderId {
    pub fn new(value: impl Into<String>) -> Option<Self> {
        let value = value.into();
        let valid = !value.is_empty()
            && value.len() <= 64
            && value.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        valid.then_some(Self(value))
    }

    pub fn as_str(&self) -> &str { &self.0 }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProviderKind {
    Local,
    Shell,
    History,
    Ai,
}

/// Implementations are invoked by a background worker, never by the UI thread.
///
/// AI providers must be opt-in, obey privacy settings, return suggestions only,
/// and must never execute commands or receive PTY output unless explicitly
/// authorized by a separate future capability.
pub trait CompletionProvider: Send + Sync {
    fn id(&self) -> ProviderId;
    fn kind(&self) -> ProviderKind;
    fn complete(
        &self,
        request: &CompletionRequest,
    ) -> Result<Vec<CompletionCandidate>, CompletionError>;
}
