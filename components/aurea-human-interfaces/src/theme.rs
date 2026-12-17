// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native access to the canonical AureaOS semantic color tokens.
//!
//! The CSS token file remains the single source of truth. This module parses
//! its flat color values for native renderers without duplicating palette data.

pub use aurea_desktop_api::appearance::MotionStyle;
use aurea_desktop_api::appearance::{ColorScheme, MotionRole, SemanticColorRole};

const TOKENS: &str = include_str!("../../../Aurea-Design/design-system/tokens/index.css");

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
        Self {
            red,
            green,
            blue,
            alpha,
        }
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
        6 => Some(RgbaColor::opaque(pair(0)?, pair(2)?, pair(4)?)),
        8 => Some(RgbaColor::new(pair(0)?, pair(2)?, pair(4)?, pair(6)?)),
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

/// Resolves a shared motion intent for the active scheme.
///
/// Reduced-motion preference is authoritative: transitions become immediate
/// while the requested final state and interaction semantics remain unchanged.
pub fn resolve_motion(
    role: MotionRole,
    scheme: ColorScheme,
    reduced_motion: bool,
) -> Option<MotionStyle> {
    let (duration_token, easing_token) = role.token_names();
    let duration = if reduced_motion {
        0
    } else {
        parse_milliseconds(&token_value(duration_token, scheme)?)?
    };
    let easing = parse_cubic_bezier(&token_value(easing_token, scheme)?)?;
    Some(MotionStyle {
        duration_ms: duration,
        easing,
    })
}

fn parse_milliseconds(value: &str) -> Option<u16> {
    let number = value
        .trim()
        .strip_suffix("ms")?
        .trim()
        .parse::<f32>()
        .ok()?;
    if !number.is_finite() || !(0.0..=u16::MAX as f32).contains(&number) {
        return None;
    }
    Some(number.round() as u16)
}

fn parse_cubic_bezier(value: &str) -> Option<[f32; 4]> {
    let inner = value
        .trim()
        .strip_prefix("cubic-bezier(")?
        .strip_suffix(')')?;
    let values: Vec<f32> = inner
        .split(',')
        .map(|part| part.trim().parse::<f32>().ok())
        .collect::<Option<_>>()?;
    let points: [f32; 4] = values.try_into().ok()?;
    if points.iter().any(|point| !point.is_finite())
        || !(0.0..=1.0).contains(&points[0])
        || !(0.0..=1.0).contains(&points[2])
    {
        return None;
    }
    Some(points)
}

/// Semantic elevation levels shared by windows, panels and transient surfaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElevationRole {
    /// Subtle lift for ordinary floating windows and cards.
    Soft,
    /// Floating Dock elevation with a broad, restrained ambient shadow.
    Dock,
    /// Strong lift for dialogs, menus and foreground overlays.
    Strong,
    /// Snap-layout surface elevation.
    SnapBar,
    /// Notification elevation.
    Notification,
}

/// A parsed CSS box-shadow value in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowStyle {
    pub offset_x: f32,
    pub offset_y: f32,
    pub blur_radius: f32,
    pub spread_radius: f32,
    pub color: RgbaColor,
}

/// Resolves a semantic shadow for the active color scheme.
pub fn resolve_shadow(role: ElevationRole, scheme: ColorScheme) -> Option<ShadowStyle> {
    let token = match role {
        ElevationRole::Soft => "--aurea-shadow-soft",
        ElevationRole::Dock => "--aurea-shadow-dock",
        ElevationRole::Strong => "--aurea-shadow-strong",
        ElevationRole::SnapBar => "--aurea-snap-bar-shadow",
        ElevationRole::Notification => "--aurea-notification-shadow",
    };
    let value = token_value(token, scheme)?;
    parse_shadow(&value)
}

/// Shared semantic corner radii.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RadiusRole {
    Window,
    Panel,
    Dock,
    Control,
    Notification,
}

