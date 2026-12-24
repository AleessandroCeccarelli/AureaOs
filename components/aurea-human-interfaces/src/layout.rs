// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Responsive layout for the native Personalization surface.

use crate::{
    controls::{ControlId, ControlRole, Widget},
    geometry::{Point, Rect, Size},
    settings::wallpaper::{WallpaperPlacement, WallpaperSettingsView},
};

const PANEL_MAX_WIDTH: u32 = 760;
const PANEL_MIN_WIDTH: u32 = 320;
const ROW_HEIGHT: u32 = 40;
const SECTION_GAP: i32 = 28;
const CONTROL_GAP: u32 = 8;

/// Logical viewport dimensions supplied by the compositor output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewport {
    pub size: Size,
}

/// Complete semantic layout for the wallpaper Personalization page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonalizationLayout {
    pub panel: Rect,
    pub widgets: Vec<Widget>,
}

impl PersonalizationLayout {
    /// Builds a centered, output-constrained page. Controls remain semantic;
    /// the GLES adapter is responsible only for painting their bounds.
    pub fn wallpaper(view: &WallpaperSettingsView, viewport: Viewport) -> Option<Self> {
        if viewport.size.width < PANEL_MIN_WIDTH || viewport.size.height < 360 {
            return None;
        }

        let width = viewport.size.width.min(PANEL_MAX_WIDTH);
        let height = viewport.size.height.saturating_sub(48).min(680);
        let panel = Rect::new(
            i32::try_from(viewport.size.width.saturating_sub(width) / 2).ok()?,
            i32::try_from(viewport.size.height.saturating_sub(height) / 2).ok()?,
            width,
            height,
        );
        let inner = panel.inset(crate::geometry::Insets::all(24));
        let left = inner.origin.x;
        let mut y = inner.origin.y;
        let content_width = inner.size.width;
        let mut widgets = Vec::new();

        widgets.push(
            Widget::new(
                ControlId(1),
                ControlRole::Window,
                "Personalizzazione",
                panel,
            )
            .with_description("Impostazioni dello sfondo per ciascun desktop"),
        );
        widgets.push(
            Widget::new(
                ControlId(2),
                ControlRole::Label,
                "Scegli il desktop",
                Rect::new(left, y, content_width, 24),
            )
            .with_focus_order(0),
        );
        y += 30;

        let workspace_gap = CONTROL_GAP;
        let workspace_columns = view.workspaces().len().clamp(1, 4) as u32;
        let workspace_width = content_width
            .saturating_sub(workspace_gap * workspace_columns.saturating_sub(1))
            / workspace_columns;
        for (index, mut widget) in view.workspace_widgets((left, y)).into_iter().enumerate() {
            let column = index as u32 % workspace_columns;
            let row = index as u32 / workspace_columns;
            widget.bounds = Rect::new(
                left + (column * (workspace_width + workspace_gap)) as i32,
                y + (row * (ROW_HEIGHT + workspace_gap)) as i32,
                workspace_width,
                ROW_HEIGHT,
            );
            widget.focus_order = Some(crate::controls::FocusOrder(index as u16));
            widgets.push(widget);
        }
        let workspace_rows = view.workspaces().len().div_ceil(workspace_columns as usize);
        y += (workspace_rows as u32 * (ROW_HEIGHT + workspace_gap)) as i32 + SECTION_GAP;

        widgets.push(Widget::new(
            ControlId(3),
            ControlRole::Label,
            "Sfondo",
            Rect::new(left, y, content_width, 24),
        ));
        y += 30;

        if view.choices().is_empty() {
            widgets.push(Widget::new(
                ControlId(4),
                ControlRole::Label,
                "Nessuno sfondo disponibile",
                Rect::new(left, y, content_width, ROW_HEIGHT),
            ));
            y += ROW_HEIGHT as i32;
        } else {
            let columns = if content_width >= 560 { 3_u32 } else { 2_u32 };
            let gap = CONTROL_GAP;
            let cell_width = content_width.saturating_sub(gap * (columns - 1)) / columns;
            for (index, choice) in view.choices().iter().enumerate() {
                let column = index as u32 % columns;
                let row = index as u32 / columns;
                let selected = view
                    .workspace(view.active_workspace())
                    .and_then(|workspace| workspace.selected_wallpaper.as_deref())
                    == Some(choice.id.as_str());
                let mut widget = Widget::new(
                    ControlId(200 + index as u64),
                    ControlRole::RadioOption,
                    choice.title.clone(),
                    Rect::new(
                        left + (column * (cell_width + gap)) as i32,
                        y + (row * (ROW_HEIGHT + gap)) as i32,
                        cell_width,
                        ROW_HEIGHT,
                    ),
                )
                .with_description(format!("Seleziona lo sfondo {}", choice.title))
                .with_focus_order((4 + index) as u16);
                widget.state.selected = selected;
                widgets.push(widget);
            }
            let rows = view.choices().len().div_ceil(columns as usize);
            y += (rows as u32 * (ROW_HEIGHT + gap)) as i32;
        }

        y += SECTION_GAP;
        widgets.push(Widget::new(
            ControlId(4),
            ControlRole::Label,
            "Adattamento",
            Rect::new(left, y, content_width, 24),
        ));
        y += 30;

        let active_placement = view
            .workspace(view.active_workspace())
            .map(|workspace| workspace.placement)
            .unwrap_or_default();
        let placement_gap = CONTROL_GAP;
        let placement_width = content_width.saturating_sub(placement_gap * 3) / 4;
        for (index, (placement, label)) in [
            (WallpaperPlacement::Fill, "Riempi"),
            (WallpaperPlacement::Fit, "Adatta"),
            (WallpaperPlacement::Stretch, "Estendi"),
            (WallpaperPlacement::Center, "Centra"),
        ]
        .into_iter()
        .enumerate()
        {
            let mut widget = Widget::new(
                ControlId(300 + index as u64),
                ControlRole::RadioOption,
                label,
                Rect::new(
                    left + index as i32 * (placement_width as i32 + placement_gap as i32),
                    y,
                    placement_width,
                    ROW_HEIGHT,
                ),
            )
            .with_description(format!("Modalità di adattamento: {label}"))
            .with_focus_order((100 + index) as u16);
            widget.state.selected = placement == active_placement;
            widgets.push(widget);
        }

        Some(Self { panel, widgets })
    }

    /// Returns the topmost actionable widget containing a logical pointer.
    pub fn control_at(&self, point: Point) -> Option<&Widget> {
        self.widgets
            .iter()
            .rev()
            .find(|widget| widget.is_actionable() && widget.bounds.contains(point))
    }
}

#[cfg(test)]
#[path = "../tests/unit/layout_tests.rs"]
mod tests;
