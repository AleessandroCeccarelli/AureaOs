// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal overlays
// Copyright (C) 2026 Alessandro Ceccarelli

//! Draws the open overlay with theme tokens, the UI font and Fluent symbols.

use super::{
    FindState, Overlay, PaletteState, PreferencesState, RenameState, SHORTCUT_ROWS_SHOWN,
    ShortcutRow, ShortcutsState,
};
use crate::TerminalPalette;
use crate::chrome::{CHROME_HEIGHT, Canvas, ChromeIcon, IconCache, draw_icon, flatten, paint_card};
use crate::font_backend::UiFont;
use crate::labels::text;
use aurea_human_interfaces::localization::TerminalText as T;

const INPUT_HEIGHT: u32 = 52;
const ROW_HEIGHT: u32 = 38;
const MAX_ROWS: usize = 8;
const SEARCH_ICON_PX: u32 = 18;
const TITLE_HEIGHT: u32 = 48;
const FOOTER_HEIGHT: u32 = 36;

struct Ctx<'a> {
    canvas: Canvas<'a>,
    font: &'a mut UiFont,
    icons: &'a mut IconCache,
    palette: TerminalPalette,
}

fn rgb(color: crate::Color) -> (u8, u8, u8) {
    (color.red, color.green, color.blue)
}

/// Draw `overlay` over a finished frame of device `width` x `height` pixels;
/// the card geometry is in logical pixels (`scale` device pixels each).
pub fn paint_overlay(
    bytes: &mut [u8],
    (width, height): (u32, u32),
    scale: u32,
    palette: TerminalPalette,
    overlay: &Overlay,
    font: &mut UiFont,
    icons: &mut IconCache,
) {
    let mut ctx = Ctx {
        canvas: Canvas::new(bytes, width, scale),
        font,
        icons,
        palette,
    };
    let k = scale.max(1);
    let (width, height) = (width / k, height / k);
    match overlay {
        Overlay::None => {}
        Overlay::Palette(state) => palette_card(&mut ctx, state, (width, height)),
        Overlay::Find(state) => find_bar(&mut ctx, state, width),
        Overlay::Preferences(state) => preferences_card(&mut ctx, state, width),
        Overlay::Rename(state) => rename_card(&mut ctx, state, width),
        Overlay::Shortcuts(state) => shortcuts_card(&mut ctx, state, width),
        Overlay::About => about_card(&mut ctx, width),
    }
}

fn card(ctx: &mut Ctx<'_>, rect: (u32, u32, u32, u32)) {
    paint_card(&mut ctx.canvas, rect, ctx.palette);
}

fn text_baseline(ctx: &Ctx<'_>, top: u32, height: u32) -> i32 {
    top as i32 + ((height as f32 - ctx.font.line_height()) / 2.0 + ctx.font.ascent()).round() as i32
}

/// Query text with a caret, or the placeholder when empty.
fn input_line(
    ctx: &mut Ctx<'_>,
    (x, top, height): (u32, u32, u32),
    query: &str,
    placeholder: &str,
) {
    let baseline = text_baseline(ctx, top, height);
    let width = ctx.canvas.width;
    if query.is_empty() {
        let color = rgb(ctx.palette.text_secondary);
        ctx.font.draw(
            ctx.canvas.bytes,
            width,
            (x as f32, baseline),
            placeholder,
            color,
        );
        ctx.canvas
            .fill(x, top + 14, 2, height - 28, ctx.palette.accent);
    } else {
        let color = rgb(ctx.palette.text_primary);
        ctx.font
            .draw(ctx.canvas.bytes, width, (x as f32, baseline), query, color);
        let caret = x + ctx.font.measure(query) as u32 + 1;
        ctx.canvas
            .fill(caret, top + 14, 2, height - 28, ctx.palette.accent);
    }
}

