// SPDX-License-Identifier: GPL-3.0-or-later
//! Platform adapters for authorized power transitions.
mod logind;
mod unavailable;
pub use logind::LogindBackend;
pub use unavailable::UnavailableBackend;
/// Executes semantic power actions through a native platform API.
pub trait PowerBackend: Send + Sync {
    fn execute(&self, action: crate::PowerAction) -> crate::Result<()>;
    fn identifier(&self) -> &'static str;
}
