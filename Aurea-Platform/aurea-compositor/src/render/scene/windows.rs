// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Window and mapped-toplevel presentation state.

use super::*;

impl<'a> RenderScene<'a> {
    /// Temporarily isolates one Dock preview in the render snapshot.
    ///
    /// This is deliberately presentation-only: it does not raise, activate,
    /// minimize, or otherwise mutate the corresponding managed window.
    pub fn with_dock_peek(mut self, window_id: Option<u64>) -> Self {
        let Some(window_id) = window_id else {
            return self;
        };
        if !self
            .toplevels
            .iter()
            .any(|window| window.dock_window_id == window_id)
        {
            return self;
        }
        self.toplevels
            .retain(|window| window.dock_window_id == window_id);
        // Peek is a stable visual inspection, not a continuation of an
        // in-flight workspace or window animation. Keep the selected surface
        // at its settled geometry and suppress the old focus decoration.
        if let Some(window) = self.toplevels.first_mut() {
            window.transition = None;
        }
        self.keyboard_focus = None;
        self.windowing.workspace_transition = None;
        self.workspace_osd = None;
        self.drag_preview = None;
        let surface_id = stable_surface_id(self.toplevels[0].surface.wl_surface());
        self.window_chrome
            .retain(|chrome| chrome.surface_id == surface_id);
        // Peek presents one window as a temporary visual focus. Decorations
        // belonging to the normal multi-window layout must not leak through.
        self.tab_groups.clear();
        self.snap_group_members.clear();
        self.snap_assist = None;
        self.dock_peek_window_id = Some(window_id);
        self
    }

    /// Returns visible Dock window identities in the exact order used by preview rendering.
    ///
    /// This performs geometry/identity filtering only; pointer hit-testing must
    /// never copy client buffers or build thumbnails.
    pub fn dock_preview_window_ids(&self, requested: &[u64]) -> Vec<u64> {
        self.toplevels
            .iter()
            .filter(|toplevel| requested.contains(&toplevel.dock_window_id))
            .map(|toplevel| toplevel.dock_window_id)
            .collect()
    }

    /// Returns the window isolated by the current render-only Dock Peek.
    pub fn dock_peek_window_id(&self) -> Option<u64> {
        self.dock_peek_window_id
    }

    /// Captures the compositor-owned Dock window snapshot for this frame.
    pub fn with_dock_windows(
        mut self,
        windows: Vec<aurea_desktop_api::desktop::DockWindowSnapshot>,
    ) -> Self {
        self.dock_windows = windows;
        self
    }

    /// Returns the authoritative running-window snapshot captured for this frame.
    pub fn dock_windows(&self) -> &[aurea_desktop_api::desktop::DockWindowSnapshot] {
        &self.dock_windows
    }

    /// Captures the keyboard focus independently from pointer hover and Dock peek state.
    pub fn with_keyboard_focus(mut self, focused_surface: Option<&WlSurface>) -> Self {
        self.keyboard_focus = focused_surface.and_then(|focused| {
            self.toplevels.iter().find_map(|toplevel| {
                if toplevel.surface.wl_surface() != focused {
                    return None;
                }
                let size = Window::new_wayland_window(toplevel.surface.clone())
                    .geometry()
                    .size;
                (size.w > 0 && size.h > 0).then_some(WindowFocusPresentation {
                    location: toplevel.location,
                    size,
                })
            })
        });
        self
    }

    /// Captures the canonical shared window style for this render frame.
    pub fn with_window_style(
        mut self,
        style: aurea_desktop_api::window_style::WindowStyleSnapshot,
    ) -> Self {
        self.window_style = style;
        self
    }

    /// Returns the canonical window behavior and appearance contract.
    pub fn window_style(&self) -> aurea_desktop_api::window_style::WindowStyleSnapshot {
        self.window_style
    }

    /// Returns bounds for the sole keyboard-focused toplevel, if it is on this workspace.
    pub fn keyboard_focus(&self) -> Option<WindowFocusPresentation> {
        self.keyboard_focus
    }

    /// Returns the toplevel surfaces in this scene.
    pub fn toplevels(&self) -> impl Iterator<Item = &'a ToplevelSurface> + '_ {
        self.toplevels.iter().map(|toplevel| toplevel.surface)
    }

    /// Returns caption geometry captured for this render frame.
    pub fn window_chrome(&self) -> &[WindowChromePresentation] {
        &self.window_chrome
    }

    /// Returns tab-strip geometry captured for this render frame.
    pub fn tab_groups(&self) -> &[TabGroupPresentation] {
        &self.tab_groups
    }

    /// Returns the number of mapped toplevels in this scene.
    pub fn len(&self) -> usize {
        self.toplevels.len()
    }

    /// Returns whether this scene contains no mapped toplevels.
    pub fn is_empty(&self) -> bool {
        self.toplevels.is_empty()
    }
}