fn palette_card(ctx: &mut Ctx<'_>, state: &PaletteState, (width, _height): (u32, u32)) {
    let entries = state.entries();
    let shown = entries.len().min(MAX_ROWS);
    let card_w = 560.min(width.saturating_sub(32));
    let card_h = INPUT_HEIGHT + 1 + shown.max(1) as u32 * ROW_HEIGHT + 12;
    let (x, y) = ((width - card_w) / 2, CHROME_HEIGHT + 20);
    card(ctx, (x, y, card_w, card_h));

    draw_icon(
        &mut ctx.canvas,
        ctx.icons,
        ChromeIcon::Search,
        SEARCH_ICON_PX,
        (x + 18, y + (INPUT_HEIGHT - SEARCH_ICON_PX) / 2),
        ctx.palette.text_secondary,
    );
    input_line(
        ctx,
        (x + 48, y, INPUT_HEIGHT),
        state.query(),
        text(T::TypeCommand),
    );
    let divider = flatten(ctx.palette.border, ctx.palette.tab_active);
    ctx.canvas
        .fill(x + 1, y + INPUT_HEIGHT, card_w - 2, 1, divider);

    if entries.is_empty() {
        let baseline = text_baseline(ctx, y + INPUT_HEIGHT + 1, ROW_HEIGHT);
        let color = rgb(ctx.palette.text_secondary);
        let width = ctx.canvas.width;
        ctx.font.draw(
            ctx.canvas.bytes,
            width,
            ((x + 20) as f32, baseline),
            text(T::NoMatchingCommand),
            color,
        );
        return;
    }
    // Keep the selected row visible in long lists.
    let first = state.selected().saturating_sub(shown - 1);
    for (slot, entry) in entries.iter().skip(first).take(shown).enumerate() {
        let top = y + INPUT_HEIGHT + 1 + 6 + slot as u32 * ROW_HEIGHT;
        let selected = first + slot == state.selected();
        if selected {
            ctx.canvas.fill_rounded(
                (x + 8, top, card_w - 16, ROW_HEIGHT - 2),
                crate::theme::control_radius_px(),
                flatten(ctx.palette.control_hover, ctx.palette.tab_active),
                255,
            );
            ctx.canvas.fill_rounded(
                (x + 8, top + 8, 3, ROW_HEIGHT - 18),
                2,
                ctx.palette.accent,
                255,
            );
        }
        let baseline = text_baseline(ctx, top, ROW_HEIGHT - 2);
        let width = ctx.canvas.width;
        let primary = rgb(ctx.palette.text_primary);
        ctx.font.draw(
            ctx.canvas.bytes,
            width,
            ((x + 24) as f32, baseline),
            entry.label,
            primary,
        );
        let secondary = rgb(ctx.palette.text_secondary);
        let group_x = (x + card_w - 24) as f32 - ctx.font.measure(entry.group);
        ctx.font.draw(
            ctx.canvas.bytes,
            width,
            (group_x, baseline),
            entry.group,
            secondary,
        );
    }
}

fn find_bar(ctx: &mut Ctx<'_>, state: &FindState, width: u32) {
    let bar_w = 480.min(width.saturating_sub(32));
    let bar_h = 46;
    let (x, y) = (width.saturating_sub(bar_w + 24), CHROME_HEIGHT + 14);
    card(ctx, (x, y, bar_w, bar_h));
    draw_icon(
        &mut ctx.canvas,
        ctx.icons,
        ChromeIcon::Search,
        SEARCH_ICON_PX,
        (x + 14, y + (bar_h - SEARCH_ICON_PX) / 2),
        ctx.palette.text_secondary,
    );
    input_line(
        ctx,
        (x + 42, y, bar_h),
        state.query(),
        text(T::FindInOutput),
    );
    let counter = state.counter();
    let mut chips_right = x + bar_w - 16;
    if !counter.is_empty() {
        let baseline = text_baseline(ctx, y, bar_h);
        let color = if state.is_invalid_pattern() {
            rgb(ctx.palette.critical)
        } else {
            rgb(ctx.palette.text_secondary)
        };
        let counter_w = ctx.font.measure(&counter);
        let right = (x + bar_w - 16) as f32 - counter_w;
        let width = ctx.canvas.width;
        ctx.font
            .draw(ctx.canvas.bytes, width, (right, baseline), &counter, color);
        chips_right = right as u32 - 14;
    }
    let options = state.options();
    // Right to left so the order on screen is Aa, ab, .*.
    for (label, active) in [
        (".*", options.regex),
        ("ab", options.whole_word),
        ("Aa", options.case_sensitive),
    ] {
        chips_right = option_chip(ctx, (chips_right, y, bar_h), label, active);
    }
}

