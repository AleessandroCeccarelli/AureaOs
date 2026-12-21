// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Push
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::*;

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("aurea-push-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn registration(token: &str, last: Option<&str>) -> Registration {
    Registration {
        token: ConnectorToken::new(token).unwrap(),
        app: AppId::new("org.example.App").unwrap(),
        description: "Example app".into(),
        topic: new_topic().unwrap(),
        last_message_id: last.map(str::to_owned),
    }
}

#[test]
fn file_roundtrip_keeps_registrations() {
    let mut set = Registrations::default();
    set.insert(registration("t1", Some("m9")));
    set.insert(registration("t2", None));
    assert_eq!(parse_registrations(&render_registrations(&set)), set);
}

#[test]
fn damaged_lines_are_skipped_not_fatal() {
    let mut set = Registrations::default();
    set.insert(registration("good", None));
    let text = format!(
        "{}garbage line\nbad\tapp\tnot-a-topic\t-\tx\n",
        render_registrations(&set)
    );
    assert_eq!(parse_registrations(&text), set);
}

#[test]
fn registration_set_is_bounded() {
    let mut set = Registrations::default();
    for i in 0..Registrations::MAX {
        assert!(set.insert(registration(&format!("t{i}"), None)));
    }
    assert!(!set.insert(registration("overflow", None)));
    assert!(set.insert(registration("t0", Some("again"))));
}

#[test]
fn store_persists_registrations_and_server() {
    let dir = temp_dir("store");
    let store = RegistrationStore::new(&dir);
    assert!(store.load().is_empty());
    assert_eq!(store.load_server(), PushServer::default());
    let mut set = Registrations::default();
    set.insert(registration("t1", None));
    store.save(&set).unwrap();
    let server = PushServer::parse("https://push.example.org").unwrap();
    store.save_server(&server).unwrap();
    assert_eq!(store.load(), set);
    assert_eq!(store.load_server(), server);
    let _ = std::fs::remove_dir_all(dir);
}
