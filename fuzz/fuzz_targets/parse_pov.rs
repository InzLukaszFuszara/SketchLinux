// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later
//! Any text typed as a plane vector: no panic; accepted vectors give a valid frame or a clean error.
#![no_main]
use libfuzzer_sys::fuzz_target;
use sketch_core::{Frame, Pov};

fuzz_target!(|text: &str| {
    if let Ok(p) = Pov::parse(text) {
        assert!(p.x.is_finite() && p.y.is_finite() && p.z.is_finite());
        if let Ok(f) = Frame::new(glam::DVec3::ZERO, p) {
            for v in [f.u, f.w, f.n] {
                assert!(
                    v.is_finite() && (v.length() - 1.0).abs() < 1e-9,
                    "{p:?} {v:?}"
                );
            }
        }
        let _ = p.tilt();
    }
});
