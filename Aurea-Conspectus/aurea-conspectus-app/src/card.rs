// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_app_window::{KeyEvent, Keysym};
use aurea_human_interfaces::localization::{ConspectusText, Locale};
use aurea_ui_paint::{Canvas, Color, Radii, Rect};

use crate::{palette::Palette, text::Typography};

const CARD_WIDTH: f32 = 380.0;
const PADDING: f32 = 24.0;
const FIELD_HEIGHT: f32 = 36.0;
const BUTTON_HEIGHT: f32 = 34.0;
const BUTTON_WIDTH: f32 = 96.0;
const LONGEST_PASSWORD: usize = 256;

/// What a key did to the password card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasswordAction {
    Nothing,
    /// The text changed; paint again.
    Changed,
    Submit,
    Cancel,
}

/// A protected document asks for its password. The typed text is only kept
/// here, shown as dots, handed over once on submit and wiped on drop.
pub struct PasswordCard {
    name: String,
    typed: String,
    wrong: bool,
}

impl PasswordCard {
    pub fn new(name: String, wrong: bool) -> Self {
        Self {
            name,
            typed: String::new(),
            wrong,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn typed_len(&self) -> usize {
        self.typed.chars().count()
    }

    pub fn key(&mut self, key: &KeyEvent) -> PasswordAction {
        let modifiers = key.modifiers;
        match key.keysym {
            Keysym::Return | Keysym::KP_Enter => return PasswordAction::Submit,
            Keysym::Escape => return PasswordAction::Cancel,
            Keysym::BackSpace => {
                return if self.typed.pop().is_some() {
                    self.wrong = false;
                    PasswordAction::Changed
                } else {
                    PasswordAction::Nothing
                };
            }
            _ => {}
        }
        if modifiers.control || modifiers.alt || modifiers.logo {
            return PasswordAction::Nothing;
        }
        let Some(text) = key.text.as_deref() else {
            return PasswordAction::Nothing;
        };
        let mut changed = false;
        for character in text.chars().filter(|c| !c.is_control()) {
            if self.typed.chars().count() < LONGEST_PASSWORD {
                self.typed.push(character);
                changed = true;
            }
        }
        if changed {
            self.wrong = false;
            PasswordAction::Changed
        } else {
            PasswordAction::Nothing
        }
    }

    /// The typed password, leaving the card empty.
    pub fn take_password(&mut self) -> String {
        std::mem::take(&mut self.typed)
    }

    pub fn layout(&self, area: Rect) -> CardLayout {
        let height =
            PADDING * 2.0 + 24.0 + 22.0 + 12.0 + FIELD_HEIGHT + 22.0 + 16.0 + BUTTON_HEIGHT;
        let card = centered(area, CARD_WIDTH, height);
        let inner = card.x + PADDING;
        let width = CARD_WIDTH - PADDING * 2.0;
        let field = Rect {
            x: inner,
            y: card.y + PADDING + 24.0 + 22.0 + 12.0,
            width,
            height: FIELD_HEIGHT,
        };
        let buttons_y = card.bottom() - PADDING - BUTTON_HEIGHT;
        let open = Rect {
            x: card.right() - PADDING - BUTTON_WIDTH,
            y: buttons_y,
            width: BUTTON_WIDTH,
            height: BUTTON_HEIGHT,
        };
        let cancel = Rect {
            x: open.x - 8.0 - BUTTON_WIDTH,
            ..open
        };
        CardLayout {
            card,
            field,
            open,
            cancel,
        }
    }

    /// What a click at (`x`, `y`) does.
    pub fn click(&self, area: Rect, x: f32, y: f32) -> PasswordAction {
        let layout = self.layout(area);
        if layout.open.contains(x, y) {
            PasswordAction::Submit
        } else if layout.cancel.contains(x, y) {
            PasswordAction::Cancel
        } else {
            PasswordAction::Nothing
        }
    }

    pub fn paint(
        &self,
        canvas: &mut Canvas,
        face: &mut Typography,
        palette: &Palette,
        locale: Locale,
        area: Rect,
    ) {
        let layout = self.layout(area);
        paint_card_surface(canvas, palette, layout.card);
        let inner = layout.card.x + PADDING;
        let width = CARD_WIDTH - PADDING * 2.0;
        let line = face.line_height();
        let mut baseline = layout.card.y + PADDING + face.ascent();
        let title = face.fit(ConspectusText::PasswordRequired.resolve(locale), width);
        face.draw(canvas, inner, baseline, &title, palette.text);
        baseline += 22.0;
        let file = face.fit(&self.name, width);
        face.draw(canvas, inner, baseline, &file, palette.subdued_text);

        canvas.fill_rounded_rect(layout.field, Radii::all(6.0), palette.background);
        let border = if self.wrong {
            palette.critical
        } else {
            palette.border
        };
        canvas.stroke_rounded_rect(layout.field, Radii::all(6.0), 1.0, border);
        let field_baseline = layout.field.y + (FIELD_HEIGHT - line) / 2.0 + face.ascent();
        if self.typed.is_empty() {
            let label = face.fit(ConspectusText::PasswordLabel.resolve(locale), width - 24.0);
            face.draw(
                canvas,
                inner + 12.0,
                field_baseline,
                &label,
                palette.subdued_text,
            );
        } else {
            let dots = self.typed_len().min(((width - 24.0) / 12.0) as usize);
            for index in 0..dots {
                let cx = inner + 18.0 + index as f32 * 12.0;
                let cy = layout.field.y + FIELD_HEIGHT / 2.0;
                canvas.fill_rounded_rect(
                    Rect {
                        x: cx - 3.0,
                        y: cy - 3.0,
                        width: 6.0,
                        height: 6.0,
                    },
                    Radii::all(3.0),
                    palette.text,
                );
            }
        }
        if self.wrong {
            let text = face.fit(ConspectusText::WrongPassword.resolve(locale), width);
            let y = layout.field.bottom() + 8.0 + face.ascent();
            face.draw(canvas, inner, y, &text, palette.critical);
        }
        button(
            canvas,
            face,
            palette,
            layout.cancel,
            ConspectusText::Cancel.resolve(locale),
            false,
        );
        button(
            canvas,
            face,
            palette,
            layout.open,
            ConspectusText::Open.resolve(locale),
            true,
        );
    }
}

impl Drop for PasswordCard {
    fn drop(&mut self) {
        // Overwrite the password before the memory is freed.
        let length = self.typed.len();
        self.typed.clear();
        self.typed.extend(std::iter::repeat_n('\0', length));
        self.typed.clear();
    }
}

/// Where the parts of the password card are, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CardLayout {
    pub card: Rect,
    pub field: Rect,
    pub open: Rect,
    pub cancel: Rect,
}

/// A line of text in the middle of the window: the empty window's hint or
/// the reason a file did not open.
pub fn paint_message(
    canvas: &mut Canvas,
    face: &mut Typography,
    palette: &Palette,
    area: Rect,
    text: &str,
    colour: Color,
) {
    let shown = face.fit(text, (area.width - 48.0).max(0.0));
    let width = face.measure(&shown);
    let baseline = area.y + (area.height - face.line_height()) / 2.0 + face.ascent();
    let _ = palette;
    face.draw(
        canvas,
        area.x + (area.width - width) / 2.0,
        baseline,
        &shown,
        colour,
    );
}

fn centered(area: Rect, width: f32, height: f32) -> Rect {
    Rect {
        x: area.x + ((area.width - width) / 2.0).max(0.0),
        y: area.y + ((area.height - height) / 2.0).max(0.0),
        width: width.min(area.width),
        height: height.min(area.height),
    }
}

fn paint_card_surface(canvas: &mut Canvas, palette: &Palette, card: Rect) {
    let shadow = Rect {
        y: card.y + 4.0,
        ..card
    };
    canvas.fill_rounded_rect(shadow, Radii::all(12.0), palette.shadow);
    canvas.fill_rounded_rect(card, Radii::all(12.0), palette.card);
    canvas.stroke_rounded_rect(card, Radii::all(12.0), 1.0, palette.border);
}

fn button(
    canvas: &mut Canvas,
    face: &mut Typography,
    palette: &Palette,
    rect: Rect,
    label: &str,
    primary: bool,
) {
    let (fill, ink) = if primary {
        (palette.accent, palette.on_accent)
    } else {
        (palette.background, palette.text)
    };
    canvas.fill_rounded_rect(rect, Radii::all(6.0), fill);
    if !primary {
        canvas.stroke_rounded_rect(rect, Radii::all(6.0), 1.0, palette.border);
    }
    let label = face.fit(label, rect.width - 12.0);
    let width = face.measure(&label);
    let baseline = rect.y + (rect.height - face.line_height()) / 2.0 + face.ascent();
    face.draw(
        canvas,
        rect.x + (rect.width - width) / 2.0,
        baseline,
        &label,
        ink,
    );
}

/// Shown over the window while a drag carrying files is above it: the page
/// dims, an accent frame marks the window as the target, and a card says
/// that dropping opens the file.
pub fn paint_drop_hint(
    canvas: &mut Canvas,
    face: &mut Typography,
    palette: &Palette,
    area: Rect,
    text: &str,
) {
    canvas.set_clip(Some(area));
    canvas.fill_rect(area, palette.scrim);
    let frame = Rect {
        x: area.x + 10.0,
        y: area.y + 10.0,
        width: (area.width - 20.0).max(1.0),
        height: (area.height - 20.0).max(1.0),
    };
    canvas.stroke_rounded_rect(frame, Radii::all(12.0), 3.0, palette.accent);
    let label = face.fit(text, (area.width - 80.0).max(40.0));
    let width = face.measure(&label) + 48.0;
    let height = face.line_height() + 32.0;
    let card = centered(area, width, height);
    paint_card_surface(canvas, palette, card);
    let baseline = card.y + (card.height - face.line_height()) / 2.0 + face.ascent();
    face.draw(canvas, card.x + 24.0, baseline, &label, palette.text);
    canvas.set_clip(None);
}