/// One toggle of the find bar; returns the left edge of the next chip.
fn option_chip(
    ctx: &mut Ctx<'_>,
    (right, top, bar_h): (u32, u32, u32),
    label: &str,
    active: bool,
) -> u32 {
    let chip_w = ctx.font.measure(label).ceil() as u32 + 14;
    let (chip_h, left) = (26, right.saturating_sub(chip_w));
    let chip_top = top + (bar_h - chip_h) / 2;
    if active {
        ctx.canvas.fill_rounded(
            (left, chip_top, chip_w, chip_h),
            crate::theme::control_radius_px(),
            ctx.palette.accent,
            90,
        );
    }
    let baseline = text_baseline(ctx, chip_top, chip_h);
    let color = if active {
        rgb(ctx.palette.text_primary)
    } else {
        rgb(ctx.palette.text_secondary)
    };
    let width = ctx.canvas.width;
    ctx.font.draw(
        ctx.canvas.bytes,
        width,
        ((left + 7) as f32, baseline),
        label,
        color,
    );
    left.saturating_sub(6)
}

fn preferences_card(ctx: &mut Ctx<'_>, state: &PreferencesState, width: u32) {
    let lines = state.lines();
    let card_w = 520.min(width.saturating_sub(32));
    let card_h = TITLE_HEIGHT + 1 + lines.len() as u32 * ROW_HEIGHT + 12 + FOOTER_HEIGHT;
    let (x, y) = ((width.saturating_sub(card_w)) / 2, CHROME_HEIGHT + 20);
    card(ctx, (x, y, card_w, card_h));
    let screen_width = ctx.canvas.width;
    let primary = rgb(ctx.palette.text_primary);
    let secondary = rgb(ctx.palette.text_secondary);
    let baseline = text_baseline(ctx, y, TITLE_HEIGHT);
    ctx.font.draw(
        ctx.canvas.bytes,
        screen_width,
        ((x + 24) as f32, baseline),
        text(T::Preferences),
        primary,
    );
    let divider = flatten(ctx.palette.border, ctx.palette.tab_active);
    ctx.canvas
        .fill(x + 1, y + TITLE_HEIGHT, card_w - 2, 1, divider);
    for (index, (label, value)) in lines.iter().enumerate() {
        let top = y + TITLE_HEIGHT + 1 + 6 + index as u32 * ROW_HEIGHT;
        if index == state.selected() {
            ctx.canvas.fill_rounded(
                (x + 8, top, card_w - 16, ROW_HEIGHT - 2),
                crate::theme::control_radius_px(),
                flatten(ctx.palette.control_hover, ctx.palette.tab_active),
                255,
            );
            ctx.canvas.fill_rounded(
                (x + 8, top + 8, 3, ROW_HEIGHT - 18),
                2,
                ctx.palette.accent,
                255,
            );
        }
        let baseline = text_baseline(ctx, top, ROW_HEIGHT - 2);
        ctx.font.draw(
            ctx.canvas.bytes,
            screen_width,
            ((x + 24) as f32, baseline),
            label,
            primary,
        );
        let right = (x + card_w - 24) as f32 - ctx.font.measure(value);
        ctx.font.draw(
            ctx.canvas.bytes,
            screen_width,
            (right, baseline),
            value,
            secondary,
        );
    }
    let footer_top = y + card_h - FOOTER_HEIGHT;
    ctx.canvas.fill(x + 1, footer_top, card_w - 2, 1, divider);
    let baseline = text_baseline(ctx, footer_top, FOOTER_HEIGHT);
    ctx.font.draw(
        ctx.canvas.bytes,
        screen_width,
        ((x + 24) as f32, baseline),
        text(T::PreferencesHint),
        secondary,
    );
}

fn rename_card(ctx: &mut Ctx<'_>, state: &RenameState, width: u32) {
    let card_w = 480.min(width.saturating_sub(32));
    let (x, y) = ((width.saturating_sub(card_w)) / 2, CHROME_HEIGHT + 20);
    let card_h = TITLE_HEIGHT + 1 + INPUT_HEIGHT + FOOTER_HEIGHT;
    card(ctx, (x, y, card_w, card_h));
    let screen_width = ctx.canvas.width;
    let baseline = text_baseline(ctx, y, TITLE_HEIGHT);
    let primary = rgb(ctx.palette.text_primary);
    ctx.font.draw(
        ctx.canvas.bytes,
        screen_width,
        ((x + 24) as f32, baseline),
        text(T::RenameTab),
        primary,
    );
    let divider = flatten(ctx.palette.border, ctx.palette.tab_active);
    ctx.canvas
        .fill(x + 1, y + TITLE_HEIGHT, card_w - 2, 1, divider);
    input_line(
        ctx,
        (x + 24, y + TITLE_HEIGHT + 1, INPUT_HEIGHT),
        state.text(),
        text(T::RenameTabPrompt),
    );
    close_footer(ctx, (x, y + card_h - FOOTER_HEIGHT, card_w), divider);
}

