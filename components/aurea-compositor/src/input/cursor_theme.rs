// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Maps Smithay/W3C pointer names to AureaOS cursor-theme assets.
//!
//! This module deliberately contains no filesystem or renderer code. It keeps
//! protocol-name compatibility separate from theme loading and GPU resources.

/// Returns the canonical AureaOS asset name for a Smithay cursor icon name.
///
/// Unknown names use the default arrow. Multiple protocol and Xcursor aliases
/// intentionally resolve to the same artwork where their meaning is equivalent.
pub fn asset_name_for_icon(icon_name: &str) -> &'static str {
    match icon_name {
        "default" | "arrow" | "left_ptr" | "top_left_arrow" => "default",
        "pointer" | "hand2" | "hand1" | "pointing_hand" => "pointer",
        "text" | "ibeam" | "xterm" => "text",
        "vertical-text" | "vertical_text" => "vertical-text",
        "crosshair" | "cross" => "crosshair",
        "help" | "question_arrow" | "whats_this" => "help",
        "wait" | "watch" | "busy" => "busy",
        "progress" | "left_ptr_watch" => "left_ptr_watch",
        "not-allowed" | "forbidden" | "no-drop" => "not-allowed",
        "copy" => "copy",
        "alias" => "alias",
        "grab" | "openhand" => "grab",
        "grabbing" | "closedhand" => "grabbing",
        "move" | "fleur" | "size_all" => "move",
        "all-scroll" | "all_scroll" => "all-scroll",
        "ew-resize" | "col-resize" | "size_hor" | "sb_h_double_arrow" => "ew-resize",
        "ns-resize" | "row-resize" | "size_ver" | "sb_v_double_arrow" => "ns-resize",
        "nesw-resize" | "resize-nesw" | "size_bdiag" | "fd_double_arrow" => "resize-nesw",
        "nwse-resize" | "resize-nwse" | "size_fdiag" | "bd_double_arrow" => "resize-nwse",
        "pencil" | "pen" => "pencil",
        "up-arrow" | "up_arrow" | "alternate" => "up-arrow",
        "pin" => "pin",
        "person" => "person",
        "zoom-in" | "zoom_in" => "zoom-in",
        "zoom-out" | "zoom_out" => "zoom-out",
        "context-menu" | "context_menu" => "context-menu",
        "dnd-copy" => "copy",
        "dnd-link" => "alias",
        "dnd-no-drop" => "not-allowed",
        _ => "default",
    }
}

