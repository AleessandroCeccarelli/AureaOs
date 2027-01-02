// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — File Chooser Client
// Copyright (C) 2026 Alessandro Ceccarelli

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use aurea_file_chooser_client::{
    Choice, ChooserError, FileChooser, Filter, OpenRequest, PortalFileChooser,
};
use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

/// What the fake portal does with the next request.
#[derive(Clone)]
enum Answer {
    Uris(Vec<String>),
    Cancel,
    Fail(u32),
}

#[derive(Default)]
struct Seen {
    title: String,
    filters: usize,
    modal: bool,
    multiple: bool,
}

struct FakePortal {
    answer: Arc<Mutex<Answer>>,
    seen: Arc<Mutex<Seen>>,
    connection: Arc<Mutex<Option<Connection>>>,
}

#[zbus::interface(name = "org.freedesktop.portal.FileChooser")]
impl FakePortal {
    fn open_file(
        &self,
        #[zbus(header)] header: zbus::message::Header<'_>,
        _parent: String,
        title: String,
        options: HashMap<String, OwnedValue>,
    ) -> zbus::fdo::Result<OwnedObjectPath> {
        let sender = header
            .sender()
            .unwrap()
            .as_str()
            .trim_start_matches(':')
            .replace('.', "_");
        let token = String::try_from(options["handle_token"].try_clone().unwrap()).unwrap();
        let path = format!("/org/freedesktop/portal/desktop/request/{sender}/{token}");
        {
            let mut seen = self.seen.lock().unwrap();
            seen.title = title;
            seen.filters = options
                .get("filters")
                .map(|value| match &**value {
                    Value::Array(array) => array.len(),
                    _ => 0,
                })
                .unwrap_or(0);
            seen.modal = bool::try_from(options["modal"].try_clone().unwrap()).unwrap();
            seen.multiple = bool::try_from(options["multiple"].try_clone().unwrap()).unwrap();
        }
        let answer = self.answer.lock().unwrap().clone();
        let connection = self.connection.lock().unwrap().clone().unwrap();
        let signal_path = path.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(150));
            let (code, results): (u32, HashMap<&str, Value<'_>>) = match answer {
                Answer::Uris(uris) => (0, HashMap::from([("uris", Value::from(uris))])),
                Answer::Cancel => (1, HashMap::new()),
                Answer::Fail(code) => (code, HashMap::new()),
            };
            let object = ObjectPath::try_from(signal_path).unwrap();
            connection
                .emit_signal(
                    None::<&str>,
                    object,
                    "org.freedesktop.portal.Request",
                    "Response",
                    &(code, results),
                )
                .unwrap();
        });
        Ok(OwnedObjectPath::try_from(path).unwrap())
    }
}

struct PrivateBus {
    child: Child,
    address: String,
}
impl Drop for PrivateBus {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn private_bus() -> Option<PrivateBus> {
    let mut child = Command::new("dbus-daemon")
        .args(["--session", "--nofork", "--print-address=1"])
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let mut address = String::new();
    BufReader::new(child.stdout.take()?)
        .read_line(&mut address)
        .ok()?;
    Some(PrivateBus {
        child,
        address: address.trim().to_owned(),
    })
}

struct Fixture {
    _bus: PrivateBus,
    _service: Connection,
    chooser: PortalFileChooser,
    answer: Arc<Mutex<Answer>>,
    seen: Arc<Mutex<Seen>>,
}

fn fixture() -> Option<Fixture> {
    let bus = private_bus().or_else(|| {
        eprintln!("dbus-daemon not installed; skipping");
        None
    })?;
    let answer = Arc::new(Mutex::new(Answer::Cancel));
    let seen = Arc::new(Mutex::new(Seen::default()));
    let slot = Arc::new(Mutex::new(None));
    let service = Builder::address(bus.address.as_str())
        .unwrap()
        .name("org.freedesktop.portal.Desktop")
        .unwrap()
        .serve_at(
            "/org/freedesktop/portal/desktop",
            FakePortal {
                answer: answer.clone(),
                seen: seen.clone(),
                connection: slot.clone(),
            },
        )
        .unwrap()
        .build()
        .unwrap();
    *slot.lock().unwrap() = Some(service.clone());
    let chooser = PortalFileChooser::at_address(&bus.address);
    Some(Fixture {
        _bus: bus,
        _service: service,
        chooser,
        answer,
        seen,
    })
}

fn request() -> OpenRequest {
    OpenRequest {
        title: "Apri un documento".into(),
        filters: vec![
            Filter {
                name: "PDF".into(),
                patterns: vec!["*.pdf".into(), "*.PDF".into()],
            },
            Filter {
                name: "Immagini".into(),
                patterns: vec!["*.png".into()],
            },
        ],
    }
}

#[test]
fn the_chosen_file_comes_back_as_a_path() {
    let Some(fixture) = fixture() else { return };
    *fixture.answer.lock().unwrap() = Answer::Uris(vec!["file:///home/ada/a%20b.pdf".into()]);
    let choice = fixture.chooser.open(&request()).unwrap();
    assert_eq!(choice, Choice::Chosen(PathBuf::from("/home/ada/a b.pdf")));

    let seen = fixture.seen.lock().unwrap();
    assert_eq!(seen.title, "Apri un documento");
    assert_eq!(seen.filters, 2);
    assert!(seen.modal && !seen.multiple);
}

#[test]
fn closing_the_chooser_is_a_cancellation_not_an_error() {
    let Some(fixture) = fixture() else { return };
    *fixture.answer.lock().unwrap() = Answer::Cancel;
    assert_eq!(fixture.chooser.open(&request()).unwrap(), Choice::Cancelled);
}

#[test]
fn a_failure_code_is_reported() {
    let Some(fixture) = fixture() else { return };
    *fixture.answer.lock().unwrap() = Answer::Fail(2);
    assert_eq!(
        fixture.chooser.open(&request()).unwrap_err(),
        ChooserError::Failed(2)
    );
}

#[test]
fn an_answer_that_is_not_a_local_file_is_refused() {
    let Some(fixture) = fixture() else { return };
    *fixture.answer.lock().unwrap() = Answer::Uris(vec!["https://example.org/a.pdf".into()]);
    assert_eq!(
        fixture.chooser.open(&request()).unwrap_err(),
        ChooserError::Malformed
    );
}

#[test]
fn a_bus_without_the_portal_is_unavailable() {
    let Some(bus) = private_bus() else { return };
    let chooser = PortalFileChooser::at_address(&bus.address);
    assert_eq!(
        chooser.open(&request()).unwrap_err(),
        ChooserError::Unavailable
    );
}
