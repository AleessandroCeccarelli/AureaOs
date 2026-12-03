// SPDX-License-Identifier: GPL-3.0-or-later
//! Platform adapters for authorized power transitions.
mod unavailable;
pub use unavailable::UnavailableBackend;
/// Executes semantic power actions through a native platform API.
pub trait PowerBackend: Send + Sync {
    fn execute(&self, action: crate::PowerAction) -> crate::Result<()>;
    fn identifier(&self) -> &'static str;
}
