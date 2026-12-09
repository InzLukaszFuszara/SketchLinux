// SPDX-FileCopyrightText: 2026 SketchLinux contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! User preferences, stored as a key file in the user's config directory (`~/.config` on
//! Linux, `%LOCALAPPDATA%` on Windows, as GLib gives it).

use std::path::PathBuf;

use gtk::glib;
use sketch_core::{AngleUnit, OrbitMode, Unit};

/// Colour scheme preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StylePreference {
    /// Follow the system (default).
    #[default]
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

impl StylePreference {
    pub const ALL: [StylePreference; 3] = [Self::System, Self::Light, Self::Dark];

    pub fn key(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "Follow system",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }
}

/// Preferences of the application.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub unit: Unit,
    /// The unit angles are typed and shown in on the Plane and Modify tabs.
    pub angle_unit: AngleUnit,
    pub orbit_mode: OrbitMode,
    pub orbit_about_cursor: bool,
    pub style: StylePreference,
    pub horizon: bool,
    pub silhouettes: bool,
    pub grid: bool,
    /// Spacing of the floor grid in mm; `None` follows the unit.
    pub grid_spacing: Option<f64>,
    /// Whole width of the floor grid in mm; `None` sizes it to the model.
    pub grid_size: Option<f64>,
    pub welcome_shown: bool,
    /// The user's component library folders added in the Library panel.
    pub library_folders: Vec<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            unit: Unit::Millimetre,
            angle_unit: AngleUnit::Degree,
            orbit_mode: OrbitMode::Trackball,
            orbit_about_cursor: true,
            style: StylePreference::System,
            horizon: true,
            silhouettes: true,
            grid: true,
            grid_spacing: None,
            grid_size: None,
            welcome_shown: false,
            library_folders: Vec::new(),
        }
    }
}

const GROUP: &str = "sketchlinux";

fn path() -> PathBuf {
    glib::user_config_dir()
        .join("sketchlinux")
        .join("settings.ini")
}

impl Settings {
    /// Loads the settings; missing or invalid keys keep their defaults.
    pub fn load() -> Self {
        Self::load_from(&path())
    }

    /// Loads the settings from a key file.
    fn load_from(path: &std::path::Path) -> Self {
        let mut s = Self::default();
        let file = glib::KeyFile::new();
        if file.load_from_file(path, glib::KeyFileFlags::NONE).is_err() {
            return s;
        }
        let string = |k: &str| file.string(GROUP, k).ok().map(|v| v.to_string());
        let boolean = |k: &str, d: bool| file.boolean(GROUP, k).unwrap_or(d);
        if let Some(u) = string("unit").and_then(|u| Unit::from_symbol(&u)) {
            s.unit = u;
        }
        if let Some(u) = string("angle-unit").and_then(|u| AngleUnit::from_symbol(&u)) {
            s.angle_unit = u;
        }
        s.orbit_mode = match string("orbit-mode").as_deref() {
            Some("turntable") => OrbitMode::Turntable,
            _ => OrbitMode::Trackball,
        };
        s.style = StylePreference::ALL
            .into_iter()
            .find(|p| string("style").as_deref() == Some(p.key()))
            .unwrap_or_default();
        s.orbit_about_cursor = boolean("orbit-about-cursor", s.orbit_about_cursor);
        s.horizon = boolean("horizon", s.horizon);
        s.silhouettes = boolean("silhouettes", s.silhouettes);
        s.grid = boolean("grid", s.grid);
        let length = |k: &str| {
            file.double(GROUP, k)
                .ok()
                .filter(|v| v.is_finite() && *v > 0.0)
        };
        s.grid_spacing = length("grid-spacing");
        s.grid_size = length("grid-size");
        s.welcome_shown = boolean("welcome-shown", s.welcome_shown);
        if let Ok(list) = file.string_list(GROUP, "library-folders") {
            s.library_folders = list.iter().map(|f| PathBuf::from(f.as_str())).collect();
        }
        s
    }

