// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Workspace, tiling and Snap presentation state.

use super::*;

impl<'a> RenderScene<'a> {
        /// Captures the keyboard-focused Snap Layout card for this render frame.
        pub fn with_snap_layout_selected_index(mut self, index: usize) -> Self {
            self.snap_layout_selected_index = index.min(5);
            self
        }
    
        /// Returns the focused Snap Layout card index.
        pub fn snap_layout_selected_index(&self) -> usize {
            self.snap_layout_selected_index
        }
    
        /// Adds the immutable window-management preferences for this render frame.
        pub fn with_window_management(
            mut self,
            preferences: aurea_desktop_api::window_management::WindowManagementPreferences,
            active_workspace: usize,
        ) -> Self {
            self.window_management = preferences;
            self.active_workspace = active_workspace.min(3);
            self
        }
    
        /// Returns the window-management preferences captured for this frame.
        pub fn window_management(
            &self,
        ) -> aurea_desktop_api::window_management::WindowManagementPreferences {
            self.window_management
        }
    
        /// Returns the active workspace captured for this frame.
        pub fn active_workspace(&self) -> usize {
            self.active_workspace
        }
    
        /// Adds the one-based workspace number while its transient OSD is visible.
        pub fn with_workspace_osd(mut self, workspace: Option<u8>) -> Self {
            self.workspace_osd = workspace;
            self
        }
    
        /// Returns the workspace number captured for this frame's OSD.
        pub fn workspace_osd(&self) -> Option<u8> {
            self.workspace_osd
        }
    
        /// Adds the eased progress and direction for a transient workspace transition.
        pub fn with_workspace_transition(mut self, transition: Option<(f64, i8)>) -> Self {
            self.workspace_transition = transition;
            self
        }
    
        /// Returns the eased progress and direction for the active transition.
        pub fn workspace_transition(&self) -> Option<(f64, i8)> {
            self.workspace_transition
        }
    
        /// Adds immutable window-drag preview geometry to this render snapshot.
        pub fn with_drag_preview(mut self, preview: Option<crate::tiling::drag::DragPreview>) -> Self {
            self.drag_preview = preview;
            self
        }
    
        /// Returns the drag preview captured for this frame.
        pub fn drag_preview(&self) -> Option<crate::tiling::drag::DragPreview> {
            self.drag_preview
        }
    
        /// Adds the current Snap Assist chooser geometry to this render snapshot.
        pub fn with_snap_assist(mut self, mut presentation: Option<SnapAssistPresentation>) -> Self {
            if let Some(presentation) = presentation.as_mut() {
                presentation.candidate_titles = presentation
                    .candidate_ids
                    .iter()
                    .map(|surface_id| {
                        self.window_chrome
                            .iter()
                            .find(|window| &window.surface_id == surface_id)
                            .map(|window| window.title.clone())
                            .filter(|title| !title.trim().is_empty())
                            .unwrap_or_else(|| {
                                SettingsText::UntitledWindow.resolve(self.locale).to_owned()
                            })
                    })
                    .collect();
            }
            self.snap_assist = presentation;
            self
        }
    
        /// Captures active-workspace Snap group membership for Overview artwork.
        pub fn with_snap_groups(mut self, groups: Vec<(String, usize)>) -> Self {
            self.snap_group_members = groups;
            self
        }
    
        /// Returns the number of windows in the Snap group containing this preview.
        pub fn snap_group_member_count(&self, surface_id: &str) -> Option<usize> {
            self.snap_group_members
                .iter()
                .find_map(|(member, count)| (member == surface_id).then_some(*count))
        }
    
        /// Returns the Snap Assist chooser geometry when an offer is active.
        pub fn snap_assist(&self) -> Option<&SnapAssistPresentation> {
            self.snap_assist.as_ref()
        }
    
        /// Returns the physical horizontal offset for the incoming workspace scene.
        ///
        /// The incoming scene starts just outside the output and settles at zero.
        pub fn workspace_transition_offset(&self, output_width: u32) -> i32 {
            let Some((progress, direction)) = self.workspace_transition else {
                return 0;
            };
            let remaining = (1.0 - progress.clamp(0.0, 1.0)) * f64::from(output_width);
            (remaining * f64::from(direction.signum())).round() as i32
        }
}
