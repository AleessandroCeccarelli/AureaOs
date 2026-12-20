// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pure geometry and hit testing for notification toasts.
//!
//! Toasts stack down the right edge of the output, newest at the top, like
//! the macOS notification stack. Artwork and pointer input derive from the
//! same rectangles so what is drawn is what is clickable.

use crate::desktop::DockPresentationRect;

pub const CARD_WIDTH: f32 = 360.0;
pub const EDGE_MARGIN: f32 = 16.0;
pub const TOP_MARGIN: f32 = 16.0;
pub const CARD_GAP: f32 = 10.0;
pub const CARD_HEIGHT: f32 = 84.0;
pub const CARD_HEIGHT_WITH_ACTIONS: f32 = 128.0;
pub const CLOSE_SIZE: f32 = 24.0;
pub const CLOSE_INSET: f32 = 10.0;
pub const ACTION_HEIGHT: f32 = 30.0;
pub const ACTION_INSET: f32 = 14.0;
pub const ACTION_GAP: f32 = 8.0;
/// Actions drawn per card; a notification may carry up to four.
pub const MAX_VISIBLE_ACTIONS: usize = 2;
pub const CLEAR_ALL_WIDTH: f32 = 132.0;
pub const CLEAR_ALL_HEIGHT: f32 = 32.0;
/// Cards drawn at once.
pub const MAX_VISIBLE_CARDS: usize = 5;
/// "Clear all" appears from this many visible cards.
pub const CLEAR_ALL_MIN_CARDS: usize = 2;

/// What a pointer position hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastHit {
    Close(usize),
    Action(usize, usize),
    ClearAll,
    Card(usize),
}

/// Rectangles of one card.
#[derive(Debug, Clone, PartialEq)]
pub struct CardLayout {
    pub card: DockPresentationRect,
    pub close: DockPresentationRect,
    pub actions: Vec<DockPresentationRect>,
}

/// Rectangles of the whole stack.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StackLayout {
    pub cards: Vec<CardLayout>,
    pub clear_all: Option<DockPresentationRect>,
}

/// Lays out one card per entry of `action_counts` (how many actions each
/// notification offers), newest first, for an output of `output_size`
/// logical pixels. Cards that would not fit vertically are left out.
pub fn stack_layout(output_size: (f32, f32), action_counts: &[usize]) -> StackLayout {
    let (width, height) = output_size;
    if !width.is_finite() || !height.is_finite() || width < CARD_WIDTH + 2.0 * EDGE_MARGIN {
        return StackLayout::default();
    }
    let x = width - EDGE_MARGIN - CARD_WIDTH;
    let reserve_for_clear = CLEAR_ALL_HEIGHT + CARD_GAP;
    let mut y = TOP_MARGIN;
    let mut cards = Vec::new();
    for &action_count in action_counts.iter().take(MAX_VISIBLE_CARDS) {
        let card_height = if action_count > 0 {
            CARD_HEIGHT_WITH_ACTIONS
        } else {
            CARD_HEIGHT
        };
        if y + card_height + reserve_for_clear > height {
            break;
        }
        let card = DockPresentationRect {
            x,
            y,
            width: CARD_WIDTH,
            height: card_height,
        };
        cards.push(CardLayout {
            card,
            close: close_rect(card),
            actions: action_rects(card, action_count),
        });
        y += card_height + CARD_GAP;
    }
    let clear_all = (cards.len() >= CLEAR_ALL_MIN_CARDS).then_some(DockPresentationRect {
        x: x + CARD_WIDTH - CLEAR_ALL_WIDTH,
        y,
        width: CLEAR_ALL_WIDTH,
        height: CLEAR_ALL_HEIGHT,
    });
    StackLayout { cards, clear_all }
}

fn close_rect(card: DockPresentationRect) -> DockPresentationRect {
    DockPresentationRect {
        x: card.x + card.width - CLOSE_INSET - CLOSE_SIZE,
        y: card.y + CLOSE_INSET,
        width: CLOSE_SIZE,
        height: CLOSE_SIZE,
    }
}

fn action_rects(card: DockPresentationRect, action_count: usize) -> Vec<DockPresentationRect> {
    let shown = action_count.min(MAX_VISIBLE_ACTIONS);
    if shown == 0 {
        return Vec::new();
    }
    let total = card.width - 2.0 * ACTION_INSET;
    let each = (total - ACTION_GAP * (shown as f32 - 1.0)) / shown as f32;
    (0..shown)
        .map(|index| DockPresentationRect {
            x: card.x + ACTION_INSET + index as f32 * (each + ACTION_GAP),
            y: card.y + card.height - ACTION_INSET - ACTION_HEIGHT,
            width: each,
            height: ACTION_HEIGHT,
        })
        .collect()
}

/// Hit-tests `point`; `None` means the pointer is not over the stack.
pub fn hit_test(layout: &StackLayout, point: (f32, f32)) -> Option<ToastHit> {
    if layout.clear_all.is_some_and(|rect| rect.contains(point)) {
        return Some(ToastHit::ClearAll);
    }
    for (index, card) in layout.cards.iter().enumerate() {
        if !card.card.contains(point) {
            continue;
        }
        if card.close.contains(point) {
            return Some(ToastHit::Close(index));
        }
        if let Some(action) = card.actions.iter().position(|rect| rect.contains(point)) {
            return Some(ToastHit::Action(index, action));
        }
        return Some(ToastHit::Card(index));
    }
    None
}
