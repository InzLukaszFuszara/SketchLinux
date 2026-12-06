// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Composites the weighted blended transparency of the X-ray mode (see `fs_oit` in
// `scene.wgsl`) over the opaque image: average colour accum.rgb / accum.a, coverage
// 1 − revealage, blended with SRC_ALPHA, ONE_MINUS_SRC_ALPHA.

@group(0) @binding(0) var accum_t: texture_2d<f32>;
@group(0) @binding(1) var reveal_t: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4<f32>(x * 2.0 - 1.0, y * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let c = vec2<i32>(p.xy);
    let reveal = textureLoad(reveal_t, c, 0).r;
    if (reveal >= 0.999) {
        discard;
    }
    let accum = textureLoad(accum_t, c, 0);
    let average = accum.rgb / clamp(accum.a, 0.0001, 50000.0);
    return vec4<f32>(average, 1.0 - reveal);
}
