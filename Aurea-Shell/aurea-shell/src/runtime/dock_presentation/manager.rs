// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns the Shell-to-compositor Dock presentation channels.

use aurea_desktop_api::desktop::{
    DockPresentationController, DockPresentationStyle, DockPreviewController,
    DockPreviewSnapshot,
};
use aurea_desktop_api::appearance::MotionStyle;

/// Coordinates the Dock's compositor-facing presentation policy.
///
/// The desktop model remains owned by ShellRuntime; this manager owns only the
/// channels and publication lifecycle for the Dock surface and its previews.
pub(super) struct DockPresentationManager {
    controller: DockPresentationController,
    previews: Option<DockPreviewController>,
}

impl DockPresentationManager {
    pub(super) fn new(controller: DockPresentationController) -> Self {
        Self {
            controller,
            previews: None,
        }
    }

    pub(super) fn set_style(&self, style: DockPresentationStyle) -> bool {
        self.controller.set_style(style)
    }

    pub(super) fn set_reduced_transparency(&self, reduced: bool) {
        self.controller.set_reduced_transparency(reduced);
    }

    pub(super) fn set_launcher_open(&self, open: bool) {
        self.controller.set_launcher_open(open);
    }

    pub(super) fn set_dock_visible(&self, visible: bool) {
        self.controller.set_dock_visible(visible);
    }

    pub(super) fn set_motion_policy(&self, entrance: MotionStyle, exit: MotionStyle) {
        let _ = self.controller.set_motion_policy(entrance, exit);
        if let Some(previews) = self.previews.as_ref() {
            let _ = previews.set_motion_policy(entrance, exit);
        }
    }

    pub(super) fn attach_previews(&mut self, controller: DockPreviewController) {
        self.previews = Some(controller);
    }

    pub(super) fn publish_preview(&self, snapshot: Option<DockPreviewSnapshot>) -> bool {
        self.previews
            .as_ref()
            .is_some_and(|controller| controller.publish(snapshot))
    }

    pub(super) fn clear_preview(&self) {
        if let Some(controller) = self.previews.as_ref() {
            let _ = controller.publish(None);
        }
    }
}
