// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! The policy calls for each toplevel event and activation request.

use std::hash::Hash;

use aurea_windowing::{WindowActivationOutcome, WindowId, WindowingService, WindowingServiceError};

use super::{initial_geometry::initial_geometry, surface_map::SurfaceWindowMap};

/// Most toplevels bridged at once. A client that opens more is refused its
/// window record; its surface keeps working but is never a managed window.
pub const MAX_BRIDGED_WINDOWS: usize = 4096;

/// Why a toplevel did not become a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowBridgeError {
    TooManyWindows,
    Windowing(WindowingServiceError),
}

/// Owns the window policy and the surface to window mapping. Generic over the
/// surface key so the logic does not depend on a live Wayland connection.
#[derive(Debug)]
pub struct WindowBridge<S> {
    windowing: WindowingService,
    map: SurfaceWindowMap<S>,
    /// Windows that already had their first placement.
    pub(super) placed: std::collections::HashSet<WindowId>,
    /// Windows in their application's cascade, with that application.
    pub(super) cascaded: std::collections::HashMap<WindowId, Option<String>>,
    pub(super) cascade: super::placement::Cascade,
}

impl<S> Default for WindowBridge<S> {
    fn default() -> Self {
        Self {
            windowing: WindowingService::new(),
            map: SurfaceWindowMap::default(),
            placed: std::collections::HashSet::new(),
            cascaded: std::collections::HashMap::new(),
            cascade: super::placement::Cascade::default(),
        }
    }
}

impl<S: Clone + Eq + Hash> WindowBridge<S> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn windowing(&self) -> &WindowingService {
        &self.windowing
    }

    pub fn windowing_mut(&mut self) -> &mut WindowingService {
        &mut self.windowing
    }

    pub fn window_of(&self, surface: &S) -> Option<WindowId> {
        self.map.window(surface)
    }

    pub fn surface_of(&self, window: WindowId) -> Option<&S> {
        self.map.surface(window)
    }

    /// A surface got the toplevel role. Creating the same surface again
    /// returns its existing window.
    pub fn surface_created(&mut self, surface: S) -> Result<WindowId, WindowBridgeError> {
        if let Some(window) = self.map.window(&surface) {
            return Ok(window);
        }
        if self.map.len() >= MAX_BRIDGED_WINDOWS {
            return Err(WindowBridgeError::TooManyWindows);
        }
        let window = self
            .windowing
            .register_window(initial_geometry())
            .map_err(WindowBridgeError::Windowing)?;
        self.map.insert(surface, window);
        Ok(window)
    }

    /// The window has content. Unknown surfaces are ignored.
    pub fn surface_mapped(&mut self, surface: &S) -> bool {
        self.map
            .window(surface)
            .is_some_and(|window| self.windowing.map_window(window).is_ok())
    }

    /// The window was hidden by its client. Unknown surfaces are ignored.
    pub fn surface_unmapped(&mut self, surface: &S) -> bool {
        self.map
            .window(surface)
            .is_some_and(|window| self.windowing.unmap_window(window).is_ok())
    }

    /// The toplevel is gone. Unknown surfaces are ignored (a toplevel can be
    /// destroyed after a refused creation).
    pub fn surface_destroyed(&mut self, surface: &S) -> bool {
        match self.map.remove(surface) {
            Some(window) => {
                self.placed.remove(&window);
                if let Some(app) = self.cascaded.remove(&window) {
                    self.cascade.closed(&app);
                }
                self.windowing.remove_window(window).is_ok()
            }
            None => false,
        }
    }

    /// An activation request for `surface`. `None` when the surface is not a
    /// managed window; otherwise what the policy did.
    pub fn activate(
        &mut self,
        surface: &S,
        trusted: bool,
    ) -> Option<Result<WindowActivationOutcome, WindowingServiceError>> {
        let window = self.map.window(surface)?;
        Some(self.windowing.request_activation(window, trusted))
    }
}
