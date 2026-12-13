// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Horizontal half of the separable Gaussian backdrop blur.

use smithay::backend::renderer::gles::{UniformName, UniformType};

/// Five-tap symmetric Gaussian approximation along the X axis.
///
/// `texel_step` is the inverse source texture size in physical pixels.
/// Keep this pass independent from the vertical pass so render scheduling can
/// reuse intermediate targets and avoid work outside the affected region.
pub const HORIZONTAL_BLUR_FRAGMENT_SHADER: &str = r#"
precision mediump float;
//_DEFINES_
varying vec2 v_coords;
uniform sampler2D tex;
uniform vec2 texel_step;

void main() {
    vec2 axis = vec2(texel_step.x, 0.0);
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

/// Uniform contract required by the horizontal blur shader.
pub fn horizontal_blur_uniforms() -> [UniformName<'static>; 1] {
    [UniformName::new("texel_step", UniformType::_2f)]
}
