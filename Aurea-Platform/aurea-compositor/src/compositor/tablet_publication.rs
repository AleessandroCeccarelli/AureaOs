// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Tablet publication lifecycle coordination at the compositor boundary.

use smithay::reexports::wayland_server::backend::ClientId;

use crate::server::{
    NativeTabletEvent, NativeTabletPadLifecycleEvent, TabletPadPublication,
    TabletToolPublication,
};

use super::AureaCompositor;

impl AureaCompositor {
    /// Applies native tablet-pad lifecycle changes to the compositor-owned
    /// tablet-v2 publication registry.
    #[cfg(feature = "drm")]
    pub(crate) fn synchronize_tablet_pad_lifecycle(
        &mut self,
        events: impl IntoIterator<Item = NativeTabletPadLifecycleEvent>,
    ) -> Vec<TabletPadPublication<ClientId>> {
        let mut publications = Vec::new();
        for event in events {
            let next = match event {
                NativeTabletPadLifecycleEvent::Added { device, topology } => self
                    .tablet_wayland_manager
                    .register_pad_for_existing_clients(device, topology),
                NativeTabletPadLifecycleEvent::Removed(device) => self
                    .tablet_wayland_manager
                    .remove_pad_for_existing_clients(device),
            };
            publications.extend(next);
        }
        publications
    }

    /// Applies native pen lifecycle changes to the compositor-owned
    /// tablet-v2 publication registry.
    #[cfg(feature = "drm")]
    pub(crate) fn synchronize_tablet_tool_lifecycle(
        &mut self,
        events: impl IntoIterator<Item = NativeTabletEvent>,
    ) -> Vec<TabletToolPublication<ClientId>> {
        let mut publications = Vec::new();
        for event in events {
            let next = match event {
                NativeTabletEvent::ToolRegistered { id, metadata } => self
                    .tablet_wayland_manager
                    .register_tool_for_existing_clients(id, metadata),
                NativeTabletEvent::ToolRemoved { id } => self
                    .tablet_wayland_manager
                    .remove_tool_for_existing_clients(id),
                _ => continue,
            };
            publications.extend(next);
        }
        publications
    }

    /// Retires every tablet-v2 publication record belonging to a disconnected client.
    #[cfg(feature = "drm")]
    pub(crate) fn remove_tablet_client(&mut self, client: &ClientId) -> usize {
        self.tablet_wayland_manager.remove_client(client)
    }


}