/// Resolves a canonical corner radius in logical pixels.
pub fn resolve_radius(role: RadiusRole) -> Option<f32> {
    let token = match role {
        RadiusRole::Window => "--aurea-window-radius",
        RadiusRole::Panel => "--aurea-panel-radius",
        RadiusRole::Dock => "--aurea-dock-radius",
        RadiusRole::Control => "--aurea-control-radius",
        RadiusRole::Notification => "--aurea-notification-radius",
    };
    parse_px(&token_value(token, ColorScheme::Light)?)
}

/// Materials used by shared desktop surfaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaterialRole {
    /// Broad, calm window surface inspired by Windows Mica.
    WindowMica,
    /// Lighter secondary Mica surface for navigation and supporting panes.
    WindowMicaAlt,
    /// Floating translucent surface inspired by Windows Acrylic.
    FloatingAcrylic,
    /// Dimming overlay for blocking modal interactions, inspired by Smoke.
    Smoke,
    Dock,
    Notification,
    SnapBar,
}

/// Renderer-independent description of a surface material.
///
/// Blur and saturation are hints: a renderer may implement them using its
/// compositor capabilities. When reduced transparency is active, callers
/// should use the opaque fallback returned by `opaque_fallback`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaterialStyle {
    pub fill: Option<RgbaColor>,
    pub border: Option<RgbaColor>,
    pub highlight: Option<RgbaColor>,
    pub shadow: Option<ShadowStyle>,
    pub backdrop_blur_px: Option<f32>,
    pub saturation_percent: Option<f32>,
    pub radius_px: Option<f32>,
    pub opaque_fallback: Option<RgbaColor>,
}

/// Resolves a shared material recipe for the requested theme.
///
/// Complex fills such as gradients intentionally remain the renderer's
/// responsibility; this recipe exposes the solid layers and effect hints.
pub fn resolve_material(role: MaterialRole, scheme: ColorScheme) -> Option<MaterialStyle> {
    let (fill_token, border_token, highlight_token, backdrop_token, shadow, radius, fallback) =
        match role {
            MaterialRole::WindowMica => (
                "--aurea-surface-panel",
                "--aurea-border-subtle",
                "--aurea-glass-highlight",
                "--aurea-glass-backdrop",
                Some(ElevationRole::Soft),
                Some(RadiusRole::Window),
                "--aurea-surface-window",
            ),
            MaterialRole::WindowMicaAlt => (
                "--aurea-surface-elevated",
                "--aurea-border-subtle",
                "--aurea-glass-highlight",
                "--aurea-glass-backdrop",
                Some(ElevationRole::Soft),
                Some(RadiusRole::Panel),
                "--aurea-surface-window",
            ),
            MaterialRole::FloatingAcrylic => (
                "--aurea-glass-fill",
                "--aurea-glass-border",
                "--aurea-glass-highlight",
                "--aurea-glass-backdrop",
                Some(ElevationRole::Strong),
                Some(RadiusRole::Panel),
                "--aurea-surface-window",
            ),
            MaterialRole::Dock => (
                "--aurea-dock-bg",
                "--aurea-dock-border",
                "--aurea-dock-highlight",
                "--aurea-dock-backdrop",
                Some(ElevationRole::Dock),
                Some(RadiusRole::Dock),
                "--aurea-surface-window",
            ),
            MaterialRole::Notification => (
                "--aurea-notification-bg",
                "--aurea-notification-border",
                "--aurea-notification-highlight",
                "--aurea-notification-backdrop",
                Some(ElevationRole::Notification),
                Some(RadiusRole::Notification),
                "--aurea-surface-window",
            ),
            MaterialRole::Smoke => (
                "--aurea-smoke-fill",
                "--aurea-smoke-border",
                "--aurea-smoke-highlight",
                "--aurea-smoke-backdrop",
                Some(ElevationRole::Strong),
                Some(RadiusRole::Panel),
                "--aurea-surface-window",
            ),
            MaterialRole::SnapBar => (
                "--aurea-snap-bar-bg",
                "--aurea-snap-bar-border",
                "--aurea-snap-preview-hover",
                "--aurea-notification-backdrop",
                Some(ElevationRole::SnapBar),
                Some(RadiusRole::Panel),
                "--aurea-surface-elevated",
            ),
        };

    let fill = resolve_color_token(fill_token, scheme);
    let border = resolve_color_token(border_token, scheme);
    let highlight = resolve_color_token(highlight_token, scheme);
    let (backdrop_blur_px, saturation_percent) =
        parse_backdrop(&token_value(backdrop_token, scheme).unwrap_or_default());

    Some(MaterialStyle {
        fill,
        border,
        highlight,
        shadow: shadow.and_then(|value| resolve_shadow(value, scheme)),
        backdrop_blur_px,
        saturation_percent,
        radius_px: radius.and_then(resolve_radius),
        opaque_fallback: resolve_color_token(fallback, scheme),
    })
}

