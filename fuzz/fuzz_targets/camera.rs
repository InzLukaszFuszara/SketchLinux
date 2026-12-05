// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later
//! Arbitrary pointer sequences, zooms and orbit steps keep the camera finite and unit-length.
#![no_main]
use arbitrary::Arbitrary;
use libfuzzer_sys::fuzz_target;
use sketch_core::{Camera, OrbitMode};

#[derive(Arbitrary, Debug)]
enum Op {
    Drag(u16, u16, u16, u16),
    Zoom(u8, u16, u16),
    Step(bool, i8),
    Turntable(bool),
}

fuzz_target!(|ops: Vec<Op>| {
    let mut cam = Camera::default();
    let (w, h) = (800.0, 600.0);
    for op in ops {
        match op {
            Op::Drag(a, b, c, d) => {
                let s = cam.begin_drag(f64::from(a % 800), f64::from(b % 600), w, h);
                cam.update_drag(&s, f64::from(c % 800), f64::from(d % 600), w, h);
            }
            Op::Zoom(f, x, y) => cam.zoom_at(
                0.25 + f64::from(f) / 64.0,
                f64::from(x % 800),
                f64::from(y % 600),
                w,
                h,
            ),
            Op::Step(horizontal, deg) => cam.orbit_step(horizontal, f64::from(deg)),
            Op::Turntable(on) => {
                cam.mode = if on {
                    OrbitMode::Turntable
                } else {
                    OrbitMode::Trackball
                }
            }
        }
        assert!((cam.orientation.length() - 1.0).abs() < 1e-9);
        assert!(cam.pivot.is_finite() && cam.distance.is_finite() && cam.distance > 0.0);
    }
});
