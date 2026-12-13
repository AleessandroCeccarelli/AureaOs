// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Independent color-saturation stage for translucent backdrop materials.

use smithay::backend::renderer::gles::{UniformName, UniformType};

/// Applies saturation after the blur passes, preserving source luminance.
///
/// A value of 1.0 leaves colors unchanged, 0.0 produces grayscale, and values
/// above 1.0 increase chroma. The material policy clamps the runtime range.
pub const SATURATION_FRAGMENT_SHADER: &str = r#"
precision mediump float;
//_DEFINES_
varying vec2 v_coords;
uniform sampler2D tex;
uniform float saturation;

void main() {
    vec4 source = texture2D(tex, v_coords);
    float luminance = dot(source.rgb, vec3(0.2126, 0.7152, 0.0722));
    vec3 adjusted = mix(vec3(luminance), source.rgb, saturation);
    gl_FragColor = vec4(adjusted, source.a);
}
"#;

/// Uniform contract required by the saturation shader.
pub fn saturation_uniforms() -> [UniformName<'static>; 1] {
    [UniformName::new("saturation", UniformType::_1f)]
}
