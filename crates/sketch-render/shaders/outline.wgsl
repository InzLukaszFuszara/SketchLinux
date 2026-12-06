// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Section outline on the GPU ([MATH-15.1]): every triangle is cut by up to two slab planes;
// each crossing appends one segment (two scene vertices) and counts its vertices in an
// indirect draw command, so the outline is drawn without reading it back. A vertex with
// δ = 0 counts as in front of the plane, as in the CPU reference (`plane_section`), so an
// edge lying in the plane gives one segment, not two.

struct Params {
    plane0: vec4<f32>,  // normal, offset
    plane1: vec4<f32>,
    counts: vec4<u32>,  // triangles, capacity (vertices), planes, unused
};
var<immediate> pc: Params;

struct Indirect {
    vertex_count: atomic<u32>,
    instance_count: u32,
    first_vertex: u32,
    first_instance: u32,
};

@group(0) @binding(0) var<storage, read> verts: array<f32>;          // position, normal
@group(0) @binding(1) var<storage, read> tris: array<u32>;
@group(0) @binding(2) var<storage, read_write> segments: array<f32>; // position, normal
@group(0) @binding(3) var<storage, read_write> indirect: Indirect;

fn position(i: u32) -> vec3<f32> {
    let b = i * 6u;
    return vec3<f32>(verts[b], verts[b + 1u], verts[b + 2u]);
}

fn emit(slot: u32, p: vec3<f32>) {
    let b = slot * 6u;
    segments[b] = p.x;
    segments[b + 1u] = p.y;
    segments[b + 2u] = p.z;
    segments[b + 3u] = 0.0;
    segments[b + 4u] = 0.0;
    segments[b + 5u] = 1.0;
}

@compute @workgroup_size(64)
fn cs_main(@builtin(global_invocation_id) id: vec3<u32>) {
    let t = id.x;
    if (t >= pc.counts.x) {
        return;
    }
    var p: array<vec3<f32>, 3>;
    p[0] = position(tris[3u * t]);
    p[1] = position(tris[3u * t + 1u]);
    p[2] = position(tris[3u * t + 2u]);
    for (var k = 0u; k < pc.counts.z; k++) {
        var plane = pc.plane0;
        if (k == 1u) {
            plane = pc.plane1;
        }
        var d: array<f32, 3>;
        var above = 0u;
        for (var i = 0u; i < 3u; i++) {
            d[i] = dot(plane.xyz, p[i]) - plane.w;
            if (d[i] >= 0.0) {
                above++;
            }
        }
        if (above == 0u || above == 3u) {
            continue;
        }
        var q: array<vec3<f32>, 2>;
        var m = 0u;
        for (var i = 0u; i < 3u; i++) {
            let j = (i + 1u) % 3u;
            if ((d[i] >= 0.0) != (d[j] >= 0.0) && m < 2u) {
                let s = d[i] / (d[i] - d[j]);
                q[m] = p[i] + (p[j] - p[i]) * s;
                m++;
            }
        }
        let slot = atomicAdd(&indirect.vertex_count, 2u);
        if (slot + 2u > pc.counts.y) {
            atomicSub(&indirect.vertex_count, 2u);
            continue;
        }
        emit(slot, q[0]);
        emit(slot + 1u, q[1]);
    }
}
