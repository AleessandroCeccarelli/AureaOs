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
#[path = "../tests/unit/command_provider_tests.rs"]
mod tests;
