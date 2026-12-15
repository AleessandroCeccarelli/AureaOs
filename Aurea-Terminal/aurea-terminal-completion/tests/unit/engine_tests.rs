// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Terminal/aurea-terminal-completion/src/engine.rs.
use super::*;
    use crate::{CursorPosition, ShellContext};

    struct TestProvider {
        id: &'static str,
        fails: bool,
        kind: ProviderKind,
        suggestion: &'static str,
    }

    impl CompletionProvider for TestProvider {
        fn id(&self) -> ProviderId {
            ProviderId::new(self.id).unwrap()
        }
        fn kind(&self) -> ProviderKind {
            self.kind
        }
        fn complete(
            &self,
            _request: &CompletionRequest,
        ) -> Result<Vec<CompletionCandidate>, CompletionError> {
            if self.fails {
                return Err(CompletionError::ProviderFailed {
                    provider: self.id(),
                    message: "simulated failure".into(),
                });
            }
            Ok(vec![CompletionCandidate::new(
                self.suggestion,
                self.suggestion,
                crate::CompletionKind::Command,
            )])
        }
    }

    fn request() -> CompletionRequest {
        CompletionRequest {
            line: "ec".into(),
            cursor: CursorPosition(2),
            context: ShellContext::default(),
            explicit: true,
        }
    }

    #[test]
    fn provider_failure_does_not_discard_successful_candidates() {
        let mut engine = CompletionEngine::new();
        engine
            .register(TestProvider {
                id: "broken",
                fails: true,
                kind: ProviderKind::Local,
                suggestion: "unused",
            })
            .unwrap();
        engine
            .register(TestProvider {
                id: "healthy",
                fails: false,
                kind: ProviderKind::Shell,
                suggestion: "echo",
            })
            .unwrap();

        let result = engine
            .complete(&request(), &CompletionSettings::default())
            .unwrap();
        assert_eq!(result.candidates.len(), 1);
        assert_eq!(result.candidates[0].display, "echo");
        assert_eq!(result.providers_used.len(), 1);
        assert_eq!(result.diagnostics.len(), 1);
        assert_eq!(result.diagnostics[0].provider.as_str(), "broken");
    }

    #[test]
    fn disabled_aurea_intelligence_provider_is_not_invoked() {
        let mut engine = CompletionEngine::new();
        engine
            .register(TestProvider {
                id: "aurea-ai",
                fails: true,
                kind: ProviderKind::AureaIntelligence,
                suggestion: "unused",
            })
            .unwrap();

        let result = engine
            .complete(&request(), &CompletionSettings::default())
            .unwrap();
        assert!(result.diagnostics.is_empty());
        assert!(result.providers_used.is_empty());
    }
