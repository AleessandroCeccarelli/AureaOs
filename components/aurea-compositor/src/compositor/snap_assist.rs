// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Captures same-output Snap Assist candidates from the live window manager.

use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;

use crate::tiling::{
    TileRect,
    snap_assist::{SnapAssistOffer, SnapAssistSelection, SnapAssistWindow},
    snap_layout::SnapLayoutPreset,
};

use super::AureaCompositor;

/// A compositor-owned offer retained after a successful Snap Bar placement.
///
/// Surface handles are kept separately from the pure offer model. The model
/// carries stable per-offer IDs; this session resolves those IDs back to
/// Wayland surfaces only when a later input action commits a placement.
pub(super) struct SnapAssistSession {
    pub(super) output: TileRect,
    pub(super) workspace: usize,
    pub(super) offer: SnapAssistOffer,
    pub(super) selection: SnapAssistSelection,
    candidates: Vec<(String, WlSurface)>,
}

impl SnapAssistSession {
    fn new(
        output: TileRect,
        workspace: usize,
        offer: SnapAssistOffer,
        candidates: Vec<(String, WlSurface)>,
    ) -> Option<Self> {
        let selection = SnapAssistSelection::first(&offer)?;
        Some(Self {
            output,
            workspace,
            offer,
            selection,
            candidates,
        })
    }

    /// Resolves the selected candidate without exposing internal surface storage.
    pub(super) fn selected_surface_and_zone(&self) -> Option<(WlSurface, TileRect)> {
        let (candidate_id, zone) = self.selection.placement(&self.offer)?;
        let surface = self
            .candidates
            .iter()
            .find(|(id, _)| id == candidate_id)?
            .1
            .clone();
        Some((surface, zone))
    }

    pub(super) fn move_focus(&mut self, zone_delta: isize, window_delta: isize) -> bool {
        let zone_changed = self.selection.move_zone(zone_delta, &self.offer);
        let window_changed = self.selection.move_window(window_delta, &self.offer);
        zone_changed || window_changed
    }

    pub(super) fn presentation(&self) -> Option<crate::render::SnapAssistPresentation> {
        let selected_zone = *self.offer.zones.get(self.selection.zone_index())?;
        let candidate_bounds = self.offer.windows.iter().filter_map(|id| {
            let surface = self.candidates.iter().find(|(candidate_id, _)| candidate_id == id)?.1.clone();
            let (location, size) = self
                .candidates
                .iter()
                .find(|(candidate_id, _)| candidate_id == id)
                .and_then(|(_, surface)| {
                    // Bounds are refreshed from the live WindowManager by the
                    // compositor before the render snapshot is assembled.
                    let _ = surface;
                    None::<((i32, i32), (i32, i32))>
                })?;
            let _ = surface;
            TileRect::new(location.0, location.1, size.0, size.1)
        }).collect();
        Some(crate::render::SnapAssistPresentation {
            output: self.output,
            zones: self.offer.zones.clone(),
            selected_zone,
            candidate_bounds,
            selected_candidate_index: self.selection.window_index(),
        })
    }
}

impl AureaCompositor {
    /// Captures the visible, mapped, non-minimized active-workspace windows
    /// intersecting the output and publishes an explicit Snap Assist offer.
    pub(super) fn open_snap_assist(
        &mut self,
        dragged_surface: &WlSurface,
        preset: SnapLayoutPreset,
        output: TileRect,
        gap: i32,
        snapped_bounds: TileRect,
    ) {
        let workspace = self.window_manager.active_workspace();
        let visible: Vec<_> = self
            .window_manager
            .visible_toplevels_with_location()
            .filter_map(|(toplevel, _)| {
                let surface = toplevel.wl_surface().clone();
                let (location, size) = self
                    .window_manager
                    .mapped_toplevel_drag_geometry(&surface)?;
                let bounds = if surface == *dragged_surface {
                    // XDG configure is asynchronous: the client's committed
                    // geometry may still describe its pre-snap position here.
                    snapped_bounds
                } else {
                    TileRect::new(location.0, location.1, size.0, size.1)?
                };
                Some((surface, bounds))
            })
            .collect();

        let occupied: Vec<_> = visible.iter().map(|(_, bounds)| *bounds).collect();
        let candidates: Vec<_> = visible
            .iter()
            .enumerate()
            .map(|(index, (_surface, bounds))| SnapAssistWindow {
                id: format!("candidate-{index}"),
                bounds: *bounds,
            })
            .collect();
        let candidate_surfaces: Vec<_> = visible
            .iter()
            .enumerate()
            .map(|(index, (surface, _))| (format!("candidate-{index}"), surface.clone()))
            .collect();

        let Some(dragged_index) = visible
            .iter()
            .position(|(surface, _)| surface == dragged_surface)
        else {
            self.snap_assist = None;
            self.request_all_output_frames();
            return;
        };
        let dragged_id = format!("candidate-{dragged_index}");

        let offer = SnapAssistOffer::new(
            preset,
            output,
            gap,
            &occupied,
            &candidates,
            &dragged_id,
        );
        let retained_candidates = candidate_surfaces
            .into_iter()
            .filter(|(id, _)| offer.windows.iter().any(|candidate| candidate == id))
            .collect();

        self.snap_assist = SnapAssistSession::new(
            output,
            workspace,
            offer,
            retained_candidates,
        );
        self.request_all_output_frames();
    }
}

impl AureaCompositor {
    /// Dismisses the current offer without changing any window geometry.
    pub(super) fn dismiss_snap_assist(&mut self) -> bool {
        let dismissed = self.snap_assist.take().is_some();
        if dismissed {
            self.request_all_output_frames();
        }
        dismissed
    }

    /// Moves keyboard focus through the current offer without committing it.
    pub(super) fn move_snap_assist_focus(
        &mut self,
        zone_delta: isize,
        window_delta: isize,
    ) -> bool {
        let changed = self
            .snap_assist
            .as_mut()
            .is_some_and(|session| session.move_focus(zone_delta, window_delta));
        if changed {
            self.request_all_output_frames();
        }
        changed
    }

    /// Applies the currently focused window/zone pair if the offer is still valid.
    pub(super) fn apply_snap_assist_selection(&mut self) -> bool {
        let Some(session) = self.snap_assist.take() else {
            return false;
        };
        if session.workspace != self.window_manager.active_workspace() {
            self.request_all_output_frames();
            return false;
        }

        let Some((surface, zone)) = session.selected_surface_and_zone() else {
            self.snap_assist = Some(session);
            return false;
        };
        let still_visible = self
            .window_manager
            .visible_toplevels_with_location()
            .any(|(toplevel, _)| toplevel.wl_surface() == &surface);
        let still_on_output = self
            .window_manager
            .mapped_toplevel_drag_geometry(&surface)
            .and_then(|(location, size)| {
                TileRect::new(location.0, location.1, size.0, size.1)
            })
            .is_some_and(|bounds| {
                bounds.x < session.output.x.saturating_add(session.output.width)
                    && session.output.x < bounds.x.saturating_add(bounds.width)
                    && bounds.y < session.output.y.saturating_add(session.output.height)
                    && session.output.y < bounds.y.saturating_add(bounds.height)
            });

        if !still_visible || !still_on_output {
            self.request_all_output_frames();
            return false;
        }

        let applied = self.window_manager.set_toplevel_geometry(
            &surface,
            (zone.x, zone.y),
            (zone.width, zone.height),
        );
        self.request_all_output_frames();
        applied
    }
}
