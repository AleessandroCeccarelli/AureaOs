// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native discovery of installed Freedesktop application entries.

use std::{
    collections::{HashMap, HashSet},
    env, fs,
    path::{Path, PathBuf},
};

const MAX_DESKTOP_ENTRY_BYTES: u64 = 256 * 1024;

/// A visible, launchable application discovered from a Freedesktop Desktop Entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledApplication {
    desktop_entry_id: String,
    name: String,
    icon: Option<String>,
    comment: Option<String>,
    categories: Vec<String>,
    keywords: Vec<String>,
}

impl InstalledApplication {
    pub fn desktop_entry_id(&self) -> &str {
        &self.desktop_entry_id
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn icon(&self) -> Option<&str> {
        self.icon.as_deref()
    }
    pub fn comment(&self) -> Option<&str> {
        self.comment.as_deref()
    }
    pub fn categories(&self) -> &[String] {
        &self.categories
    }
    pub fn keywords(&self) -> &[String] {
        &self.keywords
    }
}

/// Ordered snapshot of applications visible to the current desktop session.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ApplicationCatalog {
    applications: Vec<InstalledApplication>,
}

impl ApplicationCatalog {
    /// Discovers applications using XDG precedence: user data first, then system data.
    ///
    /// Higher-priority entries shadow lower-priority entries with the same desktop
    /// ID, including Hidden tombstones. Files are metadata only; Exec is never
    /// interpreted or executed by the catalog.
    pub fn discover() -> Self {
        let mut roots = Vec::new();
        if let Some(home) = env::var_os("XDG_DATA_HOME").filter(|value| !value.is_empty()) {
            roots.push(PathBuf::from(home).join("applications"));
        } else if let Some(home) = env::var_os("HOME").filter(|value| !value.is_empty()) {
            roots.push(PathBuf::from(home).join(".local/share/applications"));
        }

        let data_dirs = env::var_os("XDG_DATA_DIRS")
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_else(|| "/usr/local/share:/usr/share".to_owned());
        roots.extend(
            env::split_paths(std::ffi::OsStr::new(&data_dirs))
                .filter(|path| !path.as_os_str().is_empty())
                .map(|path| path.join("applications")),
        );

        Self::discover_from_roots(roots)
    }

    /// Discovers from explicit roots, ordered from highest to lowest precedence.
    pub fn discover_from_roots(roots: impl IntoIterator<Item = PathBuf>) -> Self {
        let mut seen = HashSet::new();
        let mut applications = Vec::new();
        for root in roots {
            let mut files = Vec::new();
            collect_desktop_files(&root, &root, &mut files);
            files.sort();
            for path in files {
                let Some(id) = desktop_entry_id(&root, &path) else {
                    continue;
                };
                if !seen.insert(id.clone()) {
                    continue;
                }
                let Ok(metadata) = fs::metadata(&path) else {
                    continue;
                };
                if metadata.len() > MAX_DESKTOP_ENTRY_BYTES {
                    continue;
                }
                let Ok(contents) = fs::read_to_string(&path) else {
                    continue;
                };
                let Some(entry) = parse_entry(&id, &contents) else {
                    continue;
                };
                if !entry.hidden && entry.visible && entry.launchable {
                    applications.push(entry.application);
                }
            }
        }
        applications.sort_by(|left, right| {
            left.name
                .to_lowercase()
                .cmp(&right.name.to_lowercase())
                .then_with(|| left.desktop_entry_id.cmp(&right.desktop_entry_id))
        });
        Self { applications }
    }

    pub fn applications(&self) -> &[InstalledApplication] {
        &self.applications
    }

    pub fn find(&self, desktop_entry_id: &str) -> Option<&InstalledApplication> {
        self.applications
            .iter()
            .find(|app| app.desktop_entry_id == desktop_entry_id)
    }
}

fn collect_desktop_files(root: &Path, directory: &Path, output: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            collect_desktop_files(root, &path, output);
        } else if kind.is_file() && path.extension().is_some_and(|ext| ext == "desktop") {
            output.push(path);
        }
    }
    let _ = root;
}

