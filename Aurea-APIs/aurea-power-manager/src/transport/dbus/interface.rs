// SPDX-License-Identifier: GPL-3.0-or-later
//! D-Bus method adapter. It derives caller identity from the message header;
//! caller identity is never accepted as a method argument.

use std::sync::{Arc, Mutex, mpsc::Sender};

use crate::{
    ConfirmationAuthority, PowerAction, PowerBackend, PowerManager, PowerManagerConfig,
    PowerManagerError, PowerRequestSnapshot,
};
use zbus::{fdo, interface, message::Header};

/// D-Bus interface for a single Power Manager instance.
pub struct PowerDbusInterface<B> {
    manager: Arc<Mutex<PowerManager<B>>>,
    notifications: Option<Sender<PowerRequestSnapshot>>,
}

impl<B: PowerBackend> PowerDbusInterface<B> {
    pub fn new(backend: B, config: PowerManagerConfig) -> Self {
        Self::with_shell_handle(backend, config).0
    }

    /// Creates the public D-Bus adapter and a private in-process Shell capability.
    ///
    /// The returned handle is intended to be retained only by the active Shell
    /// runtime. It is not serializable and is never exposed over D-Bus.
    pub fn with_shell_handle(
        backend: B,
        config: PowerManagerConfig,
    ) -> (Self, super::ShellConfirmationHandle<B>) {
        let manager = Arc::new(Mutex::new(PowerManager::new(backend, config)));
        let shell_handle = super::ShellConfirmationHandle::new(manager.clone());
        (
            Self {
                manager,
                notifications: None,
            },
            shell_handle,
        )
    }

    /// Creates a public adapter that forwards newly-created requests to the Shell inbox.
    pub fn with_shell_inbox(
        backend: B,
        config: PowerManagerConfig,
        notifications: Sender<PowerRequestSnapshot>,
    ) -> (Self, super::ShellConfirmationHandle<B>) {
        let manager = Arc::new(Mutex::new(PowerManager::new(backend, config)));
        let shell_handle = super::ShellConfirmationHandle::new(manager.clone());
        (
            Self {
                manager,
                notifications: Some(notifications),
            },
            shell_handle,
        )
    }

    fn caller(header: &Header<'_>) -> fdo::Result<String> {
        header
            .sender()
            .map(|sender| sender.to_string())
            .ok_or_else(|| fdo::Error::AccessDenied("D-Bus sender identity is missing".into()))
    }

    fn lock_manager(&self) -> fdo::Result<std::sync::MutexGuard<'_, PowerManager<B>>> {
        self.manager
            .lock()
            .map_err(|_| fdo::Error::Failed("Power Manager state is unavailable".into()))
    }

    fn map_error(error: PowerManagerError) -> fdo::Error {
        match error {
            PowerManagerError::InvalidCaller | PowerManagerError::ConfirmationDenied => {
                fdo::Error::AccessDenied(error.to_string())
            }
            PowerManagerError::UnknownRequest => fdo::Error::UnknownObject(error.to_string()),
            _ => fdo::Error::Failed(error.to_string()),
        }
    }
}

/// No transport identity is authorized to impersonate the trusted Shell.
/// A dedicated authenticated Shell channel will replace this deny-all policy.
struct DenyShellAuthority;

impl ConfirmationAuthority for DenyShellAuthority {
    fn is_authorized_shell(&self, _confirmer: &str) -> bool {
        false
    }
}

#[interface(name = "org.aureaos.Power1")]
impl<B: PowerBackend + 'static> PowerDbusInterface<B> {
    /// Create a request from the authenticated unique D-Bus sender.
    async fn request_action(
        &self,
        action: &str,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<String> {
        let caller = Self::caller(&header)?;
        let action = PowerAction::from_identifier(action)
            .ok_or_else(|| fdo::Error::InvalidArgs("Unsupported power action".into()))?;
        let snapshot = self
            .lock_manager()?
            .request_action(&caller, action)
            .map_err(Self::map_error)?;
        if let Some(notifications) = &self.notifications {
            notifications
                .send(snapshot.clone())
                .map_err(|_| fdo::Error::Failed("Trusted Shell inbox is unavailable".into()))?;
        }
        Ok(snapshot.id)
    }

    /// Return state only to the request owner; Shell access remains disabled.
    async fn get_request(
        &self,
        request_id: &str,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<(String, String)> {
        let caller = Self::caller(&header)?;
        let snapshot = self
            .lock_manager()?
            .get_request(&caller, request_id, &DenyShellAuthority)
            .map_err(Self::map_error)?;
        Ok((snapshot.state.identifier().into(), snapshot.detail))
    }

    /// Confirmation is deliberately denied until a trusted Shell channel exists.
    async fn confirm_request(
        &self,
        _request_id: &str,
        #[zbus(header)] _header: Header<'_>,
    ) -> fdo::Result<bool> {
        Ok(false)
    }

    /// Cancel a pending request only from the unique D-Bus sender that created it.
    async fn cancel_request(
        &self,
        request_id: &str,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<bool> {
        let caller = Self::caller(&header)?;
        self.lock_manager()?
            .cancel_request(&caller, request_id, &DenyShellAuthority)
            .map(|_| true)
            .map_err(Self::map_error)
    }
}
