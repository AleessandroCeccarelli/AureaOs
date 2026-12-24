// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Safe application-name resolution for the Shell-owned Run dialog.
//!
//! This resolver intentionally accepts application identities only. It never
//! interprets a query as a command line, executable path, URI or shell script.

use super::InstalledApplication;

/// Maximum query length accepted by the Run dialog resolver.
pub const RUN_DIALOG_MAX_QUERY_CHARS: usize = 120;

/// Result of resolving a Run dialog query against installed desktop entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunDialogResolution {
    /// Exactly one installed application matched; launch by this catalog ID.
    LaunchApplication { desktop_entry_id: String },
    /// Several equally strong matches require an explicit user choice.
    Ambiguous { desktop_entry_ids: Vec<String> },
    /// No installed application matched the query.
    NotFound,
    /// The query is empty, oversized, or contains command/path syntax.
    InvalidQuery,
}

/// Resolves a query only against the Shell's installed application snapshot.
pub fn resolve_application_query(
    query: &str,
    applications: &[InstalledApplication],
) -> RunDialogResolution {
    let query = query.trim();
    if query.is_empty()
        || query.chars().count() > RUN_DIALOG_MAX_QUERY_CHARS
        || query.chars().any(char::is_control)
        // Command-line flags (`sh -c ...`) are never part of an application name.
        || query.split_whitespace().any(|word| word.starts_with('-'))
        || query.chars().any(|character| {
            matches!(
                character,
                '/' | '\\' | ';' | '|' | '&' | '$' | '`' | '\'' | '"' | '<' | '>' | '(' | ')'
            )
        })
    {
        return RunDialogResolution::InvalidQuery;
    }

    let normalized = normalize(query);
    let mut matches: Vec<(u8, &InstalledApplication)> = applications
        .iter()
        .filter_map(|application| {
            let name = normalize(application.name());
            let desktop_id = normalize(application.desktop_entry_id());
            let comment = application.comment().map(normalize);
            let keywords = application.keywords().iter().map(|value| normalize(value));
            let categories = application
                .categories()
                .iter()
                .map(|value| normalize(value));

            let score = if name == normalized || desktop_id == normalized {
                Some(0)
            } else if name.starts_with(&normalized) || desktop_id.starts_with(&normalized) {
                Some(1)
            } else if name.contains(&normalized)
                || desktop_id.contains(&normalized)
                || comment
                    .as_ref()
                    .is_some_and(|value| value.contains(&normalized))
                || keywords
                    .into_iter()
                    .any(|value| value.contains(&normalized))
                || categories
                    .into_iter()
                    .any(|value| value.contains(&normalized))
            {
                Some(2)
            } else {
                None
            }?;
            Some((score, application))
        })
        .collect();

    let Some(best_score) = matches.iter().map(|(score, _)| *score).min() else {
        return RunDialogResolution::NotFound;
    };
    matches.retain(|(score, _)| *score == best_score);
    matches.sort_by(|(_, left), (_, right)| {
        left.name()
            .to_lowercase()
            .cmp(&right.name().to_lowercase())
            .then_with(|| left.desktop_entry_id().cmp(right.desktop_entry_id()))
    });

    if matches.len() == 1 {
        RunDialogResolution::LaunchApplication {
            desktop_entry_id: matches[0].1.desktop_entry_id().to_owned(),
        }
    } else {
        RunDialogResolution::Ambiguous {
            desktop_entry_ids: matches
                .into_iter()
                .map(|(_, application)| application.desktop_entry_id().to_owned())
                .collect(),
        }
    }
}

fn normalize(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
