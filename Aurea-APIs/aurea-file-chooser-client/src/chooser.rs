// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — File Chooser Client
// Copyright (C) 2026 Alessandro Ceccarelli

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use zbus::blocking::connection::Builder;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

use crate::{ChooserError, OpenRequest, file_uri_to_path};

const DEST: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const CHOOSER: &str = "org.freedesktop.portal.FileChooser";
/// Makes each request's token unique within the process.
static NEXT: AtomicU32 = AtomicU32::new(0);

const REQUEST: &str = "org.freedesktop.portal.Request";

/// What the user did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    Chosen(PathBuf),
    /// The user closed the chooser without picking.
    Cancelled,
}

/// Something that can ask the user for a file. Applications take this, not
/// the portal, so tests can answer without a desktop.
pub trait FileChooser: Send + Sync {
    /// Waits for the user. Call from a worker thread.
    fn open(&self, request: &OpenRequest) -> Result<Choice, ChooserError>;
}

#[derive(Clone)]
enum Bus {
    Session,
    Address(String),
}

/// The system's file chooser, reached through the XDG portal.
#[derive(Clone)]
pub struct PortalFileChooser {
    bus: Bus,
}

impl PortalFileChooser {
    /// On the user's session bus.
    pub fn session() -> Self {
        Self { bus: Bus::Session }
    }

    /// On a given bus address; for tests.
    pub fn at_address(address: &str) -> Self {
        Self {
            bus: Bus::Address(address.to_owned()),
        }
    }

    fn connect(&self) -> Result<Connection, ChooserError> {
        match &self.bus {
            Bus::Session => Connection::session().map_err(|_| ChooserError::Unavailable),
            Bus::Address(address) => Builder::address(address.as_str())
                .and_then(|builder| builder.build())
                .map_err(|_| ChooserError::Unavailable),
        }
    }
}

/// The path the portal gives a request: the caller's unique bus name (without
/// the colon, dots as underscores) and the token the caller chose.
fn request_path(connection: &Connection, token: &str) -> Option<String> {
    let name = connection.unique_name()?.as_str().trim_start_matches(':');
    Some(format!(
        "/org/freedesktop/portal/desktop/request/{}/{token}",
        name.replace('.', "_")
    ))
}

impl FileChooser for PortalFileChooser {
    fn open(&self, request: &OpenRequest) -> Result<Choice, ChooserError> {
        request.validate()?;
        let connection = self.connect()?;
        let token = format!(
            "aurea{}_{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let expected = request_path(&connection, &token).ok_or(ChooserError::Unavailable)?;

        // Listen before asking, or a fast answer could be missed.
        let path = ObjectPath::try_from(expected.as_str()).map_err(|_| ChooserError::Malformed)?;
        let answers =
            Proxy::new(&connection, DEST, path, REQUEST).map_err(|_| ChooserError::Unavailable)?;
        let mut responses = answers
            .receive_signal("Response")
            .map_err(|_| ChooserError::Unavailable)?;

        let filters: Vec<(String, Vec<(u32, String)>)> = request
            .filters
            .iter()
            .map(|filter| {
                let patterns = filter
                    .patterns
                    .iter()
                    .map(|pattern| (0_u32, pattern.clone()))
                    .collect();
                (filter.name.clone(), patterns)
            })
            .collect();
        let mut options: HashMap<&str, Value<'_>> = HashMap::new();
        options.insert("handle_token", Value::from(token.as_str()));
        options.insert("modal", Value::from(true));
        options.insert("multiple", Value::from(false));
        if !filters.is_empty() {
            options.insert("filters", Value::from(filters));
        }

        let portal =
            Proxy::new(&connection, DEST, PATH, CHOOSER).map_err(|_| ChooserError::Unavailable)?;
        let handle: OwnedObjectPath = portal
            .call("OpenFile", &("", request.title.as_str(), options))
            .map_err(|_| ChooserError::Unavailable)?;
        if handle.as_str() != expected {
            return Err(ChooserError::Malformed);
        }

        let message = responses.next().ok_or(ChooserError::Unavailable)?;
        let (code, results): (u32, HashMap<String, OwnedValue>) = message
            .body()
            .deserialize()
            .map_err(|_| ChooserError::Malformed)?;
        match code {
            0 => {}
            1 => return Ok(Choice::Cancelled),
            other => return Err(ChooserError::Failed(other)),
        }
        let uris: Vec<String> = results
            .get("uris")
            .and_then(|value| Vec::<String>::try_from(value.try_clone().ok()?).ok())
            .ok_or(ChooserError::Malformed)?;
        match uris.first() {
            None => Ok(Choice::Cancelled),
            Some(uri) => file_uri_to_path(uri)
                .map(Choice::Chosen)
                .ok_or(ChooserError::Malformed),
        }
    }
}
