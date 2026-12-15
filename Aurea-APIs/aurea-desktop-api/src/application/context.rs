// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session-injected services exposed to every AureaOS application.
//!
//! The application launcher constructs this context from trusted session
//! services. Applications receive capabilities, never service socket paths,
//! process identities or permission-broker internals.

use std::sync::Arc;

use crate::clipboard::ApplicationClipboard;

/// Services made available to one running application instance.
#[derive(Clone, Default)]
pub struct ApplicationServices {
    clipboard: Option<Arc<dyn ApplicationClipboard>>,
}

impl ApplicationServices {
    /// Creates the service set for an application.
    ///
    /// The launcher supplies only capabilities permitted by the installed
    /// application manifest and current session policy.
    pub fn new(clipboard: Option<Arc<dyn ApplicationClipboard>>) -> Self {
        Self { clipboard }
    }

    /// Returns the shared system Clipboard capability when it was supplied
    /// to this application by the trusted launcher.
    pub fn clipboard(&self) -> Option<Arc<dyn ApplicationClipboard>> {
        self.clipboard.as_ref().map(Arc::clone)
    }
}

/// Stable per-instance application context.
///
/// New platform services belong here rather than in application-specific
/// launch arguments or duplicated client implementations.
#[derive(Clone, Default)]
pub struct ApplicationContext {
    services: ApplicationServices,
}

impl ApplicationContext {
    pub fn new(services: ApplicationServices) -> Self {
        Self { services }
    }

    pub fn services(&self) -> &ApplicationServices {
        &self.services
    }

    pub fn clipboard(&self) -> Option<Arc<dyn ApplicationClipboard>> {
        self.services.clipboard()
    }
}
