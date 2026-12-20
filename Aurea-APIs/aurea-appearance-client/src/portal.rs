// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Appearance Client
// Copyright (C) 2026 Alessandro Ceccarelli

//! Reading and following the portal's appearance settings.

use zbus::blocking::connection::Builder;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::OwnedValue;

pub(crate) const NAMESPACE: &str = "org.freedesktop.appearance";
pub(crate) const COLOR_SCHEME: &str = "color-scheme";
pub(crate) const CONTRAST: &str = "contrast";

const DEST: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const INTERFACE: &str = "org.freedesktop.portal.Settings";

/// Where to connect.
#[derive(Clone)]
pub(crate) enum BusTarget {
    Session,
    Address(String),
}

pub(crate) fn connect(target: &BusTarget) -> Option<Connection> {
    match target {
        BusTarget::Session => Connection::session().ok(),
        BusTarget::Address(address) => Builder::address(address.as_str()).ok()?.build().ok(),
    }
}

pub(crate) fn proxy(connection: &Connection) -> Option<Proxy<'static>> {
    Proxy::new(connection, DEST, PATH, INTERFACE).ok()
}

/// One `u32` setting, or `None` when the portal does not provide it.
pub(crate) fn read_u32(proxy: &Proxy<'_>, key: &str) -> Option<u32> {
    let value: OwnedValue = proxy.call("ReadOne", &(NAMESPACE, key)).ok()?;
    u32::try_from(&value).ok()
}

/// A change announced by the portal: `(key, value)` of our namespace only.
pub(crate) fn changed_setting(message: &zbus::Message) -> Option<(String, u32)> {
    let (namespace, key, value): (String, String, OwnedValue) =
        message.body().deserialize().ok()?;
    if namespace != NAMESPACE {
        return None;
    }
    Some((key, u32::try_from(&value).ok()?))
}
