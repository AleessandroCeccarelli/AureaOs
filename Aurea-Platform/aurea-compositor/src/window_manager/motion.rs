// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-toplevel lifecycle animation ownership.

use super::WindowManager;
use aurea_desktop_api::{
    appearance::MotionRole,
    window_style::{
        WindowMotionPolicy, WindowMotionRect, WindowTransition, WindowTransitionFrame,
        WindowTransitionKind,
    },
};
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use std::time::Instant;

impl WindowManager {
    /// Starts or redirects a visual lifecycle transition for a managed surface.
    ///
    /// Repeated requests retarget from the currently sampled frame rather than
    /// restarting at the original geometry. A zero-duration accessibility
    /// policy resolves directly to the destination state.
    pub fn begin_window_transition(
        &mut self,
        surface: &WlSurface,
        kind: WindowTransitionKind,
        destination: WindowMotionRect,
        destination_opacity: f32,
        now: Instant,
        policy: WindowMotionPolicy,
    ) -> bool {
        if !self.toplevels.iter().any(|window| {
            window.surface.alive() && window.surface.wl_surface() == surface
        }) {
            return false;
        }

        let style = policy.style(match kind {
            WindowTransitionKind::Open | WindowTransitionKind::Restore => MotionRole::Entrance,
            WindowTransitionKind::Close | WindowTransitionKind::Minimize => MotionRole::Exit,
            WindowTransitionKind::Maximize
            | WindowTransitionKind::Unmaximize
            | WindowTransitionKind::FullscreenEnter
            | WindowTransitionKind::FullscreenExit => MotionRole::Standard,
        });

        if let Some((_, transition)) = self
            .transitions
            .iter_mut()
            .find(|(candidate, _)| candidate == surface)
        {
            let Some(next) = transition.retarget(
                kind,
                destination,
                destination_opacity,
                now,
                style,
            ) else {
                return false;
            };
            *transition = next;
            return true;
        }

        // New transitions start from the surface's current compositor geometry.
        let Some(window) = self.toplevels.iter().find(|window| {
            window.surface.alive() && window.surface.wl_surface() == surface
        }) else {
            return false;
        };
        let geometry = smithay::desktop::Window::new_wayland_window(window.surface.clone())
            .geometry();
        let origin = WindowMotionRect {
            x: window.location.x as f32,
            y: window.location.y as f32,
            width: geometry.size.w.max(1) as f32,
            height: geometry.size.h.max(1) as f32,
        };
        let (from, from_opacity) = match kind {
            WindowTransitionKind::Open => (destination, 0.0),
            WindowTransitionKind::Close | WindowTransitionKind::Minimize => (origin, 1.0),
            WindowTransitionKind::Restore => (destination, 0.0),
            WindowTransitionKind::Maximize
            | WindowTransitionKind::Unmaximize
            | WindowTransitionKind::FullscreenEnter
            | WindowTransitionKind::FullscreenExit => (origin, 1.0),
        };
        let Some(transition) = WindowTransition::new(
            kind,
            from,
            destination,
            from_opacity,
            destination_opacity,
            now,
            style,
        ) else {
            return false;
        };
        self.transitions.push((surface.clone(), transition));
        true
    }

    /// Returns the current immutable visual frame for one managed surface.
    pub fn window_transition_frame(
        &self,
        surface: &WlSurface,
        now: Instant,
    ) -> Option<WindowTransitionFrame> {
        self.transitions
            .iter()
            .find(|(candidate, _)| candidate == surface)
            .map(|(_, transition)| transition.sample(now))
    }

    /// Removes the transition after its final frame has been composed.
    pub fn finish_window_transition(&mut self, surface: &WlSurface) -> bool {
        let previous = self.transitions.len();
        self.transitions
            .retain(|(candidate, _)| candidate != surface);
        self.transitions.len() != previous
    }

    /// Removes animation state for surfaces that have been destroyed.
    pub fn prune_window_transitions(&mut self) -> bool {
        let previous = self.transitions.len();
        self.transitions.retain(|(surface, _)| {
            self.toplevels.iter().any(|window| {
                window.surface.alive() && window.surface.wl_surface() == surface
            })
        });
        self.transitions.len() != previous
    }

    /// Whether any window lifecycle transition still needs compositor frames.
    pub fn window_transitions_active(&self, now: Instant) -> bool {
        self.transitions
            .iter()
            .any(|(_, transition)| transition.sample(now).active)
    }
}