fn desktop_entry_id(root: &Path, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(root).ok()?;
    let mut id = relative.to_str()?.replace(std::path::MAIN_SEPARATOR, "-");
    if id.is_empty()
        || id.len() > 255
        || !id.ends_with(".desktop")
        || !id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
    {
        return None;
    }
    Some(std::mem::take(&mut id))
}

#[derive(Default)]
struct ParsedEntry {
    section: String,
    values: HashMap<String, String>,
}

fn parse_entry(id: &str, contents: &str) -> Option<ParsedApplication> {
    let mut parsed = ParsedEntry::default();
    let mut in_main = false;
    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            parsed.section = line[1..line.len() - 1].to_owned();
            in_main = parsed.section == "Desktop Entry";
            continue;
        }
        if !in_main {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if key.is_empty() {
            continue;
        }
        parsed
            .values
            .entry(key.to_owned())
            .or_insert_with(|| unescape_value(value));
    }

    let values = parsed.values;
    if values.get("Type").map(String::as_str) != Some("Application") {
        return None;
    }
    let hidden = bool_value(values.get("Hidden"));
    let visible = !bool_value(values.get("NoDisplay")) && desktop_environment_visible(&values);
    let has_launch_action = values
        .get("Exec")
        .is_some_and(|command| !command.trim().is_empty())
        || bool_value(values.get("DBusActivatable"));
    let launchable = has_launch_action
        && values
            .get("TryExec")
            .is_none_or(|command| command_exists(command));
    let name = localized_value(&values, "Name").filter(|value| !value.trim().is_empty())?;
    let application = InstalledApplication {
        desktop_entry_id: id.to_owned(),
        name,
        icon: values
            .get("Icon")
            .filter(|value| !value.is_empty())
            .cloned(),
        comment: localized_value(&values, "Comment").filter(|value| !value.is_empty()),
        categories: split_list(values.get("Categories")),
        keywords: split_list(localized_value_ref(&values, "Keywords")),
    };
    Some(ParsedApplication {
        application,
        hidden,
        visible,
        launchable,
    })
}

struct ParsedApplication {
    application: InstalledApplication,
    hidden: bool,
    visible: bool,
    launchable: bool,
}

fn localized_value(values: &HashMap<String, String>, key: &str) -> Option<String> {
    localized_value_ref(values, key).cloned()
}

fn localized_value_ref<'a>(values: &'a HashMap<String, String>, key: &str) -> Option<&'a String> {
    let language = env::var("LANG").unwrap_or_default();
    let language = language.split('.').next().unwrap_or(&language);
    let language = language.split('@').next().unwrap_or(language);
    let candidates = [
        format!("{key}[{language}]"),
        format!("{key}[{}]", language.split('_').next().unwrap_or(language)),
        key.to_owned(),
    ];
    candidates
        .iter()
        .find_map(|candidate| values.get(candidate))
}

fn desktop_environment_visible(values: &HashMap<String, String>) -> bool {
    let current = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let desktops: Vec<&str> = current.split(':').filter(|item| !item.is_empty()).collect();
    let only = split_list(values.get("OnlyShowIn"));
    if !only.is_empty()
        && !only.iter().any(|item| {
            desktops
                .iter()
                .any(|desktop| desktop.eq_ignore_ascii_case(item))
        })
    {
        return false;
    }
    let excluded = split_list(values.get("NotShowIn"));
    !excluded.iter().any(|item| {
        desktops
            .iter()
            .any(|desktop| desktop.eq_ignore_ascii_case(item))
    })
}

fn bool_value(value: Option<&String>) -> bool {
    value.is_some_and(|value| value.eq_ignore_ascii_case("true"))
}

