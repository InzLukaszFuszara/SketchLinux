// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//
// GPU picking (ROADMAP §3.15): writes the element id (kind in the top two bits, index below)
// into an R32_UINT ID buffer. Elements clipped away by the section mode cannot be picked.

struct PushConstants {
    mvp: mat4x4<f32>,
    plane: vec4<f32>,   // slab normal m.xyz, m·o
    slab: vec4<f32>,    // lower bound, upper bound, mode, unused
    light: vec4<f32>,   // unused xyz, has_slab
    color: vec4<f32>,   // unused
};
var<immediate> pc: PushConstants;

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) @interpolate(flat) id: u32,
};

@vertex
fn vs_main(@location(0) p: vec3<f32>, @location(1) id: u32) -> VertexOut {
    var out: VertexOut;
    out.position = pc.mvp * vec4<f32>(p, 1.0);
    out.world = p;
    out.id = id;
    return out;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) u32 {
    if (pc.light.w > 0.5) {
        let mode = i32(pc.slab.z + 0.5);
        let d = dot(pc.plane.xyz, in.world) - pc.plane.w;
        if (mode == 3 && d > pc.slab.y) {
            discard;
        }
        if (mode == 4 && (d > pc.slab.y || d < pc.slab.x)) {
            discard;
        }
    }
    return in.id;
}
