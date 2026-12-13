// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Captures same-output Snap Assist candidates from the live window manager.

use smithay::{
    reexports::wayland_server::{Resource, protocol::wl_surface::WlSurface},
    utils::IsAlive,
};

use crate::tiling::{
    TileRect,
    snap_assist::{
        CANDIDATE_THUMBNAIL_MAX_HEIGHT, CANDIDATE_THUMBNAIL_MAX_WIDTH, CANDIDATE_TITLE_HEIGHT,
        CANDIDATE_TITLE_MAX_WIDTH, candidate_card_columns, candidate_card_layout,
    },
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
    pub(super) output_id: crate::output::OutputId,
    pub(super) output: TileRect,
    pub(super) workspace: usize,
    pub(super) offer: SnapAssistOffer,
    pub(super) selection: SnapAssistSelection,
    candidates: Vec<(String, WlSurface, TileRect)>,
    preset: SnapLayoutPreset,
    gap: i32,
    reserved_zones: Vec<TileRect>,
    dragged_id: String,
    members: Vec<(WlSurface, TileRect)>,
    focus_transition: Option<(TileRect, TileRect, std::time::Instant)>,
}

struct SnapAssistSessionInit {
    output_id: crate::output::OutputId,
    output: TileRect,
    workspace: usize,
    offer: SnapAssistOffer,
    candidates: Vec<(String, WlSurface, TileRect)>,
    preset: SnapLayoutPreset,
    gap: i32,
    reserved_zones: Vec<TileRect>,
    dragged_id: String,
    dragged_surface: WlSurface,
}

impl SnapAssistSession {
    fn new(init: SnapAssistSessionInit) -> Option<Self> {
        let SnapAssistSessionInit {
            output_id,
            output,
            workspace,
            offer,
            candidates,
            preset,
            gap,
            reserved_zones,
            dragged_id,
            dragged_surface,
        } = init;
        let selection = SnapAssistSelection::first(&offer)?;
        Some(Self {
            output_id,
            output,
            workspace,
            offer,
            selection,
            candidates,
            preset,
            gap,
            members: vec![(dragged_surface, *reserved_zones.first()?)],
            reserved_zones,
            dragged_id,
            focus_transition: None,
        })
    }

    /// Resolves the selected candidate without exposing internal surface storage.
    pub(super) fn selected_surface_and_zone(&self) -> Option<(WlSurface, TileRect)> {
        let (candidate_id, zone) = self.selection.placement(&self.offer)?;
        let surface = self
            .candidates
            .iter()
            .find(|(id, _, _)| id == candidate_id)?
            .1
            .clone();
        Some((surface, zone))
    }

    fn begin_focus_transition(&mut self, previous_index: usize, reduced_motion: bool) {
        if reduced_motion {
            self.focus_transition = None;
            return;
        }
        let bounds = candidate_card_layout(self.output, self.offer.windows.len());
        let Some(from) = bounds.get(previous_index).copied() else {
            return;
        };
        let Some(to) = bounds.get(self.selection.window_index()).copied() else {
            return;
        };
        self.focus_transition = (from != to).then_some((from, to, std::time::Instant::now()));
    }

    pub(super) fn focus_animation_active(&self) -> bool {
        self.focus_transition.is_some_and(|(_, _, started)| {
            started.elapsed() < std::time::Duration::from_millis(170)
        })
    }

    pub(super) fn poll_focus_animation(&mut self) -> bool {
        if self.focus_transition.is_some_and(|(_, _, started)| {
            started.elapsed() >= std::time::Duration::from_millis(170)
        }) {
            self.focus_transition = None;
            true
        } else {
            false
        }
    }

    pub(super) fn move_focus(
        &mut self,
        zone_delta: isize,
        window_delta: isize,
        reduced_motion: bool,
    ) -> bool {
        let previous_index = self.selection.window_index();
        let zone_changed = self.selection.move_zone(zone_delta, &self.offer);
        let columns = candidate_card_columns(self.output, self.offer.windows.len());
        let window_changed =
            self.selection
                .move_window_vertical(window_delta, columns, &self.offer);
        if window_changed {
            self.begin_focus_transition(previous_index, reduced_motion);
        }
        zone_changed || window_changed
    }

