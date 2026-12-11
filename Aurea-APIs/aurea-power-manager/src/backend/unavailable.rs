// SPDX-License-Identifier: GPL-3.0-or-later
//! Fail-closed backend until the Fedora logind adapter is installed.
use crate::{PowerAction, PowerBackend, PowerManagerError, Result};
#[derive(Debug, Default, Clone, Copy)]
pub struct UnavailableBackend;
impl PowerBackend for UnavailableBackend {
    fn execute(&self, _action: PowerAction) -> Result<()> {
        Err(PowerManagerError::BackendUnavailable)
    }
    fn identifier(&self) -> &'static str {
        "unavailable"
    }
}
