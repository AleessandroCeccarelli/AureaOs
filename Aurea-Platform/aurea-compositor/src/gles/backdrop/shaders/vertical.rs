// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Vertical half of the separable Gaussian backdrop blur.

use smithay::backend::renderer::gles::{UniformName, UniformType};

/// Five-tap symmetric Gaussian approximation along the Y axis.
///
/// This pass consumes the horizontal result, not the original backdrop.
/// `texel_step` is the inverse source texture size in physical pixels.
pub const VERTICAL_BLUR_FRAGMENT_SHADER: &str = r#"
precision mediump float;
//_DEFINES
varying vec2 v_coords;
uniform sampler2D tex;
uniform vec2 texel_step;
uniform float saturation;
uniform vec4 tint;
uniform float opacity;
uniform vec4 panel_rect;
uniform float corner_radius;
uniform vec2 output_aspect;
uniform float mask_edge_softness;

float rounded_rect_distance(vec2 point, vec2 half_size, float radius) {
    vec2 q = abs(point) - half_size + vec2(radius);
    return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - radius;
}

void main() {
    vec2 axis = vec2(0.0, texel_step.y);
    vec4 color = texture2D(tex, v_coords) * 0.2270270270;
    color += texture2D(tex, v_coords + axis * 1.0) * 0.1945945946;
    color += texture2D(tex, v_coords - axis * 1.0) * 0.1945945946;
    color += texture2D(tex, v_coords + axis * 2.0) * 0.1216216216;
    color += texture2D(tex, v_coords - axis * 2.0) * 0.1216216216;
    color += texture2D(tex, v_coords + axis * 3.0) * 0.0702702703;
    color += texture2D(tex, v_coords - axis * 3.0) * 0.0702702703;
    float luminance = dot(color.rgb, vec3(0.2126, 0.7152, 0.0722));
    vec3 adjusted = mix(vec3(luminance), color.rgb, saturation);
    vec3 tinted = mix(adjusted, tint.rgb, 0.22 * tint.a);
    vec2 panel_center = panel_rect.xy + panel_rect.zw * 0.5;
    vec2 half_size = panel_rect.zw * 0.5;
    vec2 aspect_coords = v_coords * output_aspect;
    float distance_to_edge = rounded_rect_distance(aspect_coords - panel_center, half_size, corner_radius);
    float mask = 1.0 - smoothstep(-mask_edge_softness, mask_edge_softness, distance_to_edge);
    gl_FragColor = vec4(tinted, opacity * mask);
}
"#;

/// Uniform contract required by the vertical blur shader.
pub fn vertical_blur_uniforms() -> [UniformName<'static>; 8] {
    [
        UniformName::new("texel_step", UniformType::_2f),
        UniformName::new("saturation", UniformType::_1f),
        UniformName::new("tint", UniformType::_4f),
        UniformName::new("opacity", UniformType::_1f),
        UniformName::new("panel_rect", UniformType::_4f),
        UniformName::new("corner_radius", UniformType::_1f),
        UniformName::new("output_aspect", UniformType::_2f),
        UniformName::new("mask_edge_softness", UniformType::_1f),
    ]
}
