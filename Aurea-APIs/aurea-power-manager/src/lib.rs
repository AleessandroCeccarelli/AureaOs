// SPDX-License-Identifier: GPL-3.0-or-later
//! Modular power-management service core.
//! Transport, caller authentication, policy, lifecycle and platform execution
//! are deliberately separate modules. No module invokes a shell.
pub mod backend;
pub mod confirmation;
pub mod error;
pub mod manager;
pub mod request;
pub mod request_store;
pub mod transport;
pub use aurea_desktop_api::power::{PowerAction, PowerRequestState};
pub use backend::{LogindBackend, PowerBackend, UnavailableBackend};
pub use confirmation::ConfirmationAuthority;
pub use error::{PowerManagerError, Result};
pub use manager::{PowerManager, PowerManagerConfig};
pub use request::{PowerRequest, PowerRequestSnapshot};
pub use request_store::RequestStore;
pub use transport::dbus::ShellConfirmationHandle;
