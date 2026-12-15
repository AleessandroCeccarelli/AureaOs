// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Terminal/aurea-terminal-completion/src/shell_provider.rs.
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
