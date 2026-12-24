// SPDX-License-Identifier: GPL-3.0-or-later
//! Lifecycle contract implemented by each owning service.

/// Lifecycle operations implemented by an owning AURORA service.
pub trait ServiceLifecycle: Send + Sync + 'static {
    /// Acquires resources and makes the service contract available.
    fn start(&self) -> Result<(), String>;

    /// Stops new work and releases resources owned by the service.
    fn stop(&self) -> Result<(), String>;
}
