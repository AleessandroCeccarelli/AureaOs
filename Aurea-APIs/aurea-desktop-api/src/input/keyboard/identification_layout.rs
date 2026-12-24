// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Responsive geometry for the guided keyboard-identification surface.

/// A logical rectangle in output coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyboardIdentificationRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl KeyboardIdentificationRect {
    fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns whether this rectangle is fully contained by the output.
    pub fn is_inside(self, width: f32, height: f32) -> bool {
        self.x >= 0.0
            && self.y >= 0.0
            && self.width > 0.0
            && self.height > 0.0
            && self.x + self.width <= width
            && self.y + self.height <= height
    }
}

/// All hit/render regions for the keyboard-identification dialog.
///
/// Coordinates are logical output pixels. The dialog is centered with a
/// minimum safe margin and switches to a compact arrangement on small outputs.
/// Renderers must wrap text inside the supplied text regions rather than
/// extending the surface beyond these bounds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyboardIdentificationDialogLayout {
    pub dialog: KeyboardIdentificationRect,
    pub symbol: KeyboardIdentificationRect,
    pub title: KeyboardIdentificationRect,
    pub instruction: KeyboardIdentificationRect,
    pub key_hint: KeyboardIdentificationRect,
    pub manual_action: KeyboardIdentificationRect,
    pub cancel_action: KeyboardIdentificationRect,
    /// Compact close affordance in the dialog's upper-right corner.
    pub close_action: KeyboardIdentificationRect,
    pub compact: bool,
}

impl KeyboardIdentificationDialogLayout {
    /// Computes a centered dialog that remains inside the usable output area.
    ///
    /// Returns None for invalid or impractically small output dimensions;
    /// callers should defer presentation rather than draw clipped controls.
    pub fn for_output(width: f32, height: f32) -> Option<Self> {
        if !width.is_finite() || !height.is_finite() || width < 280.0 || height < 220.0 {
            return None;
        }

        let margin = 12.0_f32.min(width / 20.0).min(height / 20.0);
        let available_width = width - margin * 2.0;
        let available_height = height - margin * 2.0;
        let dialog_width = available_width.min(640.0);
        let dialog_height = available_height.min(400.0);
        let x = (width - dialog_width) / 2.0;
        let y = (height - dialog_height) / 2.0;
        let compact = dialog_width < 520.0 || dialog_height < 360.0;
        let inset = if compact { 8.0 } else { 28.0 };
        let content_width = dialog_width - inset * 2.0;
        let symbol_size = if compact { 28.0 } else { 56.0 };
        let gap = if compact { 4.0 } else { 12.0 };
        let top = y + inset;

        let close_size = if compact { 24.0 } else { 32.0 };
        let close_action = KeyboardIdentificationRect::new(
            x + dialog_width - inset - close_size,
            y + inset,
            close_size,
            close_size,
        );

        let symbol = KeyboardIdentificationRect::new(
            x + (dialog_width - symbol_size) / 2.0,
            top,
            symbol_size,
            symbol_size,
        );
        let title_y = symbol.y + symbol.height + gap;
        let title_height = if compact { 22.0 } else { 36.0 };
        let instruction_y = title_y + title_height + gap;
        let instruction_height = if compact { 32.0 } else { 56.0 };
        let key_y = instruction_y + instruction_height + gap;
        let key_height = if compact { 24.0 } else { 40.0 };
        let footer_height = if compact { 28.0 } else { 42.0 };
        let footer_y = y + dialog_height - inset - footer_height;
        let action_gap = 12.0;
        let action_width = (content_width - action_gap) / 2.0;

        let layout = Self {
            dialog: KeyboardIdentificationRect::new(x, y, dialog_width, dialog_height),
            symbol,
            title: KeyboardIdentificationRect::new(x + inset, title_y, content_width, title_height),
            instruction: KeyboardIdentificationRect::new(
                x + inset,
                instruction_y,
                content_width,
                instruction_height,
            ),
            key_hint: KeyboardIdentificationRect::new(x + inset, key_y, content_width, key_height),
            manual_action: KeyboardIdentificationRect::new(
                x + inset,
                footer_y,
                action_width,
                footer_height,
            ),
            cancel_action: KeyboardIdentificationRect::new(
                x + inset + action_width + action_gap,
                footer_y,
                action_width,
                footer_height,
            ),
            close_action,
            compact,
        };

        // Refuse a layout if content regions collide vertically. A caller can
        // postpone the dialog instead of silently clipping its controls.
        let content_bottom = layout.key_hint.y + layout.key_hint.height;
        (content_bottom + gap <= footer_y
            && [
                layout.dialog,
                layout.symbol,
                layout.title,
                layout.instruction,
                layout.key_hint,
                layout.manual_action,
                layout.cancel_action,
                layout.close_action,
            ]
            .into_iter()
            .all(|rect| rect.is_inside(width, height)))
        .then_some(layout)
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/input/keyboard/identification_layout_tests.rs"]
mod tests;

/// Immutable content required by the native keyboard-identification popup.
///
/// The device name is presentation metadata only; physical geometry and
/// software layout remain separate decisions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyboardIdentificationPresentation {
    pub prompt: super::layout::KeyboardIdentificationPrompt,
    pub device_name: String,
}
