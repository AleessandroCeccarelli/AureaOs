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
//_DEFINES_
varying vec2 v_coords;
uniform sampler2D tex;
uniform vec2 texel_step;

void main() {
    vec2 axis = vec2(0.0, texel_step.y);
    vec4 color = texture2D(tex, v_coords) * 0.2270270270;
    color += texture2D(tex, v_coords + axis * 1.0) * 0.1945945946;
    color += texture2D(tex, v_coords - axis * 1.0) * 0.1945945946;
    color += texture2D(tex, v_coords + axis * 2.0) * 0.1216216216;
    color += texture2D(tex, v_coords - axis * 2.0) * 0.1216216216;
    color += texture2D(tex, v_coords + axis * 3.0) * 0.0702702703;
    color += texture2D(tex, v_coords - axis * 3.0) * 0.0702702703;
    gl_FragColor = color;
}
"#;

/// Uniform contract required by the vertical blur shader.
pub fn vertical_blur_uniforms() -> [UniformName<'static>; 1] {
    [UniformName::new("texel_step", UniformType::_2f)]
}
