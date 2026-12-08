// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native access to the canonical AureaOS semantic color tokens.
//!
//! The CSS token file remains the single source of truth. This module parses
//! its flat color values for native renderers without duplicating palette data.

use aurea_desktop_api::appearance::{ColorScheme, SemanticColorRole};

const TOKENS: &str = include_str!("../../../aurea-human-interfaces/design-system/tokens/index.css");

/// An 8-bit sRGB color in straight-alpha form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RgbaColor {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub alpha: u8,
}

impl RgbaColor {
    pub const fn new(red: u8, green: u8, blue: u8, alpha: u8) -> Self {
        Self { red, green, blue, alpha }
    }

    pub const fn opaque(red: u8, green: u8, blue: u8) -> Self {
        Self::new(red, green, blue, 255)
    }
}

/// Resolves a semantic role using the canonical Human Interfaces token file.
///
/// Returns `None` for non-color values such as gradients, shadows, blur
/// recipes, dimensions or unknown tokens. Renderers should use their
/// corresponding material/geometry adapter for those values.
pub fn resolve_color(role: SemanticColorRole, scheme: ColorScheme) -> Option<RgbaColor> {
    resolve_color_token(role.token_name(), scheme)
}

/// Resolves a named `--aurea-*` token from the canonical CSS token file.
///
/// Solid hexadecimal and rgb()/rgba() colors are supported, including
/// references to another semantic color token through `var(--aurea-*)`.
/// Complex CSS expressions deliberately return `None` rather than being
/// approximated or silently rendered incorrectly.
pub fn resolve_color_token(token_name: &str, scheme: ColorScheme) -> Option<RgbaColor> {
    if !token_name.starts_with("--aurea-") {
        return None;
    }

    let definitions = parse_color_definitions(TOKENS, scheme);
    resolve_named(token_name, &definitions, 0)
}

fn parse_color_definitions(
    source: &str,
    scheme: ColorScheme,
) -> std::collections::HashMap<String, String> {
    use std::collections::HashMap;

    let mut values = HashMap::new();
    let mut in_dark = false;
    let mut media_depth = 0usize;

    for raw_line in source.lines() {
        let line = raw_line.trim();

        // Media-query overrides depend on runtime accessibility settings and
        // must not leak into the base Light/Dark palette resolver.
        if media_depth > 0 {
            media_depth += line.matches('{').count();
            media_depth = media_depth.saturating_sub(line.matches('}').count());
            continue;
        }
        if line.starts_with("@media") {
            media_depth = line.matches('{').count().max(1);
            continue;
        }

        if line.starts_with(":root[data-theme='dark']") {
            in_dark = true;
            continue;
        }
        if line.starts_with(":root") {
            in_dark = false;
            continue;
        }
        if line.starts_with('}') {
            in_dark = false;
            continue;
        }

        let selected = match scheme {
            ColorScheme::Light => !in_dark,
            ColorScheme::Dark => in_dark,
        };
        if !selected {
            continue;
        }

        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let name = name.trim();
        if !name.starts_with("--aurea-") {
            continue;
        }
        let value = value.trim().trim_end_matches(';').trim();
        if !value.is_empty() {
            values.insert(name.to_owned(), value.to_owned());
        }
    }

    values
}

fn resolve_named(
    name: &str,
    definitions: &std::collections::HashMap<String, String>,
    depth: u8,
) -> Option<RgbaColor> {
    if depth >= 8 {
        return None;
    }

    let value = definitions.get(name)?.trim();
    if let Some(inner) = value.strip_prefix("var(").and_then(|v| v.strip_suffix(')')) {
        let referenced = inner.split(',').next()?.trim();
        return resolve_named(referenced, definitions, depth + 1);
    }

    parse_color(value)
}

fn parse_color(value: &str) -> Option<RgbaColor> {
    if let Some(hex) = value.strip_prefix('#') {
        return parse_hex(hex);
    }

    let (function, body) = value.split_once('(')?;
    let body = body.strip_suffix(')')?;
    let components: Vec<&str> = body.split(',').map(str::trim).collect();

    match function.trim() {
        "rgb" if components.len() == 3 => Some(RgbaColor::opaque(
            parse_channel(components[0])?,
            parse_channel(components[1])?,
            parse_channel(components[2])?,
        )),
        "rgba" if components.len() == 4 => Some(RgbaColor::new(
            parse_channel(components[0])?,
            parse_channel(components[1])?,
            parse_channel(components[2])?,
            parse_alpha(components[3])?,
        )),
        _ => None,
    }
}

fn parse_hex(hex: &str) -> Option<RgbaColor> {
    let pair = |start: usize| u8::from_str_radix(hex.get(start..start + 2)?, 16).ok();

    match hex.len() {
        3 => {
            let digits: Vec<u8> = hex
                .chars()
                .map(|c| c.to_digit(16).map(|v| (v * 17) as u8))
                .collect::<Option<_>>()?;
            Some(RgbaColor::opaque(digits[0], digits[1], digits[2]))
        }
        6 => Some(RgbaColor::opaque(
            pair(0)?,
            pair(2)?,
            pair(4)?,
        )),
        8 => Some(RgbaColor::new(
            pair(0)?,
            pair(2)?,
            pair(4)?,
            pair(6)?,
        )),
        _ => None,
    }
}

fn parse_channel(value: &str) -> Option<u8> {
    let parsed: f32 = value.parse().ok()?;
    if !(0.0..=255.0).contains(&parsed) {
        return None;
    }
    Some(parsed.round() as u8)
}

fn parse_alpha(value: &str) -> Option<u8> {
    let parsed: f32 = value.parse().ok()?;
    if !(0.0..=1.0).contains(&parsed) {
        return None;
    }
    Some((parsed * 255.0).round() as u8)
}
