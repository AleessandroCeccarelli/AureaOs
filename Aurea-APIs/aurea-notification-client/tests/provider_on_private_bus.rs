// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Notification Client
// Copyright (C) 2026 Alessandro Ceccarelli

//! The provider against a fake `org.freedesktop.Notifications` on a private
//! bus. Skipped when `dbus-daemon` is not installed.

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

use aurea_desktop_api::notifications::{
    NotificationAction, NotificationError, NotificationProvider, NotificationRequest,
    NotificationUrgency,
};
use aurea_notification_client::FreedesktopNotificationProvider;
use zbus::blocking::connection::Builder;
use zbus::zvariant::OwnedValue;

#[derive(Default)]
struct Seen {
    notifies: Vec<(String, String, String, Vec<String>, u8)>,
    closed: Vec<u32>,
}

struct FakeService(Arc<Mutex<Seen>>);

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl FakeService {
    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        app_name: String,
        _replaces_id: u32,
        _icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        hints: HashMap<String, OwnedValue>,
        _timeout: i32,
    ) -> zbus::fdo::Result<u32> {
        if summary == "denied" {
            return Err(zbus::fdo::Error::AccessDenied("no".into()));
        }
        let urgency = hints
            .get("urgency")
            .and_then(|value| u8::try_from(value).ok())
            .unwrap_or(255);
        let mut seen = self.0.lock().unwrap();
        seen.notifies
            .push((app_name, summary, body, actions, urgency));
        Ok(41 + seen.notifies.len() as u32)
    }

    fn close_notification(&self, id: u32) -> zbus::fdo::Result<()> {
        self.0.lock().unwrap().closed.push(id);
        Ok(())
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

fn request(title: &str, urgency: NotificationUrgency) -> NotificationRequest {
    NotificationRequest::new(
        title,
        Some("body".into()),
        urgency,
        vec![NotificationAction::new("open", "Open").unwrap()],
    )
    .unwrap()
}

#[test]
fn publishes_dismisses_and_maps_service_errors() {
    let Some(bus) = private_bus() else {
        eprintln!("dbus-daemon not installed; skipping");
        return;
    };
    let seen = Arc::new(Mutex::new(Seen::default()));
    let _service = Builder::address(bus.address.as_str())
        .unwrap()
        .name("org.freedesktop.Notifications")
        .unwrap()
        .serve_at("/org/freedesktop/Notifications", FakeService(seen.clone()))
        .unwrap()
        .build()
        .unwrap();

    let provider = FreedesktopNotificationProvider::on_address("Aurea Terminal", &bus.address);

    let id = provider
        .publish(request("Done", NotificationUrgency::Critical))
        .unwrap();
    assert_eq!(id.as_str(), "42");
    {
        let seen = seen.lock().unwrap();
        let (app, title, body, actions, urgency) = &seen.notifies[0];
        assert_eq!(app, "Aurea Terminal");
        assert_eq!(title, "Done");
        assert_eq!(body, "body");
        assert_eq!(actions, &["open", "Open"]);
        assert_eq!(*urgency, 2);
    }

    provider.dismiss(&id).unwrap();
    assert_eq!(seen.lock().unwrap().closed, vec![42]);

    assert_eq!(
        provider
            .publish(request("denied", NotificationUrgency::Normal))
            .unwrap_err(),
        NotificationError::AccessDenied
    );
    // The connection survives a refusal.
    assert!(
        provider
            .publish(request("again", NotificationUrgency::Low))
            .is_ok()
    );
}

#[test]
fn reports_unavailable_when_no_bus_is_reachable() {
    let provider = FreedesktopNotificationProvider::on_address(
        "Aurea Terminal",
        "unix:path=/nonexistent/aurea-test-bus",
    );
    assert_eq!(
        provider
            .publish(request("x", NotificationUrgency::Normal))
            .unwrap_err(),
        NotificationError::Unavailable
    );
}
