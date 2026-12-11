// SPDX-License-Identifier: GPL-3.0-or-later
//! Trust boundary for confirmation requests.
/// Authenticated transport adapter for the active AureaOS Shell.
/// Implementations MUST derive identity from trusted transport credentials,
/// never caller-supplied metadata. No permissive implementation is provided.
pub trait ConfirmationAuthority: Send + Sync {
    fn is_authorized_shell(&self, confirmer: &str) -> bool;
}
