// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Push
// Copyright (C) 2026 Alessandro Ceccarelli

//! Where messages go once they arrive.

use crate::model::{AppId, PushMessage};

/// Implemented by the Shell: hand `message` to application `app` (over the
/// UnifiedPush connector interface). Must not block for long.
pub trait DeliverySink: Send + Sync {
    fn deliver(&self, app: &AppId, message: PushMessage);
    /// The endpoint of a registration is now `endpoint`.
    fn endpoint_ready(
        &self,
        app: &AppId,
        token: &crate::ConnectorToken,
        endpoint: &crate::Endpoint,
    );
}
