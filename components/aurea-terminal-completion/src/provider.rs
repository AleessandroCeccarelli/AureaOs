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
    AureaIntelligence,
}

/// Implementations are invoked by a background worker, never by the UI thread.
///
/// The Aurea Intelligence adapter calls only the system-owned API. It does not
/// contain provider SDKs, credentials or provider-specific account logic.
/// Results are suggestions only; this trait never executes commands.
pub trait CompletionProvider: Send + Sync {
    fn id(&self) -> ProviderId;
    fn kind(&self) -> ProviderKind;
    fn complete(
        &self,
        request: &CompletionRequest,
    ) -> Result<Vec<CompletionCandidate>, CompletionError>;
}
