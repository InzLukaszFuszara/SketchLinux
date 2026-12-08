// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! SketchLinux entry point.
//!
//! * `sketchlinux` — the GNOME application;
//! * `sketchlinux --headless --rpc=stdio` — no window, JSON-RPC on stdin/stdout (Ruby, BDD);
//! * `sketchlinux --probe-vulkan` — lists Vulkan devices;
//! * `sketchlinux --render=out.png [--sample=vase|torus|cylinder] [--view=Iso|"Top Front"…]
//!   [--mode=X-ray] [--slab-height=60] [--slab-depth=20] [--size=1200x800] [--theme=dark]
//!   [--horizon=off]` — renders without a window;
//! * `--locale=pl|en` overrides the language.

// Windows release builds start without a console window; the pipes of `--headless
// --rpc=stdio` and the output of `--version` still work when they are redirected.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod a11y;
mod commands;
mod dialogs;
mod files;
mod i18n;
mod inspector;
mod library_panel;
mod navcube;
mod panels;
mod physics;
mod render_cli;
mod settings;
mod ui;
mod viewport;

use std::process::ExitCode;

/// Application ID used by GTK, the desktop file and AppStream.
pub const APP_ID: &str = "io.github.inzlukaszfuszara.SketchLinux";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let locale = args
        .iter()
        .find_map(|a| a.strip_prefix("--locale="))
        .map(i18n::normalise)
        .unwrap_or_else(i18n::detect_locale);

    if args.iter().any(|a| a == "--version") {
        println!("sketchlinux {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if args.iter().any(|a| a == "--probe-vulkan") {
        return match sketch_render::probe() {
            Ok(devices) => {
                for d in devices {
                    println!("{} ({}, Vulkan {})", d.name, d.kind, d.api_version);
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        };
    }
    if args.iter().any(|a| a == "--migrate") {
        return files::migrate_cli(&args);
    }
    if let Some(path) = args.iter().find_map(|a| a.strip_prefix("--render=")) {
        return render_cli::run(path, &args);
    }
    if args.iter().any(|a| a == "--headless") {
        if !args.iter().any(|a| a == "--rpc=stdio") {
            eprintln!("--headless currently requires --rpc=stdio");
            return ExitCode::from(2);
        }
        let mut host = sketch_scripting::Host::new(&locale, Box::new(i18n::tr));
        let stdin = std::io::stdin();
        return match host.serve(stdin.lock(), std::io::stdout().lock()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("RPC transport error: {e}");
                ExitCode::FAILURE
            }
        };
    }
    // A document to open: the first argument that is not an option (a path or file:// URI).
    let file = args.iter().find(|a| !a.starts_with("--")).map(|a| {
        if a.starts_with("file://") {
            gtk::gio::prelude::FileExt::path(&gtk::gio::File::for_uri(a))
                .unwrap_or_else(|| a.into())
        } else {
            std::path::PathBuf::from(a)
        }
    });
    ui::run(locale, file)
}
