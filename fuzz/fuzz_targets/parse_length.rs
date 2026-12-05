// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: LGPL-3.0-or-later
//! Any text typed as a length: no panic, results are finite, formatting never panics.
#![no_main]
use libfuzzer_sys::fuzz_target;
use sketch_core::Unit;
use sketch_core::units::{format_length, parse_length};

fuzz_target!(|input: (&str, u8)| {
    let (text, u) = input;
    let unit = Unit::ALL[usize::from(u) % Unit::ALL.len()];
    if let Ok(mm) = parse_length(text, unit) {
        assert!(mm.is_finite());
        for comma in [false, true] {
            let _ = format_length(mm, unit, 3, comma);
        }
    }
});