    /// Saves the settings (errors are reported on stderr, never fatal).
    pub fn save(&self) {
        self.save_to(&path());
    }

    /// Saves the settings to a key file.
    fn save_to(&self, p: &std::path::Path) {
        let file = glib::KeyFile::new();
        file.set_string(GROUP, "unit", self.unit.symbol());
        file.set_string(
            GROUP,
            "angle-unit",
            match self.angle_unit {
                AngleUnit::Degree => "deg",
                AngleUnit::Radian => "rad",
            },
        );
        file.set_string(
            GROUP,
            "orbit-mode",
            match self.orbit_mode {
                OrbitMode::Trackball => "trackball",
                OrbitMode::Turntable => "turntable",
            },
        );
        file.set_string(GROUP, "style", self.style.key());
        file.set_boolean(GROUP, "orbit-about-cursor", self.orbit_about_cursor);
        file.set_boolean(GROUP, "horizon", self.horizon);
        file.set_boolean(GROUP, "silhouettes", self.silhouettes);
        file.set_boolean(GROUP, "grid", self.grid);
        for (key, value) in [
            ("grid-spacing", self.grid_spacing),
            ("grid-size", self.grid_size),
        ] {
            if let Some(v) = value {
                file.set_double(GROUP, key, v);
            }
        }
        file.set_boolean(GROUP, "welcome-shown", self.welcome_shown);
        // A string list in the key-file syntax: `;` after each entry, `\` and `;` escaped.
        let folders: String = self
            .library_folders
            .iter()
            .map(|f| {
                let f = f.display().to_string();
                format!("{};", f.replace('\\', "\\\\").replace(';', "\\;"))
            })
            .collect();
        file.set_value(GROUP, "library-folders", &folders);
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Err(e) = file.save_to_file(p) {
            eprintln!("cannot save settings to {}: {e}", p.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("skl-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("nested").join("settings.ini")
    }

    #[test]
    fn settings_round_trip_with_library_folders() {
        let file = temp_file("round-trip");
        let s = Settings {
            unit: Unit::Centimetre,
            angle_unit: AngleUnit::Radian,
            orbit_mode: OrbitMode::Turntable,
            orbit_about_cursor: false,
            style: StylePreference::Dark,
            horizon: false,
            silhouettes: false,
            grid: false,
            grid_spacing: Some(25.0),
            grid_size: Some(2000.0),
            welcome_shown: true,
            library_folders: vec![
                PathBuf::from("/home/u/Parts"),
                // Separators and escapes of the key-file list syntax survive.
                PathBuf::from("/home/u/a;b"),
                PathBuf::from("/home/u/back\\slash"),
                PathBuf::from("/home/u/zażółć gęślą"),
            ],
        };
        s.save_to(&file);
        assert_eq!(Settings::load_from(&file), s);
        std::fs::remove_dir_all(file.parent().unwrap().parent().unwrap()).unwrap();
    }

    #[test]
    fn missing_or_empty_settings_keep_the_defaults() {
        let file = temp_file("missing");
        assert_eq!(Settings::load_from(&file), Settings::default());
        Settings::default().save_to(&file);
        let loaded = Settings::load_from(&file);
        assert_eq!(loaded, Settings::default());
        assert!(loaded.library_folders.is_empty());
        // Unknown values fall back to the defaults, one key at a time.
        std::fs::write(
            &file,
            "[sketchlinux]\nunit=furlong\nstyle=neon\ngrid=false\nlibrary-folders=/a;/b;\n",
        )
        .unwrap();
        let loaded = Settings::load_from(&file);
        assert_eq!(loaded.unit, Unit::Millimetre);
        assert_eq!(loaded.style, StylePreference::System);
        assert!(!loaded.grid);
        assert_eq!(
            loaded.library_folders,
            [PathBuf::from("/a"), PathBuf::from("/b")]
        );
        std::fs::remove_dir_all(file.parent().unwrap().parent().unwrap()).unwrap();
    }
}
