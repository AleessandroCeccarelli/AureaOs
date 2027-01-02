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
