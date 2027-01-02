// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Print Client
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::ipp::Group;

/// What a printer is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrinterState {
    Idle,
    Processing,
    Stopped,
    Unknown,
}

/// How a printer is reached, as far as the print service says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Connection {
    /// Attached to this computer (USB and the like).
    Local,
    /// Reached over the network (IPP, raw socket, LPD, SMB, or a queue
    /// shared by another computer).
    Network,
    /// The service did not say.
    Unknown,
}

/// CUPS `printer-type` bit: the queue belongs to a remote server.
const TYPE_REMOTE: i32 = 0x2;

/// URI schemes of printers reached over the network.
const NETWORK_SCHEMES: [&str; 9] = [
    "ipp",
    "ipps",
    "http",
    "https",
    "socket",
    "lpd",
    "dnssd",
    "smb",
    "ippusb-network",
];

/// URI schemes of printers attached to this computer.
const LOCAL_SCHEMES: [&str; 7] = [
    "usb",
    "hp",
    "hpfax",
    "file",
    "parallel",
    "serial",
    "bluetooth",
];

fn connection_of(kind: Option<i32>, device_uri: &str) -> Connection {
    let scheme = device_uri.split(':').next().unwrap_or_default();
    if NETWORK_SCHEMES.contains(&scheme) {
        Connection::Network
    } else if LOCAL_SCHEMES.contains(&scheme) {
        Connection::Local
    } else if kind.is_some_and(|bits| bits & TYPE_REMOTE != 0) {
        Connection::Network
    } else {
        Connection::Unknown
    }
}

/// A printer the system knows. Adding, removing and configuring printers is
/// the business of System Settings, not of applications.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Printer {
    /// The queue name, the only thing needed to print to it.
    pub name: String,
    /// A human-readable description, when the queue has one.
    pub description: String,
    pub location: String,
    pub state: PrinterState,
    pub accepting_jobs: bool,
    /// How the printer is reached.
    pub connection: Connection,
    /// The service reports the printer cannot be reached right now (a network
    /// printer that is switched off or on another network).
    pub offline: bool,
    /// Whether the user's system default is this printer.
    pub is_default: bool,
    pub color: bool,
    pub two_sided: bool,
    /// Paper keywords the printer offers, e.g. `iso_a4_210x297mm`.
    pub media: Vec<String>,
}

impl Printer {
    pub(crate) fn from_group(group: &Group) -> Option<Self> {
        let name = group.text("printer-name")?.to_owned();
        let state = match group.integer("printer-state") {
            Some(3) => PrinterState::Idle,
            Some(4) => PrinterState::Processing,
            Some(5) => PrinterState::Stopped,
            _ => PrinterState::Unknown,
        };
        let reasons = group.texts("printer-state-reasons");
        let offline = reasons.iter().any(|reason| {
            let reason = reason.as_str();
            reason.starts_with("offline-report")
                || reason.starts_with("connecting-to-device")
                || reason.starts_with("shutdown")
        });
        let connection = connection_of(
            group.integer("printer-type"),
            group.text("device-uri").unwrap_or_default(),
        );
        let sides = group.texts("sides-supported");
        let colour_modes = group.texts("print-color-mode-supported");
        Some(Self {
            description: group.text("printer-info").unwrap_or_default().to_owned(),
            location: group
                .text("printer-location")
                .unwrap_or_default()
                .to_owned(),
            state,
            accepting_jobs: group.boolean("printer-is-accepting-jobs").unwrap_or(true),
            connection,
            offline,
            is_default: false,
            color: colour_modes.iter().any(|mode| mode == "color"),
            two_sided: sides.iter().any(|side| side.starts_with("two-sided")),
            media: group.texts("media-supported"),
            name,
        })
    }

    /// The name to show the user.
    pub fn display_name(&self) -> &str {
        if self.description.is_empty() {
            &self.name
        } else {
            &self.description
        }
    }
}
