// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Any bytes opened as a `.skl` file: never panics; whatever loads saves and reloads to the
//! same state.
#![no_main]
use libfuzzer_sys::fuzz_target;
use sketch_doc::file::{from_bytes, to_bytes};

fuzz_target!(|bytes: &[u8]| {
    if let Ok(doc) = from_bytes(bytes) {
        let again = to_bytes(&doc, None).expect("a loaded document saves");
        let back = from_bytes(&again).expect("a saved document loads");
        assert_eq!(back.state_hash(), doc.state_hash());
    }
});
