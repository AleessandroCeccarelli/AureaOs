// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Print Client
// Copyright (C) 2026 Alessandro Ceccarelli

//! Printing for every AureaOS application.
//!
//! An application asks this crate for the printers the system knows and
//! hands it a finished PDF with the user's choices; CUPS does the rest. The
//! crate speaks IPP over CUPS's local socket only — it never opens a network
//! connection itself; network printers reach it as CUPS queues — and
//! never installs or changes printers: that belongs to the Printers &
//! Scanners section of System Settings.

mod client;
mod error;
mod http;
pub mod ipp;
mod job;
mod printer;
mod request;

pub use client::{PrintClient, SYSTEM_SOCKET};
pub use error::PrintClientError;
pub use job::{JobId, JobInfo, JobState};
pub use printer::{Connection, Printer, PrinterState};
pub use request::{Orientation, PrintRequest, Scale, Sides, valid_printer_name};
