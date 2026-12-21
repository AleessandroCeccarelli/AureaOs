// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! End-to-end test of the UnifiedPush distributor on a private bus: an
//! application registers, the (fake) server pushes, the application is called
//! back. Skipped when `dbus-daemon` is not installed.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use aurea_push::{PushTransport, RegistrationStore, Subscription, TransportEvent};
use aurea_shell::push_bus::PushBusSession;
use zbus::blocking::connection::Builder;

type Handler = Arc<dyn Fn(TransportEvent) + Send + Sync>;

#[derive(Default)]
struct FakeTransport {
    handlers: Mutex<Vec<Handler>>,
}
struct Idle;
impl Subscription for Idle {
    fn stop(&mut self) {}
}
impl PushTransport for FakeTransport {
    fn subscribe(&self, _url: String, on_event: Handler) -> Box<dyn Subscription> {
        self.handlers.lock().unwrap().push(on_event);
        Box::new(Idle)
    }
}

struct Connector {
    messages: Mutex<Sender<(String, Vec<u8>, String)>>,
}

#[zbus::interface(name = "org.unifiedpush.Connector1")]
impl Connector {
    fn message(&self, token: String, message: Vec<u8>, id: String) {
        let _ = self.messages.lock().unwrap().send((token, message, id));
    }
    fn new_endpoint(&self, _token: String, _endpoint: String) {}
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

const APP: &str = "org.example.PushApp";

#[test]
fn an_application_registers_and_receives_pushed_messages() {
    let Some(bus) = private_bus() else {
        eprintln!("dbus-daemon not installed; skipping");
        return;
    };
    let dir = std::env::temp_dir().join(format!("aurea-push-bus-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let transport = Arc::new(FakeTransport::default());
    let _session = PushBusSession::start_on(
        Builder::address(bus.address.as_str()).unwrap(),
        RegistrationStore::new(&dir),
        transport.clone(),
    )
    .unwrap();

    let (sender, received) = channel();
    let app = Builder::address(bus.address.as_str())
        .unwrap()
        .name(APP)
        .unwrap()
        .serve_at(
            "/org/unifiedpush/Connector",
            Connector {
                messages: Mutex::new(sender),
            },
        )
        .unwrap()
        .build()
        .unwrap();

    let reply = app
        .call_method(
            Some("org.unifiedpush.Distributor.aureaos"),
            "/org/unifiedpush/Distributor",
            Some("org.unifiedpush.Distributor1"),
            "Register",
            &(APP, "token-1", "Push test"),
        )
        .unwrap();
    let (result, endpoint): (String, String) = reply.body().deserialize().unwrap();
    assert_eq!(result, "SUCCESS");
    assert!(endpoint.contains("/aurea-"));

    // Someone else's name cannot be registered.
    let reply = app
        .call_method(
            Some("org.unifiedpush.Distributor.aureaos"),
            "/org/unifiedpush/Distributor",
            Some("org.unifiedpush.Distributor1"),
            "Register",
            &("org.example.Other", "token-2", "Impostor"),
        )
        .unwrap();
    let (result, _): (String, String) = reply.body().deserialize().unwrap();
    assert_eq!(result, "REJECTED");

    let handler = transport.handlers.lock().unwrap()[0].clone();
    handler(TransportEvent::Message {
        id: "m1".into(),
        payload: b"ciao".to_vec(),
    });
    let (token, payload, id) = received.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(
        (token.as_str(), payload.as_slice(), id.as_str()),
        ("token-1", &b"ciao"[..], "m1")
    );
    let _ = std::fs::remove_dir_all(dir);
}