fn token_value(token: &str, scheme: ColorScheme) -> Option<String> {
    if !token.starts_with("--aurea-") {
        return None;
    }
    let definitions = parse_color_definitions(TOKENS, scheme);
    let mut value = definitions.get(token)?.clone();
    for _ in 0..8 {
        let Some(inner) = value.strip_prefix("var(").and_then(|v| v.strip_suffix(')')) else {
            return Some(value);
        };
        let reference = inner.split(',').next()?.trim();
        value = definitions.get(reference)?.clone();
    }
    None
}

fn parse_px(value: &str) -> Option<f32> {
    let value = value.trim();
    if let Some(number) = value.strip_suffix("px") {
        return number.trim().parse().ok();
    }
    // CSS allows a unitless `0` wherever a length is expected.
    (value.parse::<f32>().ok()? == 0.0).then_some(0.0)
}

fn parse_shadow(value: &str) -> Option<ShadowStyle> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut start = None;
    for (index, ch) in value.char_indices() {
        if ch == '(' {
            if depth == 0 && start.is_none() {
                start = Some(index);
            }
            depth += 1;
        } else if ch == ')' {
            depth -= 1;
            if depth == 0 {
                let begin = start.take()?;
                parts.push(value[begin..=index].to_owned());
            }
        } else if ch.is_whitespace() && depth == 0 {
            if let Some(begin) = start.take() {
                parts.push(value[begin..index].to_owned());
            }
        } else if start.is_none() {
            start = Some(index);
        }
    }
    if let Some(begin) = start {
        parts.push(value[begin..].trim().to_owned());
    }

    let dimensions: Vec<f32> = parts.iter().filter_map(|part| parse_px(part)).collect();
    let color = parts
        .iter()
        .find_map(|part| parse_color(part))
        .or_else(|| {
            // The final token can be an rgba() expression already retained
            // by the parenthesis-aware splitter.
            parts.last().and_then(|part| parse_color(part))
        })?;

    if dimensions.len() < 2 {
        return None;
    }
    Some(ShadowStyle {
        offset_x: dimensions[0],
        offset_y: dimensions[1],
        blur_radius: *dimensions.get(2).unwrap_or(&0.0),
        spread_radius: *dimensions.get(3).unwrap_or(&0.0),
        color,
    })
}

fn parse_backdrop(value: &str) -> (Option<f32>, Option<f32>) {
    let mut blur = None;
    let mut saturation = None;
    for part in value.split_whitespace() {
        if let Some(inner) = part.strip_prefix("blur(").and_then(|v| v.strip_suffix(')')) {
            blur = parse_px(inner);
        } else if let Some(inner) = part
            .strip_prefix("saturate(")
            .and_then(|v| v.strip_suffix("%)"))
        {
            saturation = inner.parse().ok();
        }
    }
    (blur, saturation)
}

#[cfg(test)]
#[path = "../tests/unit/theme.rs"]
mod tests;
