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
mod tests {
    use super::*;
    use crate::{CompletionKind, CursorPosition, ShellContext};

    struct FakeBackend {
        candidates: Vec<CompletionCandidate>,
        observed_shell: std::sync::Mutex<Option<ShellKind>>,
        observed_limit: std::sync::Mutex<usize>,
    }

    impl ShellCompletionBackend for FakeBackend {
        fn complete(
            &self,
            shell: ShellKind,
            _request: &CompletionRequest,
            limit: usize,
        ) -> Result<Vec<CompletionCandidate>, String> {
            *self.observed_shell.lock().unwrap() = Some(shell);
            *self.observed_limit.lock().unwrap() = limit;
            Ok(self.candidates.clone())
        }
    }

    fn candidate(insert: &str) -> CompletionCandidate {
        CompletionCandidate::new(insert, insert, CompletionKind::Command)
    }

    fn request() -> CompletionRequest {
        CompletionRequest {
            line: "git ch".into(),
            cursor: CursorPosition(6),
            context: ShellContext::default(),
            explicit: true,
        }
    }

    #[test]
    fn dispatches_the_selected_shell_and_enforces_candidate_limit() {
        let backend = FakeBackend {
            candidates: vec![candidate("checkout"), candidate("cherry-pick")],
            observed_shell: std::sync::Mutex::new(None),
            observed_limit: std::sync::Mutex::new(0),
        };
        let provider = ShellCompletionProvider::new(ShellKind::Zsh, backend, 1);
        let found = provider.complete(&request()).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].insert, "checkout");
        assert_eq!(
            *provider.backend.observed_shell.lock().unwrap(),
            Some(ShellKind::Zsh)
        );
        assert_eq!(*provider.backend.observed_limit.lock().unwrap(), 1);
    }

    #[test]
    fn rejects_control_characters_and_out_of_range_replacement() {
        let mut invalid_control = candidate("bad\ncommand");
        invalid_control.display = "bad\ncommand".into();
        let mut invalid_range = candidate("checkout");
        invalid_range.replace_start = 7;
        let backend = FakeBackend {
            candidates: vec![invalid_control, invalid_range, candidate("clean")],
            observed_shell: std::sync::Mutex::new(None),
            observed_limit: std::sync::Mutex::new(0),
        };
        let provider = ShellCompletionProvider::new(ShellKind::Bash, backend, 10);
        let found = provider.complete(&request()).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].insert, "clean");
    }

    #[test]
    fn provider_ids_are_unique_per_shell() {
        let make = || FakeBackend {
            candidates: Vec::new(),
            observed_shell: std::sync::Mutex::new(None),
            observed_limit: std::sync::Mutex::new(0),
        };
        assert_ne!(
            ShellCompletionProvider::new(ShellKind::Bash, make(), 8).id(),
            ShellCompletionProvider::new(ShellKind::Fish, make(), 8).id()
        );
    }
}
