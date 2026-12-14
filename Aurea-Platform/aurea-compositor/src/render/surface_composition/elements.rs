// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Focused surface-composition operations.

use smithay::{
    backend::renderer::{
        ImportAll, Renderer,
        element::{
            Kind,
            surface::{WaylandSurfaceRenderElement, render_elements_from_surface_tree},
        },
    },
    desktop::PopupManager,
    utils::Physical,
};

use super::super::*;

impl<'a> RenderScene<'a> {
    /// Imports mapped toplevel surface trees as Smithay render elements.
    ///
    /// Window and output positions are stored in logical coordinates. Elements
    /// are positioned relative to the output origin and converted to physical
    /// pixels using the target output's scale factor.
    pub fn render_elements<R>(
        &self,
        renderer: &mut R,
        scale: f64,
        output_origin: (i32, i32),
        transition_offset: i32,
    ) -> Vec<WaylandSurfaceRenderElement<R>>
    where
        R: Renderer + ImportAll,
        R::TextureId: Clone + 'static,
    {
        let mut elements = Vec::new();

        // DrmCompositor consumes elements front-to-back. WindowManager stores
        // toplevels bottom-to-top, while Smithay's surface-tree renderer already
        // emits each tree from the nearest surface to the deepest subsurface.
        for toplevel in self.toplevels.iter().rev() {
            let visual_location = toplevel
                .transition
                .map(|frame| frame.bounds)
                .map_or(toplevel.location, |bounds| {
                    Point::from((bounds.x.round() as i32, bounds.y.round() as i32))
                });
            let opacity = toplevel
                .transition
                .map_or(1.0, |frame| frame.opacity.clamp(0.0, 1.0));
            let location: Point<i32, Physical> = Point::<f64, Logical>::from((
                f64::from(visual_location.x) - f64::from(output_origin.0),
                f64::from(visual_location.y) - f64::from(output_origin.1),
            ))
            .to_physical(scale)
            .to_i32_round()
                + Point::<i32, Physical>::from((transition_offset, 0));

            let root = toplevel.surface.wl_surface();
            // PopupManager yields nested popups before their parents. Keep that
            // order so the visually topmost popup precedes its owner in the
            // front-to-back element list.
            for (popup, popup_offset) in PopupManager::popups_for_surface(root) {
                let popup_origin = visual_location + popup_offset - popup.geometry().loc;
                let popup_location: Point<i32, Physical> = Point::<f64, Logical>::from((
                    f64::from(popup_origin.x) - f64::from(output_origin.0),
                    f64::from(popup_origin.y) - f64::from(output_origin.1),
                ))
                .to_physical(scale)
                .to_i32_round()
                    + Point::<i32, Physical>::from((transition_offset, 0));

                elements.extend(render_elements_from_surface_tree(
                    renderer,
                    popup.wl_surface(),
                    popup_location,
                    scale,
                    opacity,
                    Kind::Unspecified,
                ));
            }

            elements.extend(render_elements_from_surface_tree(
                renderer,
                root,
                location,
                scale,
                opacity,
                Kind::Unspecified,
            ));
        }

        // A client-provided pointer surface is a distinct topmost scene layer.
        // Keep it in the same GLES/Smithay surface-tree path as application
        // content, but place it before the window elements in front-to-back order.
        if let Some((surface, location, _pointer_anchor)) = &self.cursor_surface {
            let cursor_location: Point<i32, Physical> = Point::<f64, Logical>::from((
                f64::from(location.x) - f64::from(output_origin.0),
                f64::from(location.y) - f64::from(output_origin.1),
            ))
            .to_physical(scale)
            .to_i32_round();

            let cursor_elements = render_elements_from_surface_tree(
                renderer,
                surface,
                cursor_location,
                scale,
                1.0,
                Kind::Cursor,
            );
            elements.splice(0..0, cursor_elements);
        }

        elements
    }
}
