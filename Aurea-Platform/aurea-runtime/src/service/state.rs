// SPDX-License-Identifier: GPL-3.0-or-later
//! Observable lifecycle states for AURORA services.

/// Observable lifecycle state of a registered service.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ServiceState {
    Registered,
    Starting,
    Ready,
    Stopping,
    Stopped,
    Failed,
}
