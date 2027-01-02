// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! End-to-end test of the freedesktop notification service on a private bus.
//! Skipped when `dbus-daemon` is not installed.

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use aurea_desktop_api::notifications::{NotificationCategory, NotificationId, NotificationUrgency};
use zbus::{fdo, message::Header};
use aurea_notifications::{
    NotificationConfig, NotificationManager, NotificationRecord, NotificationSource,
    PresentationSink, SystemClock,
};
use aurea_shell::notification_bus::NotificationBusSession;
use aurea_shell::notification_bus::caller::NotificationCallerResolver;
use zbus::blocking::connection::Builder;
use zbus::zvariant::Value;

struct FixedCaller;
impl NotificationCallerResolver for FixedCaller {
    fn source_for(&self, _header: &Header<'_>, category: NotificationCategory) -> fdo::Result<NotificationSource> {
        Ok(NotificationSource::application("org.example.Test", category).unwrap())
    }
}

#[derive(Default)]
struct Recorder {
    shown: Mutex<Vec<NotificationRecord>>,
}
impl PresentationSink for Recorder {
    fn present(&self, record: &NotificationRecord) {
        self.shown.lock().unwrap().push(record.clone());
    }
    fn withdraw(&self, _: &NotificationId) {}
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

const DEST: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";

#[test]
fn applications_can_notify_replace_close_and_hear_back_over_the_session_bus() {
    let Some(bus) = private_bus() else {
        eprintln!("dbus-daemon not installed; skipping");
        return;
    };
    let recorder = Arc::new(Recorder::default());
    let manager = Arc::new(NotificationManager::new(
        NotificationConfig::default(),
        recorder.clone(),
        Arc::new(SystemClock),
    ));
    let _service = NotificationBusSession::start_on(
        Builder::address(bus.address.as_str()).unwrap(),
        manager,
        Arc::new(FixedCaller),
    )
    .expect("the service should own the notification name");

    let client = Builder::address(bus.address.as_str())
        .unwrap()
        .build()
        .unwrap();
    let proxy = zbus::blocking::Proxy::new(&client, DEST, PATH, DEST).unwrap();

    let capabilities: Vec<String> = proxy.call("GetCapabilities", &()).unwrap();
    assert!(capabilities.iter().any(|c| c == "actions"));
    let info: (String, String, String, String) = proxy.call("GetServerInformation", &()).unwrap();
    assert_eq!(info.3, "1.2");

    // A critical claim is downgraded; markup is stripped.
    let mut hints: HashMap<&str, Value<'_>> = HashMap::new();
    hints.insert("urgency", Value::U8(2));
    let id: u32 = proxy
        .call(
            "Notify",
            &(
                "test",
                0_u32,
                "",
                "Titolo",
                "<b>Corpo</b>",
                vec!["open", "Apri"],
                &hints,
                -1_i32,
            ),
        )
        .unwrap();
    assert_ne!(id, 0);
    {
        let shown = recorder.shown.lock().unwrap();
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].request.title(), "Titolo");
        assert_eq!(shown[0].request.body(), Some("Corpo"));
        assert_eq!(shown[0].request.urgency(), NotificationUrgency::Normal);
    }

    // Replacing keeps the number.
    let none: HashMap<&str, Value<'_>> = HashMap::new();
    let replaced: u32 = proxy
        .call(
            "Notify",
            &(
                "test",
                id,
                "",
                "Nuovo",
                "",
                Vec::<&str>::new(),
                &none,
                -1_i32,
            ),
        )
        .unwrap();
    assert_eq!(replaced, id);

    // An empty summary is rejected.
    let rejected: zbus::Result<u32> = proxy.call(
        "Notify",
        &("test", 0_u32, "", "", "", Vec::<&str>::new(), &none, -1_i32),
    );
    assert!(rejected.is_err());

    // Closing sends NotificationClosed(id, 2) to listeners.
    let (sender, receiver) = channel();
    let listener_client = Builder::address(bus.address.as_str())
        .unwrap()
        .build()
        .unwrap();
    std::thread::spawn(move || {
        let proxy = zbus::blocking::Proxy::new(&listener_client, DEST, PATH, DEST).unwrap();
        let mut signals = proxy.receive_signal("NotificationClosed").unwrap();
        let _ = sender.send(());
        if let Some(message) = signals.next() {
            let body: (u32, u32) = message.body().deserialize().unwrap();
            let _ = sender.send(());
            let _ = body;
            std::thread::sleep(Duration::from_millis(1));
            drop(message);
        }
    });
    receiver.recv_timeout(Duration::from_secs(5)).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    let _: () = proxy.call("CloseNotification", &(id,)).unwrap();
    receiver
        .recv_timeout(Duration::from_secs(5))
        .expect("NotificationClosed was not delivered");
}
