// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Desktop context-menu output and geometry resolution.

use super::*;

impl AureaCompositor {
    pub(super) fn context_menu_layout(
        &self,
        anchor: DesktopPosition,
    ) -> Option<DesktopContextMenuLayout> {
        let anchor_point = DesktopPoint::new(anchor.x, anchor.y);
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
                let origin =
                    DesktopPoint::new(i32::try_from(origin.x).ok()?, i32::try_from(origin.y).ok()?);
                let rect = DesktopRect::new(origin, size.width, size.height)?;
                rect.contains(anchor_point).then_some(rect)
            })?;
        DesktopContextMenuLayout::at(anchor_point, output)
    }
}
