// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Push
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::*;

#[test]
fn ntfy_message_text_and_base64_payloads() {
    let text = r#"{"id":"m1","event":"message","topic":"t","message":"ciao"}"#;
    assert_eq!(
        parse_event(text),
        NtfyEvent::Message {
            id: "m1".into(),
            payload: b"ciao".to_vec()
        }
    );
    let binary = r#"{"id":"m2","event":"message","encoding":"base64","message":"AAH/"}"#;
    assert_eq!(
        parse_event(binary),
        NtfyEvent::Message {
            id: "m2".into(),
            payload: vec![0, 1, 255]
        }
    );
}

#[test]
fn ntfy_keepalive_open_and_garbage_are_quiet() {
    assert_eq!(parse_event(r#"{"event":"keepalive"}"#), NtfyEvent::Quiet);
    assert_eq!(parse_event(r#"{"event":"open"}"#), NtfyEvent::Quiet);
    assert_eq!(parse_event("not json"), NtfyEvent::Quiet);
    assert_eq!(
        parse_event(r#"{"id":"m","event":"message","encoding":"base64","message":"!!"}"#),
        NtfyEvent::Quiet
    );
}

#[test]
fn backoff_doubles_caps_and_resets() {
    let mut backoff = Backoff::new();
    assert_eq!(backoff.next_delay().as_secs(), 1);
    assert_eq!(backoff.next_delay().as_secs(), 2);
    for _ in 0..20 {
        backoff.next_delay();
    }
    assert_eq!(backoff.next_delay(), Backoff::MAX);
    backoff.reset();
    assert_eq!(backoff.next_delay(), Backoff::FIRST);
}

#[test]
fn topics_are_unique_and_valid() {
    let (a, b) = (new_topic().unwrap(), new_topic().unwrap());
    assert_ne!(a, b);
    assert!(is_valid_topic(&a));
    assert!(!is_valid_topic("aurea-short"));
    assert!(!is_valid_topic("other-00000000000000000000000000000000"));
}

#[test]
fn tokens_and_app_ids_are_validated() {
    assert!(ConnectorToken::new("abc-123").is_some());
    assert!(ConnectorToken::new("").is_none());
    assert!(ConnectorToken::new("a b").is_none());
    assert!(ConnectorToken::new("x".repeat(129)).is_none());
    assert!(AppId::new("org.example.App").is_some());
    assert!(AppId::new("bad name").is_none());
}
