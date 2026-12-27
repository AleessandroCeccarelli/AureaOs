// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Factory manager for constructing the owner-thread Wayland service.

use std::io;

use aurea_desktop_api::{CompositorCreateInfo, CompositorFactory, CompositorService};

use super::SocketBindingPolicy;
use crate::service::WaylandCompositorService;

/// Builds the native compositor runtime using an explicit socket policy.
///
/// This factory does not move protocol, input, display or desktop policy into
/// the transport layer. Until those domains have native consumers, incoming
/// legacy dependencies remain owned by the service adapter so their channels
/// and providers are not silently dropped.
#[derive(Clone, Debug, Default)]
pub struct WaylandCompositorFactory {
    socket_binding: SocketBindingPolicy,
}

impl WaylandCompositorFactory {
    /// Replaces the default socket allocation policy.
    pub fn with_socket_binding_policy(mut self, policy: SocketBindingPolicy) -> Self {
        self.socket_binding = policy;
        self
    }

    /// Returns the immutable socket allocation policy.
    pub fn socket_binding_policy(&self) -> &SocketBindingPolicy {
        &self.socket_binding
    }

    /// Constructs the concrete Wayland runtime on the calling owner thread.
    ///
    /// Desktop composition may use this narrow entry point to attach
    /// owner-thread platform sources without making the compositor depend on
    /// Session, Display or Input.
    pub fn bind_runtime(&self) -> io::Result<WaylandCompositorService> {
        WaylandCompositorService::bind_auto(
            self.socket_binding.basename(),
            self.socket_binding.suffixes(),
        )
    }
}

impl CompositorFactory for WaylandCompositorFactory {
    fn create(&self, dependencies: CompositorCreateInfo) -> io::Result<Box<dyn CompositorService>> {
        let runtime = self.bind_runtime()?;
        let display_name = runtime
            .socket_name()
            .filter(|name| !name.is_empty())
            .ok_or_else(|| {
                io::Error::other("Wayland runtime did not publish its bound socket name")
            })?;

        Ok(Box::new(NativeCompositorService {
            runtime,
            display_name,
            _dependencies: dependencies,
        }))
    }
}

/// Transitional owner-thread adapter retaining legacy domain dependencies.
///
/// The current compositor runtime is transport-only. Keeping these values
/// alive prevents premature receiver disconnection while each domain is
/// migrated to its actual owner. This adapter does not claim to implement
/// those domain features.
struct NativeCompositorService {
    runtime: WaylandCompositorService,
    display_name: String,
    _dependencies: CompositorCreateInfo,
}

impl CompositorService for NativeCompositorService {
    fn display_name(&self) -> Option<String> {
        Some(self.display_name.clone())
    }

    fn run(&mut self, shutdown: &aurea_desktop_api::ShutdownSignal) -> io::Result<()> {
        self.runtime.run_until(|| shutdown.is_shutdown_requested())
    }
}
