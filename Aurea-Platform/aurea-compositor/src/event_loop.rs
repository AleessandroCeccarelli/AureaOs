// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owner-thread event loop for the native AureaOS compositor.
//!
//! The loop is created, populated and dispatched by the compositor owner
//! thread. Platform domains register their own Calloop sources through the
//! handle; this module does not take ownership of their policies or resources.

use std::time::Duration;

use calloop::{EventLoop, LoopHandle};

/// Owns the compositor's single native event loop.
///
/// T is compositor-owned dispatch state. The event loop is deliberately
/// constructed on the thread that will dispatch it; its handle is only
/// intended for source registration on that same owner thread.
pub struct CompositorEventLoop<T: 'static> {
    event_loop: EventLoop<'static, T>,
}

impl<T: 'static> CompositorEventLoop<T> {
    /// Creates the compositor event loop on the calling thread.
    pub fn new() -> calloop::Result<Self> {
        Ok(Self {
            event_loop: EventLoop::try_new()?,
        })
    }

    /// Returns the owner-thread handle used by domain adapters to register
    /// and remove their own readiness sources.
    pub fn handle(&self) -> LoopHandle<'static, T> {
        self.event_loop.handle()
    }

    /// Dispatches ready sources once, waiting no longer than timeout.
    ///
    /// The caller retains control of the compositor lifecycle and decides
    /// when to stop dispatching. No polling thread or secondary loop is made.
    pub fn dispatch(&mut self, timeout: Duration, state: &mut T) -> calloop::Result<()> {
        self.event_loop.dispatch(timeout, state)
    }
}
