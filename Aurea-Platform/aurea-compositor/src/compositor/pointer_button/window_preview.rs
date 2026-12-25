// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Window-preview hit testing shared by overview and pointer input.

use super::*;

impl AureaCompositor {
    pub(super) fn window_preview_surface_at(
        &self,
        location: smithay::utils::Point<f64, smithay::utils::Logical>,
    ) -> Option<wayland_server::protocol::wl_surface::WlSurface> {
        use std::hash::{Hash, Hasher};

        let output = self
            .output_manager
            .registry()
            .iter()
            .filter(|output| output.is_enabled())
            .find_map(|output| {
                let bounds = self
                    .output_manager
                    .logical_bounds(output.id())
                    .ok()
                    .flatten()?;
                let origin = bounds.origin();
                let size = bounds.size();
                let rect = DesktopRect::new(
                    DesktopPoint::new(i32::try_from(origin.x).ok()?, i32::try_from(origin.y).ok()?),
                    size.width,
                    size.height,
                )?;
                rect.contains(DesktopPoint::new(
                    location.x.round() as i32,
                    location.y.round() as i32,
                ))
                .then_some(rect)
            })?;

        let scene = crate::render::RenderScene::from_window_manager(&self.windowing.window_manager);
        let snapshots = scene.window_preview_snapshots(256, 256);
        if snapshots.is_empty() {
            return None;
        }
        let inputs = snapshots
            .iter()
            .take(12)
            .map(|(id, _, snapshot)| DesktopWindowPreviewInput {
                id: id.clone(),
                width: snapshot.width(),
                height: snapshot.height(),
            })
            .collect::<Vec<_>>();
        let columns = if inputs.len() <= 2 {
            inputs.len() as u32
        } else {
            3
        };
        let output_scale = self
            .output_manager
            .registry()
            .iter()
            .filter(|candidate| candidate.is_enabled())
            .find(|candidate| {
                self.display.output_manager
                    .logical_bounds(candidate.id())
                    .ok()
                    .flatten()
                    .is_some_and(|bounds| {
                        let origin = bounds.origin();
                        let size = bounds.size();
                        i32::try_from(origin.x).ok() == Some(output.origin().x)
                            && i32::try_from(origin.y).ok() == Some(output.origin().y)
                            && size.width == output.width()
                            && size.height == output.height()
                    })
            })
            .map(|candidate| {
                candidate
                    .fractional_scale()
                    .map(|scale| scale.as_f64())
                    .unwrap_or_else(|| f64::from(candidate.scale()))
            })
            .unwrap_or(1.0);
        let panel_width_physical =
            (f64::from(output.width()) * output_scale).round().max(1.0) as u32;
        let panel_height_physical =
            (f64::from(output.height()) * output_scale).round().max(1.0) as u32;
        let panel_width = panel_width_physical
            .saturating_mul(3)
            .saturating_div(4)
            .clamp(1, 960);
        let panel_height = panel_width
            .saturating_mul(5)
            .saturating_div(8)
            .min(panel_height_physical.saturating_sub(32).max(1));
        let panel_width = (f64::from(panel_width) / output_scale).floor().max(1.0) as u32;
        let panel_height = (f64::from(panel_height) / output_scale).floor().max(1.0) as u32;
        let panel_origin = DesktopPoint::new(
            output.origin().x
                + i32::try_from(output.width().saturating_sub(panel_width) / 2).ok()?,
            output.origin().y
                + i32::try_from(output.height().saturating_sub(panel_height) / 2).ok()?,
        );
        let panel = DesktopRect::new(panel_origin, panel_width, panel_height)?;
        let previews = DesktopWindowPreviewLayout::grid(panel, &inputs, columns, 24, 16);
        let point = DesktopPoint::new(location.x.round() as i32, location.y.round() as i32);
        let preview_id = DesktopWindowPreviewLayout::preview_at(&previews, point)?.id();

        self.windowing.window_manager.mapped_toplevels().find_map(|toplevel| {
            let surface = toplevel.wl_surface();
            let mut identity = std::collections::hash_map::DefaultHasher::new();
            surface.id().hash(&mut identity);
            (format!("{:016x}", identity.finish()) == preview_id).then(|| surface.clone())
        })
    }
}
