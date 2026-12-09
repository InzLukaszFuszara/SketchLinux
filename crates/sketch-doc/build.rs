// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Embeds the bundled component library (`data/library/<category>/<name>.skl`) into the crate,
//! so every build — the application, the AppImage, the Windows installer and the tests — carries it.
//! The physics tests find the MuJoCo library that `scripts/fetch-mujoco.sh` unpacks at run time
//! through an rpath set on the test programs only.

use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=MUJOCO_DYNAMIC_LINK_DIR");
    if let Ok(dir) = env::var("MUJOCO_DYNAMIC_LINK_DIR") {
        println!("cargo:rustc-link-arg-tests=-Wl,-rpath,{dir}");
    }
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../data/library");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut items = Vec::new();
    if let Ok(dirs) = fs::read_dir(&root) {
        for dir in dirs.flatten().filter(|d| d.path().is_dir()) {
            println!("cargo:rerun-if-changed={}", dir.path().display());
            let category = dir.file_name().to_string_lossy().into_owned();
            for file in fs::read_dir(dir.path()).unwrap().flatten() {
                let path = file.path();
                if path.extension().is_some_and(|e| e == "skl") {
                    let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
                    let abs = fs::canonicalize(&path).unwrap();
                    items.push((category.clone(), stem, abs));
                }
            }
        }
    }
    items.sort();
    let mut code = String::from("/// Bundled library: (category, file stem, `.skl` bytes).\n");
    code.push_str("pub(crate) static BUNDLED: &[(&str, &str, &[u8])] = &[\n");
    for (category, stem, path) in &items {
        code.push_str(&format!(
            "    ({category:?}, {stem:?}, include_bytes!({:?})),\n",
            path.display().to_string()
        ));
    }
    code.push_str("];\n");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("library.rs");
    fs::write(out, code).unwrap();
}
