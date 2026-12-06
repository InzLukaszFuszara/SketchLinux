# Building SketchLinux

| Distribution | Packages |
|---|---|
| Ubuntu 24.04+, Debian 13+ | `libgtk-4-dev libadwaita-1-dev libvulkan-dev mesa-vulkan-drivers gettext ruby-dev` |
| Fedora 40+ | `gtk4-devel libadwaita-devel vulkan-loader-devel mesa-vulkan-drivers gettext ruby-devel` |
| Arch Linux | `gtk4 libadwaita vulkan-icd-loader vulkan-swrast gettext ruby` |

Minimum versions: GTK 4.14, libadwaita 1.5, Vulkan 1.2, Ruby 3.3, Rust stable.

```bash
cargo run --release -p sketch-app                    # the application
cargo run -p sketch-app -- --probe-vulkan            # list Vulkan devices
cargo run -p sketch-app -- --locale=pl               # force Polish
cargo run -p sketch-app -- --headless --rpc=stdio    # JSON-RPC for scripts and tests
bundle exec rake native                              # native Ruby extension
```

## Packages

- **AppImage**: `packaging/appimage/build.sh` (downloads linuxdeploy on first run).
- **Flatpak**: generate `packaging/flatpak/cargo-sources.json` with
  [flatpak-cargo-generator](https://github.com/flatpak/flatpak-builder-tools/tree/master/cargo), then
  `flatpak-builder --user --install --force-clean build-flatpak packaging/flatpak/io.github.inzlukaszfuszara.SketchLinux.yml`.
  CI does both automatically. Keep `runtime-version` on a supported GNOME runtime.

## JSON-RPC protocol (M0–M1)

One JSON-RPC 2.0 object per line on stdin/stdout. Public methods (`rpc.methods` lists them):

- `version`, `reset`, `document.state_hash`, `document.undo`, `document.redo`, `i18n.translate`
- `plane.active`, `plane.set_pov`, `plane.set_pov_text`; `units.parse`, `units.format`
- `scene.load_sample`; `camera.state`, `camera.set_view` (any of the 26 navigation-cube views,
  e.g. `"Top Front Right"`; returns `transition_ms`), `camera.cube_views`, `camera.set_mode`,
  `camera.drag` (`about: "cursor"` orbits about the picked surface point and returns
  `orbit_centre`), `camera.orbit_step`, `camera.zoom`, `camera.project`
- `view.set_section`, `view.section_style`, `view.section_outline`, `view.set_style` (`theme`,
  `horizon`, `reduced_motion`), `view.pick` (GPU picking: `kind`, `index`, `point` or `null`),
  `view.select`, `view.screenshot`

Meta methods: `rpc.methods`, `rpc.coverage`, `rpc.shutdown`. Domain errors use code `-32001` with
a localised `message` and the English `data.message_id`.

## Start-up switches for screenshots and tests

| Variable | Effect |
|---|---|
| `SKETCHLINUX_SAMPLE=torus` | open a sample (vase, torus, cylinder) |
| `SKETCHLINUX_VIEW="Top Front"` | start in a navigation-cube view |
| `SKETCHLINUX_TAB=plane` | ribbon tab (view, plane, section) |
| `SKETCHLINUX_SECTION_MODE`, `SKETCHLINUX_UNIT`, `SKETCHLINUX_PLANE` | section mode, unit, plane vector |
| `SKETCHLINUX_THEME=dark` | light, dark or system style |
| `SKETCHLINUX_SIZE=560x800` | window size |
| `SKETCHLINUX_ACTION=win.preferences` | run a window action after start (any `win.*` action) |
| `SKETCHLINUX_NO_WELCOME=1` | skip the first-run welcome |
| `SKETCHLINUX_INSPECTOR=0` | start with the inspector hidden |
| `SKETCHLINUX_A11Y_REPORT=file.json` with `GTK_A11Y=test` | write the accessibility report and quit (`@a11y` scenarios) |

The renderer shares frames with GTK through dma-buf when the Vulkan driver can export memory, and
falls back to a CPU copy otherwise; Preferences → Diagnostics shows which path is in use and why.
