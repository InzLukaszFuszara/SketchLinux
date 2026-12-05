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

## JSON-RPC protocol (M0)

One JSON-RPC 2.0 object per line on stdin/stdout. Public methods: `version`, `reset`,
`document.state_hash`, `document.undo`, `document.redo`, `plane.active`, `plane.set_pov`,
`i18n.translate`; meta methods: `rpc.methods`, `rpc.coverage`, `rpc.shutdown`. Domain errors use
code `-32001` with a localised `message` and the English `data.message_id`.