fn split_list(value: Option<&String>) -> Vec<String> {
    value
        .map(|value| {
            value
                .split(';')
                .filter(|item| !item.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn unescape_value(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            output.push(ch);
            continue;
        }
        match chars.next() {
            Some('s') => output.push(' '),
            Some('n') => output.push('\n'),
            Some('t') => output.push('\t'),
            Some('r') => output.push('\r'),
            Some('\\') => output.push('\\'),
            Some(other) => {
                output.push('\\');
                output.push(other);
            }
            None => output.push('\\'),
        }
    }
    output
}

fn command_exists(command: &str) -> bool {
    if command.is_empty() {
        return false;
    }
    let path = Path::new(command);
    if path.components().count() > 1 {
        return path.is_file();
    }
    env::var_os("PATH").is_some_and(|paths| {
        env::split_paths(&paths).any(|directory| directory.join(command).is_file())
    })
}

#[cfg(test)]
mod run_dialog_resolution_tests {
    use super::super::run_dialog::RunDialogResolution;
    use super::*;

    fn application(id: &str, name: &str, keywords: &[&str]) -> InstalledApplication {
        InstalledApplication {
            desktop_entry_id: id.to_owned(),
            name: name.to_owned(),
            icon: None,
            comment: None,
            categories: Vec::new(),
            keywords: keywords.iter().map(|value| (*value).to_owned()).collect(),
        }
    }

    #[test]
    fn run_query_resolves_exact_installed_application_identity() {
        let applications = vec![
            application(
                "org.example.Browser.desktop",
                "Browser",
                &["Web", "Internet"],
            ),
            application("org.example.Mail.desktop", "Mail", &["Email"]),
        ];
        assert_eq!(
            super::super::run_dialog::resolve_application_query("browser", &applications),
            RunDialogResolution::LaunchApplication {
                desktop_entry_id: "org.example.Browser.desktop".to_owned()
            }
        );
        assert_eq!(
            super::super::run_dialog::resolve_application_query(
                "org.example.Mail.desktop",
                &applications
            ),
            RunDialogResolution::LaunchApplication {
                desktop_entry_id: "org.example.Mail.desktop".to_owned()
            }
        );
    }

    #[test]
    fn run_query_rejects_shell_syntax_paths_and_empty_input() {
        let applications = vec![application("org.example.Terminal.desktop", "Terminal", &[])];
        for query in [
            "",
            "   ",
            "sh -c whoami",
            "/usr/bin/terminal",
            "a; b",
            "a | b",
            "`id`",
        ] {
            assert_eq!(
                super::super::run_dialog::resolve_application_query(query, &applications),
                RunDialogResolution::InvalidQuery,
                "query should be rejected: {query}"
            );
        }
    }

    #[test]
    fn run_query_returns_ambiguous_matches_in_stable_order() {
        let applications = vec![
            application("org.example.Beta.desktop", "Browser Beta", &[]),
            application("org.example.Alpha.desktop", "Browser Alpha", &[]),
        ];
        assert_eq!(
            super::super::run_dialog::resolve_application_query("browser", &applications),
            RunDialogResolution::Ambiguous {
                desktop_entry_ids: vec![
                    "org.example.Alpha.desktop".to_owned(),
                    "org.example.Beta.desktop".to_owned(),
                ]
            }
        );
    }

    #[test]
    fn run_query_supports_installed_application_keywords() {
        let applications = vec![application(
            "org.example.Mail.desktop",
            "Posta",
            &["email", "messaggi"],
        )];
        assert_eq!(
            super::super::run_dialog::resolve_application_query("email", &applications),
            RunDialogResolution::LaunchApplication {
                desktop_entry_id: "org.example.Mail.desktop".to_owned()
            }
        );
    }

    #[test]
    fn run_query_does_not_launch_a_weak_match_when_exact_match_exists() {
        let applications = vec![
            application("org.example.Browser.desktop", "Browser", &[]),
            application("org.example.BrowserDev.desktop", "Browser Dev", &[]),
        ];
        assert_eq!(
            super::super::run_dialog::resolve_application_query("Browser", &applications),
            RunDialogResolution::LaunchApplication {
                desktop_entry_id: "org.example.Browser.desktop".to_owned()
            }
        );
    }
}
