// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//
// One shader for all passes. Section display modes (ROADMAP §3.15):
// 0 Off, 1 Highlight, 2 X-ray, 3 Cut, 4 Slab.
// Pass kinds: 0 opaque surface, 1 translucent surface (X-ray outside), 2 depth-tested woven
// edges, 3 see-through highlight lines (no depth test), 4 flat colour without clipping (grid,
// axes, section outlines), 5 flat colour clipped by the section (silhouettes, curves, planes,
// selection), 6 background with horizon (vertices already in clip space), 7 stencil count for
// one section cap (color.x: +1 keeps δ ≤ bound, −1 keeps δ ≥ bound; color.y: bound),
// 8 section cap with the hatched fill (color: fill).

struct PushConstants {
    mvp: mat4x4<f32>,
    plane: vec4<f32>,   // slab normal m.xyz, m·o  (pass 6: horizon line a, b, c, kind)
    slab: vec4<f32>,    // lower bound, upper bound, mode, pass_kind
    light: vec4<f32>,   // headlight direction xyz, has_slab
    color: vec4<f32>,   // flat colour (pass 4, 5) or background rgb + dark flag (other passes)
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
    if (i32(pc.slab.w + 0.5) == 6) {
        out.position = vec4<f32>(p.xy, 0.5, 1.0);
    } else {
        out.position = pc.mvp * vec4<f32>(p, 1.0);
    }
    out.world = p;
    out.normal = n;
    return out;
}

const ACCENT: vec3<f32> = vec3<f32>(0.902, 0.380, 0.0);   // highlighted (orange)
const BASE: vec3<f32> = vec3<f32>(0.62, 0.70, 0.80);      // object
const INNER: vec3<f32> = vec3<f32>(0.93, 0.83, 0.62);     // back faces / cut interior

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

fn background(ndc: vec2<f32>) -> vec4<f32> {
    let bg = pc.color.rgb;
    let dark = pc.color.w > 0.5;
    var f = dot(pc.plane.xy, ndc) + pc.plane.z;
    if (pc.plane.w > 1.5 && pc.plane.w < 2.5) {
        f = -1.0; // looking down: only ground
    }
    if (pc.plane.w > 2.5) {
        f = 1.0; // looking up: only sky
    }
    var sky = vec3<f32>(0.86, 0.90, 0.96);
    var ground = vec3<f32>(0.90, 0.89, 0.87);
    var line = vec3<f32>(0.78, 0.79, 0.81);
    if (dark) {
        sky = vec3<f32>(0.10, 0.12, 0.16);
        ground = vec3<f32>(0.11, 0.11, 0.11);
        line = vec3<f32>(0.26, 0.27, 0.29);
    }
    if (pc.plane.w > 0.5 && pc.plane.w < 1.5 && abs(f) < 0.0025) {
        return vec4<f32>(line, 1.0);
    }
    if (f >= 0.0) {
        return vec4<f32>(mix(bg, sky, clamp(f * 0.9, 0.0, 1.0)), 1.0);
    }
    return vec4<f32>(mix(bg, ground, clamp(-f * 3.0, 0.0, 1.0)), 1.0);
}

@fragment
fn fs_main(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let mode = i32(pc.slab.z + 0.5);
    let pass_kind = i32(pc.slab.w + 0.5);
    if (pass_kind == 6) {
        return background(in.world.xy);
    }
    if (pass_kind == 4) {
        return pc.color;
    }
    if (pass_kind == 7) {
        let d = dot(pc.plane.xyz, in.world) - pc.plane.w;
        if (pc.color.x * (d - pc.color.y) > 0.0) {
            discard;
        }
        return vec4<f32>(0.0);
    }
    if (pass_kind == 8) {
        // Diagonal hatching in screen space, so the cut never relies on colour alone.
        let t = fract((in.position.x + in.position.y) / 14.0);
        if (t < 0.28) {
            return vec4<f32>(pc.color.rgb * 0.45, 1.0);
        }
        return vec4<f32>(mix(pc.color.rgb, vec3<f32>(1.0), 0.35), 1.0);
    }
    let bg = pc.color.rgb;
    let r = region(in.world);
    let highlighted = mode != 0 && r == 1;
    if (mode == 3 && r == 2) {
        discard;
    }
    if (mode == 4 && r != 1) {
        discard;
    }
    if (pass_kind == 5) {
        if ((mode == 1 || mode == 2) && r != 1) {
            return vec4<f32>(pc.color.rgb, pc.color.a * 0.35);
        }
        return pc.color;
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
        colour = mix(colour, bg, 0.72);
    }
    if (pass_kind == 1) {
        return vec4<f32>(mix(BASE, bg, 0.3), 0.16);
    }
    return vec4<f32>(colour, 1.0);
}

// Weighted blended order-independent transparency (McGuire & Bavoil 2013) for the X-ray mode:
// the see-through outside of the slab is accumulated without sorting, then composited over
// the opaque image by `composite.wgsl`.
struct OitOut {
    @location(0) accum: vec4<f32>,
    @location(1) reveal: vec4<f32>,
};

@fragment
fn fs_oit(in: VertexOut, @builtin(front_facing) front: bool) -> OitOut {
    if (region(in.world) == 1) {
        discard;
    }
    var n = normalize(in.normal);
    if (!front) {
        n = -n;
    }
    let lambert = max(dot(n, normalize(pc.light.xyz)), 0.0);
    let colour = mix(BASE, pc.color.rgb, 0.3) * (0.80 + 0.30 * lambert);
    let a = 0.16;
    let z = in.position.z;
    let w = clamp(a * 0.03 / (1e-5 + z * z * z * z), 0.01, 3000.0);
    var out: OitOut;
    out.accum = vec4<f32>(colour * a, a) * w;
    out.reveal = vec4<f32>(a);
    return out;
}
