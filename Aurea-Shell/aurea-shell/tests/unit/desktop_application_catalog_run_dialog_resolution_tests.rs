// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-shell
// Copyright (C) 2026 Alessandro Ceccarelli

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