fn shortcuts_card(ctx: &mut Ctx<'_>, state: &ShortcutsState, width: u32) {
    let rows: &[ShortcutRow] = state.rows();
    let shown = SHORTCUT_ROWS_SHOWN.min(rows.len());
    let card_w = 560.min(width.saturating_sub(32));
    let card_h = TITLE_HEIGHT + 1 + shown as u32 * ROW_HEIGHT + 12 + FOOTER_HEIGHT;
    let (x, y) = ((width.saturating_sub(card_w)) / 2, CHROME_HEIGHT + 20);
    card(ctx, (x, y, card_w, card_h));
    let screen_width = ctx.canvas.width;
    let primary = rgb(ctx.palette.text_primary);
    let secondary = rgb(ctx.palette.text_secondary);
    let baseline = text_baseline(ctx, y, TITLE_HEIGHT);
    ctx.font.draw(
        ctx.canvas.bytes,
        screen_width,
        ((x + 24) as f32, baseline),
        text(T::ShowShortcuts),
        primary,
    );
    let divider = flatten(ctx.palette.border, ctx.palette.tab_active);
    ctx.canvas
        .fill(x + 1, y + TITLE_HEIGHT, card_w - 2, 1, divider);
    for (slot, row) in rows.iter().skip(state.first()).take(shown).enumerate() {
        let top = y + TITLE_HEIGHT + 1 + 6 + slot as u32 * ROW_HEIGHT;
        let baseline = text_baseline(ctx, top, ROW_HEIGHT - 2);
        ctx.font.draw(
            ctx.canvas.bytes,
            screen_width,
            ((x + 24) as f32, baseline),
            row.label,
            primary,
        );
        let right = (x + card_w - 24) as f32 - ctx.font.measure(&row.chord);
        ctx.font.draw(
            ctx.canvas.bytes,
            screen_width,
            (right, baseline),
            &row.chord,
            secondary,
        );
    }
    close_footer(ctx, (x, y + card_h - FOOTER_HEIGHT, card_w), divider);
}

fn about_card(ctx: &mut Ctx<'_>, width: u32) {
    let card_w = 440.min(width.saturating_sub(32));
    let card_h = 200;
    let (x, y) = ((width.saturating_sub(card_w)) / 2, CHROME_HEIGHT + 20);
    card(ctx, (x, y, card_w, card_h));
    let screen_width = ctx.canvas.width;
    let primary = rgb(ctx.palette.text_primary);
    let secondary = rgb(ctx.palette.text_secondary);
    let version = format!("Aurea Terminal {}", env!("CARGO_PKG_VERSION"));
    for (index, (line, color)) in [
        (version.as_str(), primary),
        (text(T::AboutDescription), secondary),
        ("GPL-3.0-or-later", secondary),
        ("\u{a9} 2026 Alessandro Ceccarelli", secondary),
    ]
    .into_iter()
    .enumerate()
    {
        let baseline = text_baseline(ctx, y + 16 + index as u32 * 34, 34);
        ctx.font.draw(
            ctx.canvas.bytes,
            screen_width,
            ((x + 24) as f32, baseline),
            line,
            color,
        );
    }
    let divider = flatten(ctx.palette.border, ctx.palette.tab_active);
    close_footer(ctx, (x, y + card_h - FOOTER_HEIGHT, card_w), divider);
}

fn close_footer(ctx: &mut Ctx<'_>, (x, top, card_w): (u32, u32, u32), divider: crate::Color) {
    ctx.canvas.fill(x + 1, top, card_w - 2, 1, divider);
    let baseline = text_baseline(ctx, top, FOOTER_HEIGHT);
    let width = ctx.canvas.width;
    let color = rgb(ctx.palette.text_secondary);
    ctx.font.draw(
        ctx.canvas.bytes,
        width,
        ((x + 24) as f32, baseline),
        text(T::CloseHint),
        color,
    );
}

#[cfg(test)]
#[path = "../../tests/unit/overlay_paint_tests.rs"]
mod tests;
