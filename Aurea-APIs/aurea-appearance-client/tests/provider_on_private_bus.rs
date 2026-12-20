// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Appearance Client
// Copyright (C) 2026 Alessandro Ceccarelli

//! The provider against a fake XDG Settings portal on a private bus.
//! Skipped when `dbus-daemon` is not installed.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aurea_appearance_client::{PortalAppearanceProvider, scheme_from_portal};
use aurea_desktop_api::appearance::{AppearanceProvider, ColorScheme};
use zbus::blocking::connection::Builder;
use zbus::zvariant::Value;

struct FakePortal {
    scheme: Arc<Mutex<u32>>,
}

#[zbus::interface(name = "org.freedesktop.portal.Settings")]
impl FakePortal {
    fn read_one(&self, namespace: String, key: String) -> zbus::fdo::Result<Value<'static>> {
        match (namespace.as_str(), key.as_str()) {
            ("org.freedesktop.appearance", "color-scheme") => {
                Ok(Value::U32(*self.scheme.lock().unwrap()))
            }
            _ => Err(zbus::fdo::Error::Failed("no such setting".into())),
        }
    }

    #[zbus(signal)]
    async fn setting_changed(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        namespace: &str,
        key: &str,
        value: Value<'_>,
    ) -> zbus::Result<()>;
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

fn wait_for(provider: &PortalAppearanceProvider, wanted: ColorScheme) -> bool {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if provider.snapshot().color_scheme == wanted {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

#[test]
fn follows_the_portal_value_and_its_changes() {
    let Some(bus) = private_bus() else {
        eprintln!("dbus-daemon not installed; skipping");
        return;
    };
    let scheme = Arc::new(Mutex::new(1u32));
    let service = Builder::address(bus.address.as_str())
        .unwrap()
        .name("org.freedesktop.portal.Desktop")
        .unwrap()
        .serve_at(
            "/org/freedesktop/portal/desktop",
            FakePortal {
                scheme: scheme.clone(),
            },
        )
        .unwrap()
        .build()
        .unwrap();

    let provider = PortalAppearanceProvider::on_address(&bus.address);
    assert!(wait_for(&provider, ColorScheme::Dark), "initial dark value");

    *scheme.lock().unwrap() = 2;
    let emitter =
        zbus::object_server::SignalEmitter::new(service.inner(), "/org/freedesktop/portal/desktop")
            .unwrap();
    zbus::block_on(FakePortal::setting_changed(
        &emitter,
        "org.freedesktop.appearance",
        "color-scheme",
        Value::U32(2),
    ))
    .unwrap();
    assert!(wait_for(&provider, ColorScheme::Light), "change to light");

    // Other namespaces and keys never disturb the scheme.
    zbus::block_on(FakePortal::setting_changed(
        &emitter,
        "org.gnome.desktop.interface",
        "color-scheme",
        Value::U32(1),
    ))
    .unwrap();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(provider.snapshot().color_scheme, ColorScheme::Light);
}

#[test]
fn without_a_portal_the_provider_stays_light() {
    let provider = PortalAppearanceProvider::on_address("unix:path=/nonexistent/aurea-test-bus");
    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(provider.snapshot().color_scheme, ColorScheme::Light);
}

#[test]
fn portal_values_map_to_schemes() {
    assert_eq!(scheme_from_portal(0), ColorScheme::Light);
    assert_eq!(scheme_from_portal(1), ColorScheme::Dark);
    assert_eq!(scheme_from_portal(2), ColorScheme::Light);
    assert_eq!(scheme_from_portal(99), ColorScheme::Light);
}
