// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Compiles `po/*.po` with `msgfmt` and embeds the catalogues into the binary, so the
//! native build, the AppImage and the Windows installer all carry their translations.

use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../po");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed={}", root.display());
    let linguas = fs::read_to_string(root.join("LINGUAS")).unwrap_or_default();
    let mut entries = String::from("&[\n");
    for lang in linguas.split_whitespace() {
        let po = root.join(format!("{lang}.po"));
        let mo = out.join(format!("{lang}.mo"));
        println!("cargo:rerun-if-changed={}", po.display());
        let ok = Command::new("msgfmt")
            .arg("-o")
            .arg(&mo)
            .arg(&po)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if ok {
            entries.push_str(&format!(
                "    ({lang:?}, include_bytes!({:?}) as &[u8]),\n",
                mo.display().to_string()
            ));
        } else {
            println!("cargo:warning=msgfmt failed for {lang}; the UI falls back to English");
        }
    }
    entries.push(']');
    fs::write(out.join("catalogs.rs"), entries).unwrap();
}
