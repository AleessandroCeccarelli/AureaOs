// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{
    CompletionCandidate, CompletionError, CompletionProvider, CompletionRequest, ProviderId,
    ProviderKind, ShellKind,
};

/// Hard upper bound on the number of shell-native candidates accepted.
pub const MAX_SHELL_CANDIDATES: usize = 256;
/// Hard upper bound for each display, insertion and description field.
pub const MAX_SHELL_FIELD_BYTES: usize = 4096;

/// Host-owned bridge to an isolated shell completion worker.
///
/// Implementations must invoke only a fixed, application-owned helper protocol.
/// They must not evaluate user shell startup files in the terminal process.
/// Any shell-specific configuration evaluation must happen in a disposable,
/// resource-limited worker with a deadline, output cap and no inherited secrets.
pub trait ShellCompletionBackend: Send + Sync {
    fn complete(
        &self,
        shell: ShellKind,
        request: &CompletionRequest,
        limit: usize,
    ) -> Result<Vec<CompletionCandidate>, String>;
}

/// Adapts a host-owned isolated shell worker to the generic completion engine.
///
/// This adapter deliberately does not spawn a shell or source shell config.
/// Until the application supplies a hardened backend, no shell code is run.
pub struct ShellCompletionProvider<B> {
    shell: ShellKind,
    backend: B,
    max_candidates: usize,
}

impl<B> ShellCompletionProvider<B> {
    pub fn new(shell: ShellKind, backend: B, max_candidates: usize) -> Self {
        Self {
            shell,
            backend,
            max_candidates: max_candidates.clamp(1, MAX_SHELL_CANDIDATES),
        }
    }

    fn validate_candidate(candidate: &CompletionCandidate, cursor: usize) -> bool {
        let valid_field = |value: &str| {
            value.len() <= MAX_SHELL_FIELD_BYTES && !value.chars().any(char::is_control)
        };
        valid_field(&candidate.display)
            && valid_field(&candidate.insert)
            && candidate.description.as_deref().is_none_or(valid_field)
            && candidate.replace_start <= cursor
    }
}

impl<B: ShellCompletionBackend> CompletionProvider for ShellCompletionProvider<B> {
    fn id(&self) -> ProviderId {
        let name = match self.shell {
            ShellKind::Bash => "shell-bash",
            ShellKind::Zsh => "shell-zsh",
            ShellKind::Fish => "shell-fish",
        };
        ProviderId::new(name).expect("static provider ID is valid")
    }

    fn kind(&self) -> ProviderKind {
        ProviderKind::Shell
    }

    fn complete(
        &self,
        request: &CompletionRequest,
    ) -> Result<Vec<CompletionCandidate>, CompletionError> {
        if !request.validate() {
            return Err(CompletionError::InvalidCursor);
        }
        let candidates = self
            .backend
            .complete(self.shell, request, self.max_candidates)
            .map_err(|message| CompletionError::ProviderFailed {
                provider: self.id(),
                message,
            })?;

        let cursor = request.cursor.0;
        Ok(candidates
            .into_iter()
            .filter(|candidate| Self::validate_candidate(candidate, cursor))
            .take(self.max_candidates)
            .collect())
    }
}

#[cfg(test)]
#[path = "../tests/unit/shell_provider_tests.rs"]
mod tests;