    pub(super) fn select_at(&mut self, x: i32, y: i32, reduced_motion: bool) -> Option<bool> {
        // Only the visible candidate card is a window action target. The
        // full window bounds often overlap the free snap zones; treating the
        // entire surface as a hit target makes those zones impossible to pick.
        // Match the title strip and thumbnail rendered by desktop_overlays.rs.
        let card_bounds = candidate_card_layout(self.output, self.offer.windows.len());
        if let Some((index, _)) = card_bounds
            .iter()
            .enumerate()
            .find(|(_, bounds)| candidate_card_contains(**bounds, x, y))
        {
            let previous_index = self.selection.window_index();
            self.selection.select_window(index, &self.offer);
            self.begin_focus_transition(previous_index, reduced_motion);
            return Some(true);
        }
        if let Some((index, _)) = self
            .offer
            .zones
            .iter()
            .enumerate()
            .find(|(_, zone)| contains(**zone, x, y))
        {
            self.selection.select_zone(index, &self.offer);
            return Some(false);
        }
        None
    }

    /// Updates the focused card or free zone from pointer hover without
    /// committing a placement. Leaving the offered hit regions preserves the
    /// current choice, allowing the pointer to travel between controls.
    fn hover_at(&mut self, x: i32, y: i32, reduced_motion: bool) -> bool {
        let previous = self.selection;
        let _ = self.select_at(x, y, reduced_motion);
        self.selection != previous
    }

    /// Removes candidates that have been unmapped, destroyed, or hidden by a
    /// workspace change. The remaining offer keeps its zones and restarts
    /// selection at the first still-valid candidate.
    fn retain_visible_candidates(&mut self, visible: &[(WlSurface, TileRect)]) -> bool {
        let previous_offer = self.offer.clone();
        let previous_selection = self.selection;
        let previous = std::mem::take(&mut self.candidates);
        let mut refreshed = Vec::with_capacity(previous.len());
        let mut changed = false;

        for (id, surface, old_bounds) in previous {
            if !surface.alive() {
                changed = true;
                continue;
            }
            if let Some((_, bounds)) = visible.iter().find(|(candidate, _)| candidate == &surface) {
                changed |= old_bounds != *bounds;
                refreshed.push((id, surface, *bounds));
            } else {
                changed = true;
            }
        }

        self.candidates = refreshed;
        if !changed {
            return false;
        }

        self.offer.windows.retain(|id| {
            self.candidates
                .iter()
                .any(|(candidate_id, _, _)| candidate_id == id)
        });
        if let Some(selection) =
            SnapAssistSelection::reconcile(previous_selection, &previous_offer, &self.offer)
        {
            self.selection = selection;
        }
        true
    }

    pub(super) fn presentation(&self) -> Option<crate::render::SnapAssistPresentation> {
        let selected_zone = *self.offer.zones.get(self.selection.zone_index())?;
        let candidate_ids = self
            .offer
            .windows
            .iter()
            .filter_map(|id| {
                self.candidates
                    .iter()
                    .find(|(candidate_id, _, _)| candidate_id == id)
                    .map(|(_, surface, _)| snap_assist_candidate_id(surface))
            })
            .collect();
        let candidate_bounds = candidate_card_layout(self.output, self.offer.windows.len());
        let animated_focus_bounds = self.focus_transition.and_then(|(from, to, started)| {
            let linear = (started.elapsed().as_secs_f64() / 0.170).clamp(0.0, 1.0);
            if linear >= 1.0 {
                return None;
            }
            let eased = 1.0 - (1.0 - linear).powi(3);
            Some(interpolate_rect(from, to, eased))
        });
        Some(crate::render::SnapAssistPresentation {
            output: self.output,
            zones: self.offer.zones.clone(),
            selected_zone,
            candidate_bounds,
            candidate_ids,
            candidate_titles: Vec::new(),
            selected_candidate_index: self.selection.window_index(),
            animated_focus_bounds,
        })
    }
}

fn interpolate_rect(from: TileRect, to: TileRect, progress: f64) -> TileRect {
    let lerp =
        |a: i32, b: i32| (f64::from(a) + (f64::from(b) - f64::from(a)) * progress).round() as i32;
    TileRect {
        x: lerp(from.x, to.x),
        y: lerp(from.y, to.y),
        width: lerp(from.width, to.width),
        height: lerp(from.height, to.height),
    }
}

/// Stable identity for a candidate across visibility/order changes.
fn snap_assist_candidate_id(surface: &WlSurface) -> String {
    use std::hash::{Hash, Hasher};
    let mut identity = std::collections::hash_map::DefaultHasher::new();
    surface.id().hash(&mut identity);
    format!("{:016x}", identity.finish())
}

