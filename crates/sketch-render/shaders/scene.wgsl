// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//
// One shader for all passes. Section display modes (ROADMAP §3.15):
// 0 Off, 1 Highlight, 2 X-ray, 3 Cut, 4 Slab.
// Passes: 0 opaque surface, 1 translucent surface (X-ray outside), 2 depth-tested lines,
// 3 see-through highlight lines (no depth test), 4 flat-coloured lines (grid, axes, outlines).

struct PushConstants {
    mvp: mat4x4<f32>,
    plane: vec4<f32>,   // slab normal m.xyz, m·o
    slab: vec4<f32>,    // lower bound, upper bound, mode, pass_kind
    light: vec4<f32>,   // headlight direction xyz, has_slab
    color: vec4<f32>,   // flat colour (pass_kind 4) or theme flag in .w
};
var<immediate> pc: PushConstants;

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
};

@vertex
fn vs_main(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>) -> VertexOut {
    var out: VertexOut;
    out.position = pc.mvp * vec4<f32>(p, 1.0);
    out.world = p;
    out.normal = n;
    return out;
}

const ACCENT: vec3<f32> = vec3<f32>(0.902, 0.380, 0.0);   // highlighted (orange)
const BASE: vec3<f32> = vec3<f32>(0.62, 0.70, 0.80);      // object
const INNER: vec3<f32> = vec3<f32>(0.93, 0.83, 0.62);     // back faces / cut interior
const BG: vec3<f32> = vec3<f32>(0.965, 0.961, 0.957);     // Adwaita light background

// 0 below, 1 inside, 2 above the slab.
fn region(world: vec3<f32>) -> i32 {
    if (pc.light.w < 0.5) {
        return 1;
    }
    let d = dot(pc.plane.xyz, world) - pc.plane.w;
    if (d > pc.slab.y) {
        return 2;
    }
    if (d < pc.slab.x) {
        return 0;
    }
    return 1;
}

@fragment
fn fs_main(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let mode = i32(pc.slab.z + 0.5);
    let pass_kind = i32(pc.slab.w + 0.5);
    if (pass_kind == 4) {
        return pc.color;
    }
    let r = region(in.world);
    let highlighted = mode != 0 && r == 1;
    if (mode == 3 && r == 2) {
        discard;
    }
    if (mode == 4 && r != 1) {
        discard;
    }
    if (pass_kind == 3) {
        if (!highlighted) {
            discard;
        }
        return vec4<f32>(ACCENT, 0.55);
    }
    if (pass_kind == 2) {
        if (highlighted) {
            return vec4<f32>(ACCENT * 0.55, 1.0);
        }
        if (mode == 1 || mode == 2) {
            return vec4<f32>(0.55, 0.55, 0.55, 0.25);
        }
        return vec4<f32>(0.18, 0.22, 0.30, 0.55);
    }
    if (mode == 2) {
        if (pass_kind == 0 && r != 1) {
            discard;
        }
        if (pass_kind == 1 && r == 1) {
            discard;
        }
    }
    var n = normalize(in.normal);
    if (!front) {
        n = -n;
    }
    let lambert = max(dot(n, normalize(pc.light.xyz)), 0.0);
    let hemi = mix(0.55, 1.0, n.z * 0.5 + 0.5);
    let shade = 0.30 * hemi + 0.70 * lambert;
    var base = BASE;
    if (!front) {
        base = INNER;
    }
    if (highlighted) {
        base = mix(ACCENT, vec3<f32>(1.0, 0.75, 0.45), 0.25);
    }
    var colour = base * (0.35 + 0.75 * shade);
    if (mode == 1 && !highlighted) {
        colour = mix(colour, BG, 0.72);
    }
    if (pass_kind == 1) {
        return vec4<f32>(mix(BASE, BG, 0.3), 0.16);
    }
    return vec4<f32>(colour, 1.0);
}
