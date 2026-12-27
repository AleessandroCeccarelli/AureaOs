// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Desktop
// Copyright (C) 2026 Alessandro Ceccarelli

//! Composition root for the native AureaOS desktop compositor.

use std::{cell::RefCell, io, rc::Rc, sync::Arc};

use aurea_session::{AureaSession, SessionEvent};
use calloop::PostAction;

use aurea_compositor::service::{WaylandCompositorFactory, WaylandCompositorService};
use aurea_desktop_api::{
    CompositorCreateInfo, CompositorFactory, CompositorService, ShutdownSignal,
    input::keyboard::KeyboardLayoutManager, keyboard::KeyboardLayoutId,
};

use crate::composition::session::DesktopSessionOwner;

/// Creates the native compositor service for the AureaOS desktop session.
pub struct DesktopCompositorFactory {
    compositor: WaylandCompositorFactory,
}

impl Default for DesktopCompositorFactory {
    fn default() -> Self {
        Self::with_keyboard_layout(None)
    }
}
impl DesktopCompositorFactory {
    /// Creates the desktop compositor with an optional persisted keyboard layout.
    pub fn with_keyboard_layout(layout: Option<KeyboardLayoutId>) -> Self {
        let mut compositor = WaylandCompositorFactory::default();
        if let Some(layout) = layout {
            compositor = compositor.with_keyboard_layout(layout);
        }
        Self { compositor }
    }

    /// Attaches the validated AureaOS-owned keyboard layout service when available.
    pub fn with_keyboard_layout_manager(
        mut self,
        manager: Option<Arc<dyn KeyboardLayoutManager>>,
    ) -> Self {
        if let Some(manager) = manager {
            self.compositor = self.compositor.with_keyboard_layout_manager(manager);
        }
        self
    }

    /// Restores the stable workspace ordering selected by the user.
    pub fn with_workspace_registry(
        mut self,
        ordered_ids: Vec<u64>,
        active_id: u64,
        next_id: u64,
    ) -> Self {
        self.compositor = self
            .compositor
            .with_workspace_registry(ordered_ids, active_id, next_id);
        self
    }

    /// Connects the desktop-owned durable wallpaper preferences store.
    pub fn with_wallpaper_preferences_sink(
        mut self,
        sink: Arc<dyn aurea_desktop_api::desktop::WallpaperPreferencesSink>,
    ) -> Self {
        self.compositor = self.compositor.with_wallpaper_preferences_sink(sink);
        self
    }

    /// Starts each virtual workspace with its own persisted wallpaper.
    pub fn with_workspace_wallpapers(
        mut self,
        wallpapers: Vec<(
            aurea_compositor::desktop::WallpaperAsset,
            aurea_compositor::desktop::WallpaperFitMode,
        )>,
    ) -> Self {
        self.compositor = self.compositor.with_workspace_wallpapers(wallpapers);
        self
    }
}

impl CompositorFactory for DesktopCompositorFactory {
    fn create(&self, info: CompositorCreateInfo) -> io::Result<Box<dyn CompositorService>> {
        // Read the initial Trash state in the desktop composition root.
        // The compositor receives only the semantic value, never filesystem access.
        let compositor_factory = match aurea_desktop::trash::initial_visual_state() {
            Ok(state) => self.compositor.clone().with_trash_state(state),
            Err(error) => {
                eprintln!("Aurea Desktop: initial Trash state unavailable: {error}");
                self.compositor.clone()
            }
        };

        // Construct the transport and platform session on the existing
        // compositor worker. Neither owner-thread object crosses threads.
        let mut runtime = compositor_factory.bind_runtime()?;
        let display_name = runtime
            .socket_name()
            .filter(|name| !name.is_empty())
            .ok_or_else(|| io::Error::other("Wayland runtime did not publish its socket name"))?;
        let session = DesktopSessionOwner::register(&mut runtime)?;

        Ok(Box::new(DesktopCompositorService {
            runtime,
            display_name,
            _session: session,
            _dependencies: info,
        }))
    }
}

/// Desktop-owned composition of the Wayland transport and the single libseat
/// session. Both values are created, used and dropped on the compositor worker.
struct DesktopCompositorService {
    runtime: WaylandCompositorService,
    display_name: String,
    _session: DesktopSessionOwner,
    _dependencies: CompositorCreateInfo,
}

impl CompositorService for DesktopCompositorService {
    fn display_name(&self) -> Option<String> {
        Some(self.display_name.clone())
    }

    fn run(&mut self, shutdown: &ShutdownSignal) -> io::Result<()> {
        self.runtime.run_until(|| shutdown.is_shutdown_requested())
    }
}