fn contains(rect: TileRect, x: i32, y: i32) -> bool {
    rect.width > 0
        && rect.height > 0
        && x >= rect.x
        && x < rect.x.saturating_add(rect.width)
        && y >= rect.y
        && y < rect.y.saturating_add(rect.height)
}

/// Hit regions for the candidate title and thumbnail, matching the artwork
/// dimensions in desktop_overlays.rs. The rest of the window remains available
/// for selecting an underlying free snap zone.
fn candidate_card_contains(bounds: TileRect, x: i32, y: i32) -> bool {
    if bounds.width <= 0 || bounds.height <= 0 {
        return false;
    }

    let title = TileRect {
        x: bounds.x.saturating_add(8),
        y: bounds.y,
        width: bounds
            .width
            .saturating_sub(16)
            .min(CANDIDATE_TITLE_MAX_WIDTH),
        height: bounds.height.min(CANDIDATE_TITLE_HEIGHT),
    };
    let thumbnail = TileRect {
        x: bounds.x.saturating_add(8),
        y: bounds.y.saturating_add(CANDIDATE_TITLE_HEIGHT),
        width: bounds.width.min(CANDIDATE_THUMBNAIL_MAX_WIDTH),
        height: bounds
            .height
            .saturating_sub(CANDIDATE_TITLE_HEIGHT)
            .min(CANDIDATE_THUMBNAIL_MAX_HEIGHT),
    };

    contains(title, x, y) || contains(thumbnail, x, y)
}

impl AureaCompositor {
    pub(crate) fn snap_assist_focus_animation_active(&self) -> bool {
        !self.dock_presentation.reduced_motion()
            && self
                .snap_assist
                .as_ref()
                .is_some_and(SnapAssistSession::focus_animation_active)
    }

    pub(crate) fn poll_snap_assist_focus_animation(&mut self) -> bool {
        let finished = self
            .snap_assist
            .as_mut()
            .is_some_and(SnapAssistSession::poll_focus_animation);
        if finished {
            self.request_all_output_frames();
        }
        finished
    }

    /// Dismisses an offer when its owning logical output disappears or changes
    /// geometry during a committed output reconciliation.
    pub(super) fn reconcile_snap_assist_output(&mut self) -> bool {
        let Some(session_output) = self.snap_assist.as_ref().map(|session| session.output) else {
            return false;
        };

        let session_output_id = self.snap_assist.as_ref().map(|session| session.output_id);
        let output_still_matches = session_output_id.is_some_and(|output_id| {
            self.output_manager
                .registry()
                .get(output_id)
                .filter(|output| output.is_enabled())
                .and_then(|output| {
                    let bounds = self
                        .output_manager
                        .logical_bounds(output.id())
                        .ok()
                        .flatten()?;
                    let origin = bounds.origin();
                    let size = bounds.size();
                    TileRect::new(
                        i32::try_from(origin.x).ok()?,
                        i32::try_from(origin.y).ok()?,
                        size.width,
                        size.height,
                    )
                })
                == Some(session_output)
        });

        if output_still_matches {
            return false;
        }

        self.snap_assist = None;
        self.request_all_output_frames();
        true
    }

