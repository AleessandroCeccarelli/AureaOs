// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Dock application identity projection.
//!
//! The Dock never substitutes a generic glyph for a missing application icon.
//! Until the Shell publishes a resolved icon asset, this module exposes only
//! real running application identities to the preview renderer.

use super::*;

impl SmithayDrmOutput {
    pub(super) fn prepare_dock_application_icons(
        &mut self,
        _renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        _elements: &mut Vec<AureaGlesRenderElement>,
        _dock: aurea_desktop_api::desktop::DockPresentation,
        _scale: f64,
        _offset_y: f64,
        _motion_alpha: f32,
    ) -> Result<Vec<String>, String> {
        let mut running_app_ids = Vec::<String>::new();
        for window in scene.dock_windows() {
            if !window.app_id.is_empty() && !running_app_ids.contains(&window.app_id) {
                running_app_ids.push(window.app_id.clone());
            }
        }
        Ok(running_app_ids)
    }
}
