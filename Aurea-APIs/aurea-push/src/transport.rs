// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Push
// Copyright (C) 2026 Alessandro Ceccarelli

//! How messages reach the manager. Real servers and tests both plug in here.

use std::sync::Arc;

/// Something a transport reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportEvent {
    Message { id: String, payload: Vec<u8> },
}

/// Handle to one live subscription; dropping or stopping it ends listening.
pub trait Subscription: Send {
    fn stop(&mut self);
}

pub trait PushTransport: Send + Sync {
    /// Starts listening to `stream_url`. Events arrive on `on_event` from any
    /// thread. Reconnection is the transport's job.
    fn subscribe(
        &self,
        stream_url: String,
        on_event: Arc<dyn Fn(TransportEvent) + Send + Sync>,
    ) -> Box<dyn Subscription>;
}