    /// Reconciles an open Snap Assist offer with the current workspace and
    /// live mapped toplevel set. Stale Wayland surface handles never remain
    /// selectable after an unmap, destroy, or workspace transition.
    pub(crate) fn reconcile_snap_assist_candidates(&mut self) -> bool {
        let Some(session) = self.snap_assist.as_ref() else {
            return false;
        };
        if session.workspace != self.window_manager.active_workspace() {
            self.snap_assist = None;
            self.request_all_output_frames();
            return true;
        }

        let visible: Vec<(WlSurface, TileRect)> = self
            .window_manager
            .visible_toplevels_with_location()
            .filter_map(|(toplevel, _)| {
                let surface = toplevel.wl_surface().clone();
                let (location, size) = self
                    .window_manager
                    .mapped_toplevel_drag_geometry(&surface)?;
                let bounds = TileRect::new(location.0, location.1, size.0, size.1)?;
                Some((surface, bounds))
            })
            .collect();
        let changed = self
            .snap_assist
            .as_mut()
            .is_some_and(|session| session.retain_visible_candidates(&visible));
        let no_longer_actionable = self
            .snap_assist
            .as_ref()
            .is_some_and(|session| !session.offer.is_actionable());
        if no_longer_actionable {
            self.snap_assist = None;
        }
        if changed || no_longer_actionable {
            self.request_all_output_frames();
        }
        changed || no_longer_actionable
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
        let matching_outputs: Vec<_> = self
            .output_manager
            .registry()
            .iter()
            .filter(|candidate| candidate.is_enabled())
            .filter_map(|candidate| {
                let bounds = self
                    .output_manager
                    .logical_bounds(candidate.id())
                    .ok()
                    .flatten()?;
                let origin = bounds.origin();
                let size = bounds.size();
                let rect = TileRect::new(
                    i32::try_from(origin.x).ok()?,
                    i32::try_from(origin.y).ok()?,
                    size.width,
                    size.height,
                )?;
                (rect == output).then_some(candidate.id())
            })
            .collect();
        // Identical logical rectangles cannot identify an owning monitor
        // safely; do not create an offer whose lifecycle would be ambiguous.
        let [output_id] = matching_outputs.as_slice() else {
            self.snap_assist = None;
            self.request_all_output_frames();
            return;
        };
        let output_id = *output_id;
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

        // Only the just-placed window reserves its zone. Other visible
        // windows are candidates to move into the remaining free zones, so
        // their current locations must not suppress the suggestions.
        let occupied = [snapped_bounds];
        let candidates: Vec<_> = visible
            .iter()
            .map(|(surface, bounds)| SnapAssistWindow {
                id: snap_assist_candidate_id(surface),
                bounds: *bounds,
            })
            .collect();
        let candidate_surfaces: Vec<_> = visible
            .iter()
            .map(|(surface, bounds)| (snap_assist_candidate_id(surface), surface.clone(), *bounds))
            .collect();

        if !visible
            .iter()
            .any(|(surface, _)| surface == dragged_surface)
        {
            self.snap_assist = None;
            self.request_all_output_frames();
            return;
        }
        let dragged_id = snap_assist_candidate_id(dragged_surface);

        let offer = SnapAssistOffer::new(preset, output, gap, &occupied, &candidates, &dragged_id);
        let retained_candidates = candidate_surfaces
            .into_iter()
            .filter(|(id, _, _)| offer.windows.iter().any(|candidate| candidate == id))
            .collect();

        self.snap_assist = SnapAssistSession::new(SnapAssistSessionInit {
            output_id,
            output,
            workspace,
            offer,
            candidates: retained_candidates,
            preset,
            gap,
            reserved_zones: vec![snapped_bounds],
            dragged_id,
            dragged_surface: dragged_surface.clone(),
        });
        self.request_all_output_frames();
    }
}

impl AureaCompositor {
    /// Synchronizes Snap Assist focus with pointer hover. Hit-testing is
    /// shared with click handling, so the visual highlight and committed
    /// placement always refer to the same candidate/zone pair.
    pub(super) fn update_snap_assist_hover(&mut self, x: i32, y: i32) -> bool {
        let reduced_motion = self.dock_presentation.reduced_motion();
        let changed = self
            .snap_assist
            .as_mut()
            .is_some_and(|session| session.hover_at(x, y, reduced_motion));
        if changed {
            self.request_all_output_frames();
        }
        changed
    }

    /// Routes a pointer hit to a zone or commits the selected candidate.
    ///
    /// Clicking a free zone changes the destination; clicking a candidate
    /// applies that candidate to the currently selected zone.
    pub(super) fn select_snap_assist_at(&mut self, x: i32, y: i32) -> bool {
        let reduced_motion = self.dock_presentation.reduced_motion();
        let Some(select_candidate) = self
            .snap_assist
            .as_mut()
            .and_then(|session| session.select_at(x, y, reduced_motion))
        else {
            return false;
        };
        if select_candidate {
            self.apply_snap_assist_selection()
        } else {
            self.request_all_output_frames();
            true
        }
    }

