// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Push
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::*;

#[test]
fn server_accepts_https_and_loopback_http_only() {
    assert!(PushServer::parse("https://ntfy.example.org/").is_ok());
    assert!(PushServer::parse("http://localhost:2586").is_ok());
    assert_eq!(
        PushServer::parse("http://ntfy.example.org"),
        Err(ServerError::InsecureScheme)
    );
    assert_eq!(PushServer::parse("  "), Err(ServerError::Empty));
    assert_eq!(PushServer::parse("ntfy.sh"), Err(ServerError::Malformed));
    assert_eq!(
        PushServer::parse("https://a.b/x?y=1"),
        Err(ServerError::Malformed)
    );
}

#[test]
fn endpoint_and_stream_urls_are_built_without_double_slashes() {
    let server = PushServer::parse("https://ntfy.example.org/").unwrap();
    assert_eq!(
        server.endpoint("aurea-x").0,
        "https://ntfy.example.org/aurea-x"
    );
    assert_eq!(
        server.stream_url("aurea-x", None),
        "https://ntfy.example.org/aurea-x/json"
    );
    assert_eq!(
        server.stream_url("aurea-x", Some("abc")),
        "https://ntfy.example.org/aurea-x/json?since=abc"
    );
}
