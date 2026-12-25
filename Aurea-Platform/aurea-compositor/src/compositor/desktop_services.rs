// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! desktop services operations for AureaCompositor.

use super::*;

impl AureaCompositor {
    pub fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor_state
    }

    /// Returns the XDG shell protocol state.
    pub fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell_state
    }

    /// Returns the compositor-owned desktop manager.
    pub fn desktop_manager(&self) -> &DesktopManager {
        &self.desktop_manager
    }

    /// Returns mutable access to desktop appearance policy.
    pub fn desktop_manager_mut(&mut self) -> &mut DesktopManager {
        &mut self.desktop_manager
    }

    /// Returns the desktop-entry model for the active virtual workspace.
    pub fn desktop_items(&self) -> &DesktopItemsManager {
        &self.windowing.desktop_items[self.windowing.window_manager.active_workspace()]
    }

    /// Returns mutable access to the active workspace's desktop-entry model.
    pub fn desktop_items_mut(&mut self) -> &mut DesktopItemsManager {
        let workspace = self.windowing.window_manager.active_workspace();
        &mut self.windowing.desktop_items[workspace]
    }

    /// Returns desktop entries for a stable workspace identity.
    pub fn desktop_items_by_id(&self, workspace_id: u64) -> Option<&DesktopItemsManager> {
        let index = self.workspace_index_by_id(workspace_id)?;
        self.windowing.desktop_items.get(index)
    }

    /// Returns mutable desktop entries for a stable workspace identity.
    pub fn desktop_items_by_id_mut(
        &mut self,
        workspace_id: u64,
    ) -> Option<&mut DesktopItemsManager> {
        let index = self.workspace_index_by_id(workspace_id)?;
        self.windowing.desktop_items.get_mut(index)
    }

    /// Returns the selected desktop item for a stable workspace identity.
    pub fn desktop_selection_by_workspace_id(&self, workspace_id: u64) -> Option<&str> {
        let index = self.workspace_index_by_id(workspace_id)?;
        self.windowing.desktop_selections.get(index)?.as_deref()
    }

    /// Applies a system Trash state consistently to every virtual workspace.
    pub fn set_trash_state_for_all_workspaces(
        &mut self,
        state: aurea_desktop_api::desktop::DesktopTrashState,
    ) {
        for desktop in &mut self.windowing.desktop_items {
            desktop.set_trash_state(state);
        }
    }

    /// Queues an animated UI asset without decoding on the compositor thread.
    ///
    /// The bounded media worker is created only for the first requested asset.
    pub fn request_animated_media(
        &mut self,
        key: impl Into<String>,
        format: aurea_media::AnimationFormat,
        encoded: Vec<u8>,
        limits: aurea_media::DecodeLimits,
    ) -> Result<(), String> {
        if self.animated_media.is_none() {
            self.animated_media = Some(
                crate::render::text::AnimatedMediaRenderer::new()
                    .map_err(|error| format!("Could not start animated-media worker: {error}"))?,
            );
        }
        let Some(renderer) = self.animated_media.as_mut() else {
            return Err("Animated-media renderer initialization did not complete".to_owned());
        };
        renderer.request(key, format, encoded, limits)
    }

    /// Draws a cached animated asset into a visible compositor-owned RGBA canvas.
    ///
    /// Call only while building a visible surface; this is also what registers
    /// its next frame deadline. Hidden surfaces must stop calling this method.
    #[expect(
        clippy::too_many_arguments,
        reason = "The compositor drawing boundary passes the mutable RGBA canvas, its dimensions, frame time and independent destination coordinates explicitly."
    )]
    pub fn draw_animated_media(
        &mut self,
        key: &str,
        pixels: &mut [u8],
        width: usize,
        height: usize,
        elapsed: std::time::Duration,
        left: i32,
        top: i32,
    ) -> Result<Option<std::time::Duration>, String> {
        let Some(renderer) = self.animated_media.as_mut() else {
            return Ok(None);
        };
        renderer.draw(key, pixels, width, height, elapsed, left, top)
    }

    /// Releases decoded frames and any pending redraw deadline for one asset.
    pub fn remove_animated_media(&mut self, key: &str) {
        if let Some(renderer) = self.animated_media.as_mut() {
            renderer.remove(key);
        }
    }

    /// Pauses frame scheduling for an asset while its owning surface is hidden.
    ///
    /// Decoded pixels remain cached; the next visible draw registers a new deadline.
    pub fn set_animated_media_visible(&mut self, key: &str, visible: bool) {
        if let Some(renderer) = self.animated_media.as_mut() {
            renderer.set_visible(key, visible);
        }
    }

    /// Collects completed decodes and schedules frames only for assets drawn visibly.
    pub fn poll_animated_media(&mut self) -> bool {
        let Some(renderer) = self.animated_media.as_mut() else {
            return false;
        };
        let previous_active = renderer.active_len();
        renderer.collect_ready();
        let decoded = renderer.active_len() != previous_active;
        let due = !renderer
            .take_due_redraws(std::time::Instant::now())
            .is_empty();
        if decoded || due {
            self.request_all_output_frames();
        }
        decoded || due
    }

    /// Earliest visible animated-media frame boundary for Calloop dispatch.
    pub fn next_animated_media_deadline(&self) -> Option<std::time::Instant> {
        self.animated_media
            .as_ref()
            .and_then(crate::render::text::AnimatedMediaRenderer::next_redraw_deadline)
    }
}
