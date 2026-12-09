// SPDX-License-Identifier: GPL-3.0-or-later

use std::fs;
use std::path::{Path, PathBuf};

use crate::{
    CompletionCandidate, CompletionError, CompletionKind, CompletionProvider,
    CompletionRequest, InsertMode, ProviderId, ProviderKind,
};

/// Completes filesystem paths from the request's explicit working directory.
/// This provider is local-only and never reads file contents or shell history.
pub struct FilesystemPathProvider {
    max_entries: usize,
}

impl FilesystemPathProvider {
    pub fn new(max_entries: usize) -> Self {
        Self { max_entries: max_entries.max(1) }
    }
}

impl Default for FilesystemPathProvider {
    fn default() -> Self { Self::new(128) }
}

impl CompletionProvider for FilesystemPathProvider {
    fn id(&self) -> ProviderId {
        ProviderId::new("filesystem-path").expect("static provider ID is valid")
    }

    fn kind(&self) -> ProviderKind { ProviderKind::Local }

    fn complete(&self, request: &CompletionRequest) -> Result<Vec<CompletionCandidate>, CompletionError> {
        if !request.validate() { return Err(CompletionError::InvalidCursor); }
        let Some(cwd) = request.context.working_directory.as_deref() else { return Ok(Vec::new()); };
        let Some(token) = current_unquoted_token(request.prefix()) else { return Ok(Vec::new()); };

        let (directory_part, name_prefix) = split_path_prefix(token.value);
        let directory = resolve_directory(Path::new(cwd), directory_part);
        let entries = fs::read_dir(&directory).map_err(|error| CompletionError::ProviderFailed {
            provider: self.id(),
            message: error.to_string(),
        })?;

        let mut candidates = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|error| CompletionError::ProviderFailed {
                provider: self.id(),
                message: error.to_string(),
            })?;
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else { continue; };
            if !name.starts_with(name_prefix) { continue; }

            let metadata = entry.metadata().map_err(|error| CompletionError::ProviderFailed {
                provider: self.id(),
                message: error.to_string(),
            })?;
            let is_directory = metadata.is_dir();
            let kind = if is_directory { CompletionKind::Directory } else { CompletionKind::File };
            let mut insertion = format!("{}{}", directory_part, name);
            if is_directory { insertion.push('/'); }

            let mut candidate = CompletionCandidate::new(&name, insertion, kind)
                .with_score(if is_directory { 110 } else { 100 });
            candidate.replace_start = token.start;
            candidate.insert_mode = InsertMode::ReplacePrefix;
            candidates.push(candidate);
            if candidates.len() >= self.max_entries { break; }
        }

        candidates.sort_by(|left, right| {
            left.display.to_lowercase().cmp(&right.display.to_lowercase())
        });
        Ok(candidates)
    }
}

struct CurrentToken<'a> {
    value: &'a str,
    start: usize,
}

/// Quoted and escaped tokens are left to shell-native completion providers.
fn current_unquoted_token(prefix: &str) -> Option<CurrentToken<'_>> {
    let mut start = 0;
    let mut quote = None;
    let mut escaped = false;

    for (index, character) in prefix.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if character as u32 == 92 && quote != Some('\'') {
            escaped = true;
            continue;
        }
        if let Some(active_quote) = quote {
            if character == active_quote {
                quote = None;
            }
            continue;
        }
        match character {
            '\'' | '"' => quote = Some(character),
            value if value.is_whitespace() => start = index + value.len_utf8(),
            _ => {}
        }
    }

    let value = &prefix[start..];
    if value.chars().any(|character| matches!(character as u32, 34 | 36 | 39 | 92 | 96)) {
        return None;
    }
    Some(CurrentToken { value, start })
}

fn split_path_prefix(value: &str) -> (&str, &str) {
    match value.rfind('/') {
        Some(index) => value.split_at(index + 1),
        None => ("", value),
    }
}

fn resolve_directory(working_directory: &Path, typed_directory: &str) -> PathBuf {
    let typed = Path::new(typed_directory);
    if typed.is_absolute() { typed.to_path_buf() } else { working_directory.join(typed) }
}

#[cfg(test)]
mod tests {
    use super::{current_unquoted_token, split_path_prefix};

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
        assert_eq!(current_unquoted_token("echo 'quoted' src/ma").unwrap().value, "src/ma");
    }

    #[test]
    fn path_prefix_keeps_typed_directory() {
        assert_eq!(split_path_prefix("src/com"), ("src/", "com"));
        assert_eq!(split_path_prefix("/usr/bi"), ("/usr/", "bi"));
        assert_eq!(split_path_prefix("cargo"), ("", "cargo"));
    }
}
