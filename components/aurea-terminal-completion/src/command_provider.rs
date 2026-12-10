// SPDX-License-Identifier: GPL-3.0-or-later
use crate::{
    CompletionCandidate, CompletionError, CompletionKind, CompletionProvider, CompletionRequest,
    InsertMode, ProviderId, ProviderKind,
};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::{
    collections::HashSet,
    env, fs,
    path::{Path, PathBuf},
};

/// Local PATH executable suggestions. Candidates are never executed.
/// Traversal and output are bounded; recreate this provider to refresh PATH.
pub struct PathCommandProvider {
    directories: Vec<PathBuf>,
    max_candidates: usize,
    max_scanned_entries: usize,
}
impl PathCommandProvider {
    pub fn new(max_candidates: usize, max_scanned_entries: usize) -> Self {
        let directories: Vec<PathBuf> = env::var_os("PATH")
            .map(|value| env::split_paths(&value).collect())
            .unwrap_or_default();
        Self::from_directories(directories, max_candidates, max_scanned_entries)
    }
    pub fn from_directories(
        directories: impl IntoIterator<Item = PathBuf>,
        max_candidates: usize,
        max_scanned_entries: usize,
    ) -> Self {
        Self {
            directories: directories
                .into_iter()
                .filter(|p| !p.as_os_str().is_empty())
                .collect(),
            max_candidates: max_candidates.max(1),
            max_scanned_entries: max_scanned_entries.max(1),
        }
    }
    fn is_executable(path: &Path) -> bool {
        let Ok(metadata) = fs::metadata(path) else {
            return false;
        };
        if !metadata.is_file() {
            return false;
        }
        #[cfg(unix)]
        {
            metadata.permissions().mode() & 0o111 != 0
        }
        #[cfg(not(unix))]
        {
            true
        }
    }
}
impl Default for PathCommandProvider {
    fn default() -> Self {
        Self::new(128, 4096)
    }
}
impl CompletionProvider for PathCommandProvider {
    fn id(&self) -> ProviderId {
        ProviderId::new("path-commands").expect("static provider ID is valid")
    }
    fn kind(&self) -> ProviderKind {
        ProviderKind::Local
    }
    fn complete(
        &self,
        request: &CompletionRequest,
    ) -> Result<Vec<CompletionCandidate>, CompletionError> {
        if !request.validate() {
            return Err(CompletionError::InvalidCursor);
        }
        let Some(token) = command_token(request.prefix()) else {
            return Ok(Vec::new());
        };
        let mut candidates = Vec::new();
        let mut seen = HashSet::new();
        let mut scanned = 0usize;
        'directories: for directory in &self.directories {
            let Ok(entries) = fs::read_dir(directory) else {
                continue;
            };
            for entry in entries {
                if scanned >= self.max_scanned_entries {
                    break 'directories;
                }
                scanned += 1;
                let Ok(entry) = entry else {
                    continue;
                };
                let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                    continue;
                };
                if !name.starts_with(token.value)
                    || seen.contains(&name)
                    || !Self::is_executable(&entry.path())
                {
                    continue;
                }
                seen.insert(name.clone());
                let mut candidate =
                    CompletionCandidate::new(&name, &name, CompletionKind::Command).with_score(120);
                candidate.replace_start = token.start;
                candidate.insert_mode = InsertMode::ReplacePrefix;
                candidate.identity = Some(format!("path:{}", name));
                candidates.push(candidate);
            }
        }
        candidates.sort_by(|a, b| {
            a.display
                .to_lowercase()
                .cmp(&b.display.to_lowercase())
                .then_with(|| a.display.cmp(&b.display))
        });
        candidates.truncate(self.max_candidates);
        Ok(candidates)
    }
}
struct CommandToken<'a> {
    value: &'a str,
    start: usize,
}

/// Current token if it occupies command position. Quoted/escaped forms are
/// intentionally delegated to shell-native completion.
fn command_token(prefix: &str) -> Option<CommandToken<'_>> {
    let bytes = prefix.as_bytes();
    let mut segment_start = 0usize;
    let mut index = 0usize;
    let mut quote = None;
    let mut escaped = false;
    while index < bytes.len() {
        let ch = prefix[index..].chars().next()?;
        let width = ch.len_utf8();
        if escaped {
            escaped = false;
            index += width;
            continue;
        }
        if ch == '\\' && quote != Some('\'') {
            escaped = true;
            index += width;
            continue;
        }
        if let Some(active) = quote {
            if ch == active {
                quote = None;
            }
            index += width;
            continue;
        }
        if ch == '\'' || ch == '"' {
            quote = Some(ch);
            index += width;
            continue;
        }
        let rest = &prefix[index..];
        let op_len = if rest.starts_with("&&") || rest.starts_with("||") {
            2
        } else if ch == ';' || ch == '|' || ch == '\n' {
            width
        } else {
            0
        };
        if op_len > 0 {
            segment_start = index + op_len;
            index += op_len;
            continue;
        }
        index += width;
    }
    if quote.is_some() || escaped {
        return None;
    }
    let segment = &prefix[segment_start..];
    if segment.trim().is_empty() {
        return Some(CommandToken {
            value: "",
            start: prefix.len(),
        });
    }
    let leading = segment.len() - segment.trim_start().len();
    let command = &segment[leading..];
    if command.chars().any(char::is_whitespace)
        || command
            .chars()
            .any(|c| c == '\'' || c == '"' || c == '$' || c == '\\' || c as u32 == 96)
    {
        return None;
    }
    Some(CommandToken {
        value: command,
        start: segment_start + leading,
    })
}

#[cfg(test)]
mod tests {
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
}
