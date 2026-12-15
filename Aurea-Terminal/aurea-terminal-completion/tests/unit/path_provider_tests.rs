// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Terminal/aurea-terminal-completion/src/path_provider.rs.
use super::{FilesystemPathProvider, current_unquoted_token, split_path_prefix};
    use crate::{
        CompletionKind, CompletionProvider, CompletionRequest, CursorPosition, ShellContext,
    };
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    fn request(line: &str, cwd: &std::path::Path) -> CompletionRequest {
        CompletionRequest {
            line: line.into(),
            cursor: CursorPosition(line.len()),
            context: ShellContext {
                working_directory: Some(cwd.to_string_lossy().into_owned()),
                ..ShellContext::default()
            },
            explicit: true,
        }
    }

    #[test]
    fn current_token_starts_after_last_whitespace() {
        let token = current_unquoted_token("git status src/ma").unwrap();
        assert_eq!(token.value, "src/ma");
        assert_eq!(token.start, "git status ".len());
    }

    #[test]
    fn quoted_and_escaped_tokens_are_left_to_shell_provider() {
        assert!(current_unquoted_token("cat 'some fi").is_none());
        assert!(current_unquoted_token(r"cat some\ fi").is_none());
        assert_eq!(
            current_unquoted_token("echo 'quoted' src/ma")
                .unwrap()
                .value,
            "src/ma"
        );
    }

    #[test]
    fn path_prefix_keeps_typed_directory() {
        assert_eq!(split_path_prefix("src/com"), ("src/", "com"));
        assert_eq!(split_path_prefix("/usr/bi"), ("/usr/", "bi"));
        assert_eq!(split_path_prefix("cargo"), ("", "cargo"));
    }

    #[test]
    fn result_limit_is_applied_after_deterministic_sorting() {
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("aurea-path-order-{}-{id}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        for name in ["zeta", "alpha", "beta"] {
            fs::write(root.join(name), "fixture").unwrap();
        }

        let provider = FilesystemPathProvider::with_limits(2, 100);
        let found = provider.complete(&request("", &root)).unwrap();
        assert_eq!(
            found
                .iter()
                .map(|candidate| candidate.display.as_str())
                .collect::<Vec<_>>(),
            vec!["alpha", "beta"]
        );
        assert_eq!(found[0].kind, CompletionKind::File);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn scan_budget_is_independent_from_result_limit() {
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("aurea-path-budget-{}-{id}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        for name in ["first", "second", "third"] {
            fs::write(root.join(name), "fixture").unwrap();
        }

        let provider = FilesystemPathProvider::with_limits(10, 1);
        let found = provider.complete(&request("", &root)).unwrap();
        assert_eq!(found.len(), 1);
        fs::remove_dir_all(root).unwrap();
    }
