// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Terminal/aurea-terminal-completion/src/command_provider.rs.
use super::{PathCommandProvider, command_token};
    use crate::{
        CompletionKind, CompletionProvider, CompletionRequest, CursorPosition, ShellContext,
    };
    use std::{
        fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };
    fn request(line: &str) -> CompletionRequest {
        CompletionRequest {
            line: line.into(),
            cursor: CursorPosition(line.len()),
            context: ShellContext::default(),
            explicit: true,
        }
    }
    #[test]
    fn only_completes_command_position() {
        assert_eq!(command_token("  car").unwrap().value, "car");
        assert!(command_token("git sta").is_none());
        assert_eq!(command_token("git status && car").unwrap().value, "car");
        assert_eq!(command_token("echo x | car").unwrap().value, "car");
        assert!(command_token("echo 'x | car").is_none());
    }
    #[cfg(unix)]
    #[test]
    fn executable_filter_deduplication_and_insertion_range() {
        use std::os::unix::fs::PermissionsExt;
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("aurea-path-completion-{}-{id}", std::process::id()));
        let first = root.join("first");
        let second = root.join("second");
        fs::create_dir_all(&first).unwrap();
        fs::create_dir_all(&second).unwrap();
        let executable = first.join("aurea-tool");
        fs::write(&executable, "#!/bin/sh\n").unwrap();
        fs::set_permissions(&executable, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(second.join("aurea-tool"), "duplicate").unwrap();
        fs::set_permissions(second.join("aurea-tool"), fs::Permissions::from_mode(0o644)).unwrap();
        fs::write(first.join("aurea-data"), "not executable").unwrap();
        let provider =
            PathCommandProvider::from_directories([first.clone(), second.clone()], 10, 100);
        let found = provider.complete(&request("aurea-t")).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].display, "aurea-tool");
        assert_eq!(found[0].kind, CompletionKind::Command);
        assert_eq!(found[0].replace_start, 0);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn candidate_limit_is_applied_after_deterministic_sorting() {
        use std::os::unix::fs::PermissionsExt;
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("aurea-path-order-{}-{id}", std::process::id()));
        fs::create_dir_all(&root).unwrap();

        // Deliberately create entries in an order different from the expected result.
        for name in ["aurea-zeta", "aurea-alpha", "aurea-beta"] {
            let path = root.join(name);
            fs::write(&path, "#!/bin/sh\n").unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }

        let provider = PathCommandProvider::from_directories([root.clone()], 2, 100);
        let found = provider.complete(&request("aurea-")).unwrap();
        assert_eq!(
            found
                .iter()
                .map(|candidate| candidate.display.as_str())
                .collect::<Vec<_>>(),
            vec!["aurea-alpha", "aurea-beta"]
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn does_not_complete_arguments() {
        let provider = PathCommandProvider::from_directories([PathBuf::from("/bin")], 10, 100);
        assert!(provider.complete(&request("echo ls")).unwrap().is_empty());
    }
