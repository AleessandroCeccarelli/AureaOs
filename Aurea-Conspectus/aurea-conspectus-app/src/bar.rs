// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_app_window::WindowState;
use aurea_ui_paint::{Canvas, Color, Radii, Rect};

use crate::{palette::Palette, text::Typography};

/// Height of the top bar, in logical pixels.
pub const BAR_HEIGHT: f32 = 40.0;
const BUTTON_WIDTH: f32 = 46.0;
const SIDE_PADDING: f32 = 16.0;

/// What is under the pointer in the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarHit {
    Minimize,
    Maximize,
    Close,
    /// Empty bar: drags the window, a double click maximizes it.
    Drag,
}

/// The caption buttons, left to right, when the window draws its own frame.
fn buttons(width: f32) -> [(BarHit, Rect); 3] {
    let at = |index: f32, hit| {
        (
            hit,
            Rect {
                x: width - BUTTON_WIDTH * (3.0 - index),
                y: 0.0,
                width: BUTTON_WIDTH,
                height: BAR_HEIGHT,
            },
        )
    };
    [
        at(0.0, BarHit::Minimize),
        at(1.0, BarHit::Maximize),
        at(2.0, BarHit::Close),
    ]
}

/// What is at (`x`, `y`) of the bar; `None` below it.
pub fn hit(x: f32, y: f32, width: f32, state: WindowState) -> Option<BarHit> {
    if !(0.0..BAR_HEIGHT).contains(&y) || !(0.0..width).contains(&x) {
        return None;
    }
    if state.draws_own_frame() {
        for (which, rect) in buttons(width) {
            if rect.contains(x, y) {
                return Some(which);
            }
        }
    }
    Some(BarHit::Drag)
}

/// The text and state the bar shows.
pub struct BarContent<'a> {
    pub title: &'a str,
    /// For example "3 / 12"; empty when no document is open.
    pub position: &'a str,
}

/// Draws the bar over the top `BAR_HEIGHT` of the canvas.
pub fn paint(
    canvas: &mut Canvas,
    face: &mut Typography,
    palette: &Palette,
    content: &BarContent,
    state: WindowState,
    hovered: Option<BarHit>,
) {
    let (width, _) = canvas.size();
    let bar = Rect {
        x: 0.0,
        y: 0.0,
        width,
        height: BAR_HEIGHT,
    };
    let radii = if state.draws_own_frame() && state.has_rounded_corners() {
        Radii::top(8.0)
    } else {
        Radii::default()
    };
    canvas.fill_rounded_rect(bar, radii, palette.bar);
    canvas.fill_rect(
        Rect {
            x: 0.0,
            y: BAR_HEIGHT - 1.0,
            width,
            height: 1.0,
        },
        palette.border,
    );

    let baseline = (BAR_HEIGHT - face.line_height()) / 2.0 + face.ascent();
    let buttons_width = if state.draws_own_frame() {
        BUTTON_WIDTH * 3.0
    } else {
        0.0
    };
    let position_width = face.measure(content.position);
    let title_room = (width - buttons_width - position_width - SIDE_PADDING * 3.0).max(0.0);
    let title = face.fit(content.title, title_room);
    face.draw(canvas, SIDE_PADDING, baseline, &title, palette.text);
    let position_x = width - buttons_width - SIDE_PADDING - position_width;
    face.draw(
        canvas,
        position_x,
        baseline,
        content.position,
        palette.subdued_text,
    );

    if state.draws_own_frame() {
        for (which, rect) in buttons(width) {
            if hovered == Some(which) {
                let fill = if which == BarHit::Close {
                    palette.critical
                } else {
                    palette.hover
                };
                let corner = if which == BarHit::Close && state.has_rounded_corners() {
                    Radii {
                        top_right: 8.0,
                        ..Radii::default()
                    }
                } else {
                    Radii::default()
                };
                canvas.fill_rounded_rect(rect, corner, fill);
            }
            let ink = if hovered == Some(which) && which == BarHit::Close {
                Color::rgb(255, 255, 255)
            } else {
                palette.text
            };
            draw_glyph(canvas, which, rect, state.maximized, ink);
        }
    }
}

fn draw_glyph(canvas: &mut Canvas, which: BarHit, rect: Rect, maximized: bool, ink: Color) {
    let (cx, cy) = (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
    let half = 5.0;
    match which {
        BarHit::Minimize => canvas.stroke_line((cx - half, cy), (cx + half, cy), 1.0, ink),
        BarHit::Maximize => {
            let square = |canvas: &mut Canvas, x: f32, y: f32, side: f32| {
                canvas.stroke_rounded_rect(
                    Rect {
                        x,
                        y,
                        width: side,
                        height: side,
                    },
                    Radii::all(1.0),
                    1.0,
                    ink,
                );
            };
            if maximized {
                square(canvas, cx - half, cy - half + 2.0, 8.0);
                canvas.stroke_line(
                    (cx - half + 2.0, cy - half + 2.0),
                    (cx - half + 2.0, cy - half),
                    1.0,
                    ink,
                );
                canvas.stroke_line(
                    (cx - half + 2.0, cy - half),
                    (cx + half, cy - half),
                    1.0,
                    ink,
                );
                canvas.stroke_line(
                    (cx + half, cy - half),
                    (cx + half, cy + half - 2.0),
                    1.0,
                    ink,
                );
                canvas.stroke_line(
                    (cx + half, cy + half - 2.0),
                    (cx + half - 2.0, cy + half - 2.0),
                    1.0,
                    ink,
                );
            } else {
                square(canvas, cx - half, cy - half, half * 2.0);
            }
        }
        BarHit::Close => {
            canvas.stroke_line((cx - half, cy - half), (cx + half, cy + half), 1.0, ink);
            canvas.stroke_line((cx - half, cy + half), (cx + half, cy - half), 1.0, ink);
        }
        BarHit::Drag => {}
    }
}
