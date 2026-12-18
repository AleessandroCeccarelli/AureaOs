// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session startup of the system Clipboard service endpoint.
//!
//! The Shell owns the one `ClipboardService`. Applications reach it through
//! the SDK (`aurea_clipboard::ipc::session_application_context`) over a Unix
//! socket in the user's runtime directory; ordinary application-to-application
//! paste keeps using the standard Wayland data-device path and never passes
//! through here. One file per responsibility:
//!
//! - `runtime_directory`: the private `$XDG_RUNTIME_DIR/aureaos` directory
//! - `stale_socket`: cleanup of a socket left by a crashed Shell
//! - `identity`: kernel/logind/installed-application caller resolution
//! - `permissions`: the permission broker with Clipboard policy and grants
//! - `session`: the manager that composes the parts and starts the listener

mod identity;
mod permissions;
mod runtime_directory;
mod session;
mod stale_socket;

pub use session::ClipboardIpcSession;
