// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Compiles the WGSL shaders to SPIR-V with naga (pure Rust, no C++ toolchain needed).

use std::{env, fs, path::PathBuf};

fn main() {
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    // (file, [(stage, entry point, output suffix)])
    let vf = |frag: &'static str, suffix: &'static str| {
        vec![
            (naga::ShaderStage::Vertex, "vs_main", "vert"),
            (naga::ShaderStage::Fragment, frag, suffix),
        ]
    };
    let shaders = [
        ("scene", {
            let mut v = vf("fs_main", "frag");
            v.push((naga::ShaderStage::Fragment, "fs_oit", "oit.frag"));
            v
        }),
        ("pick", vf("fs_main", "frag")),
        ("composite", vf("fs_main", "frag")),
        (
            "outline",
            vec![(naga::ShaderStage::Compute, "cs_main", "comp")],
        ),
    ];
    for (name, entries) in shaders {
        let path = format!("shaders/{name}.wgsl");
        println!("cargo:rerun-if-changed={path}");
        let source = fs::read_to_string(&path).unwrap();
        let module = naga::front::wgsl::parse_str(&source)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
        let info = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::IMMEDIATES,
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{e:?}"));
        for (stage, entry, suffix) in entries {
            let mut options = naga::back::spv::Options {
                lang_version: (1, 0),
                ..Default::default()
            };
            // The camera already produces Vulkan clip space (y down); do not flip again.
            options
                .flags
                .remove(naga::back::spv::WriterFlags::ADJUST_COORDINATE_SPACE);
            let pipeline = naga::back::spv::PipelineOptions {
                shader_stage: stage,
                entry_point: entry.into(),
            };
            let words =
                naga::back::spv::write_vec(&module, &info, &options, Some(&pipeline)).unwrap();
            let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
            fs::write(out.join(format!("{name}.{suffix}.spv")), bytes).unwrap();
        }
    }
}