    /// Restores a previously completed Snap group through the normal
    /// compositor geometry/configure path.
    pub(super) fn restore_snap_group(&mut self, group_id: u64) -> bool {
        let restored = self.window_manager.restore_snap_group(group_id);
        if restored {
            self.request_all_output_frames();
        }
        restored
    }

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
        let reduced_motion = self.dock_presentation.reduced_motion();
        let changed = self
            .snap_assist
            .as_mut()
            .is_some_and(|session| session.move_focus(zone_delta, window_delta, reduced_motion));
        if changed {
            self.request_all_output_frames();
        }
        changed
    }

    /// Applies the currently focused window/zone pair if the offer is still valid.
    pub(super) fn apply_snap_assist_selection(&mut self) -> bool {
        let Some(mut session) = self.snap_assist.take() else {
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
        let output_is_current = self
            .output_manager
            .registry()
            .get(session.output_id)
            .filter(|output| output.is_enabled())
            .and_then(|output| {
                let bounds = self
                    .output_manager
                    .logical_bounds(output.id())
                    .ok()
                    .flatten()?;
                let origin = bounds.origin();
                let size = bounds.size();
                TileRect::new(origin.x, origin.y, size.width, size.height)
            })
            == Some(session.output);
        if !output_is_current {
            self.request_all_output_frames();
            return false;
        }
        let still_visible = self
            .window_manager
            .visible_toplevels_with_location()
            .any(|(toplevel, _)| toplevel.wl_surface() == &surface);
        let still_on_output = self
            .window_manager
            .mapped_toplevel_drag_geometry(&surface)
            .and_then(|(location, size)| TileRect::new(location.0, location.1, size.0, size.1))
            .is_some_and(|bounds| {
                bounds.x < session.output.x.saturating_add(session.output.width)
                    && session.output.x < bounds.x.saturating_add(bounds.width)
                    && bounds.y < session.output.y.saturating_add(session.output.height)
                    && session.output.y < bounds.y.saturating_add(bounds.height)
            });

        if !still_visible || !still_on_output || !output_is_current {
            self.request_all_output_frames();
            return false;
        }

        // Snap Assist is an explicit placement decision: detach the selected
        // candidate from automatic tiling before assigning its chosen zone.
        // This also detaches it from any tab group through the window manager's
        // canonical floating transition, matching Drag Snap and Snap Layout.
        if !self.window_manager.set_toplevel_floating(&surface, true) {
            self.request_all_output_frames();
            return false;
        }

        let applied = self.window_manager.set_toplevel_geometry(
            &surface,
            (zone.x, zone.y),
            (zone.width, zone.height),
        );
        if !applied {
            self.snap_assist = Some(session);
            self.request_all_output_frames();
            return false;
        }

        // Keep Snap Assist alive while another free zone and another candidate
        // remain. Each explicit placement becomes reserved geometry, and the
        // placed surface is removed from the candidate pool so it cannot be
        // offered a second time during the same multi-window arrangement.
        let selected_id = snap_assist_candidate_id(&surface);
        session.candidates.retain(|(id, _, _)| id != &selected_id);
        session.reserved_zones.push(zone);
        session.members.push((surface.clone(), zone));
        let candidates: Vec<_> = session
            .candidates
            .iter()
            .map(|(id, _, bounds)| SnapAssistWindow {
                id: id.clone(),
                bounds: *bounds,
            })
            .collect();
        let next_offer = SnapAssistOffer::new(
            session.preset,
            session.output,
            session.gap,
            &session.reserved_zones,
            &candidates,
            &session.dragged_id,
        );
        if let Some(next_selection) = SnapAssistSelection::first(&next_offer) {
            session.offer = next_offer;
            session.selection = next_selection;
            session.focus_transition = None;
            self.snap_assist = Some(session);
        } else if session.members.len() >= 2 {
            // The final explicit placement completes a recoverable Snap group.
            // Group creation is atomic: invalid or stale membership leaves no
            // partially registered group behind.
            let _ = self
                .window_manager
                .create_snap_group(session.output, session.members);
        }
        self.request_all_output_frames();
        true
    }
}

#[cfg(test)]
mod snap_assist_hit_tests {
    use super::{candidate_card_contains, contains};
    use crate::tiling::TileRect;

    #[test]
    fn candidate_card_hit_regions_leave_the_underlying_window_area_available() {
        let bounds = TileRect::new(400, 200, 800, 600).unwrap();

        assert!(candidate_card_contains(bounds, 420, 220));
        assert!(candidate_card_contains(bounds, 420, 250));
        assert!(!candidate_card_contains(bounds, 700, 400));
        assert!(!candidate_card_contains(bounds, 1200, 900));
    }

    #[test]
    fn thumbnail_hit_region_is_clipped_to_small_candidate_bounds() {
        let bounds = TileRect::new(10, 20, 100, 50).unwrap();

        assert!(candidate_card_contains(bounds, 50, 25));
        assert!(candidate_card_contains(bounds, 50, 55));
        assert!(!candidate_card_contains(bounds, 111, 55));
        assert!(!contains(bounds, 111, 55));
    }
}
