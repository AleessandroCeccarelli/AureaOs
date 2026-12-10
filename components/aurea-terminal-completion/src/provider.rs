// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{CompletionCandidate, CompletionError, CompletionRequest};

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct ProviderId(String);

impl ProviderId {
    pub fn new(value: impl Into<String>) -> Option<Self> {
        let value = value.into();
        let valid = !value.is_empty()
            && value.len() <= 64
            && value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        valid.then_some(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProviderKind {
    Local,
    Shell,
    History,
    AureaIntelligence,
}

/// The native shell whose completion semantics an adapter understands.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShellKind {
    Bash,
    Zsh,
    Fish,
}

/// Providers are invoked by an application-owned bounded worker, never by the
/// UI thread. Implementations must honor cancellation/deadlines supplied by
/// their host adapter and return bounded candidate lists.
///
/// A shell-native provider must use the active shell's own completion rules.
/// It must not evaluate arbitrary user configuration in the terminal process,
/// mutate the command line, or execute the suggested command. Any subprocess
/// bridge belongs in a dedicated isolated adapter with strict time/output
/// limits; it is not implemented by this trait.
///
/// Aurea Intelligence adapters call only the system-owned API. They contain
/// no provider SDKs, credentials or provider-specific account logic.
pub trait CompletionProvider: Send + Sync {
    fn id(&self) -> ProviderId;
    fn kind(&self) -> ProviderKind;
    fn complete(
        &self,
        request: &CompletionRequest,
    ) -> Result<Vec<CompletionCandidate>, CompletionError>;
}
