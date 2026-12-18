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
    gl_FragColor = vec4(tinted, opacity);
}
"#;

/// Uniform contract required by the vertical blur shader.
pub fn vertical_blur_uniforms() -> [UniformName<'static>; 4] {
    [
        UniformName::new("texel_step", UniformType::_2f),
        UniformName::new("saturation", UniformType::_1f),
        UniformName::new("tint", UniformType::_4f),
        UniformName::new("opacity", UniformType::_1f),
    ]
}
