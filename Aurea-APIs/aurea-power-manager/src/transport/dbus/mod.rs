// SPDX-License-Identifier: GPL-3.0-or-later
//! Session-bus transport for the public AureaOS Power1 contract.
mod interface;
mod server;
mod shell_handle;
pub use interface::PowerDbusInterface;
pub use server::{run, start_in_process};
pub use shell_handle::ShellConfirmationHandle;
