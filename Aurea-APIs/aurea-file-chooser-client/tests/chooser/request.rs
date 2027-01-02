// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — File Chooser Client
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_file_chooser_client::{
    ChooserError, FileChooser, Filter, OpenRequest, PortalFileChooser,
};

fn filter(name: &str, patterns: &[&str]) -> Filter {
    Filter {
        name: name.to_owned(),
        patterns: patterns.iter().map(|p| (*p).to_owned()).collect(),
    }
}

/// A chooser on an address nothing listens on: a request that is refused
/// never gets as far as connecting, so the error tells which check fired.
fn ask(request: OpenRequest) -> ChooserError {
    PortalFileChooser::at_address("unix:path=/nonexistent/aurea-test-bus")
        .open(&request)
        .unwrap_err()
}

#[test]
fn a_bad_request_is_refused_before_connecting() {
    let bad = [
        OpenRequest {
            title: "a\0b".into(),
            filters: vec![],
        },
        OpenRequest {
            title: "t".into(),
            filters: vec![filter("Empty", &[])],
        },
        OpenRequest {
            title: "t".into(),
            filters: vec![filter("Blank", &[""])],
        },
        OpenRequest {
            title: "x".repeat(1000),
            filters: vec![],
        },
    ];
    for request in bad {
        assert_eq!(ask(request), ChooserError::InvalidRequest);
    }
}

#[test]
fn a_missing_bus_is_unavailable() {
    let request = OpenRequest {
        title: "Open".into(),
        filters: vec![filter("PDF", &["*.pdf"])],
    };
    assert_eq!(ask(request), ChooserError::Unavailable);
}
