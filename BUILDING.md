# Building SketchLinux from source

This page explains how to build SketchLinux from source on Linux: the application, the Ruby gem
and the packages, and how to run the tests. To just use SketchLinux, download a release from the
[releases page](https://github.com/InzLukaszFuszara/SketchLinux/releases) instead.

The developer reference (the JSON-RPC protocol and the start-up switches for tests) is in
[docs/building.md](docs/building.md). How to contribute is in [CONTRIBUTING.md](CONTRIBUTING.md).

## What you need

- 64-bit Linux (x86_64) with Wayland or X11.
- A **Vulkan 1.2** driver. Without a GPU, Mesa's software driver *lavapipe* works.
- **GTK 4.14** or newer and **libadwaita 1.5** or newer.
- **Rust** stable, at least 1.85. Install it with [rustup](https://rustup.rs): the
  `rust-toolchain.toml` file in the repository then picks the right toolchain and adds `rustfmt`
  and `clippy` for you.
- **gettext** (`msgfmt`): the translations are compiled into the program while it builds.
- For the Ruby gem and the tests only: **Ruby 3.3** with its headers, and Bundler.

Shaders are compiled from WGSL by a Rust build script, so no shader compiler or C++ toolchain is
needed beyond what Rust uses.

### System packages

| Distribution | Command |
|---|---|
| Ubuntu 24.04+, Debian 13+ | `sudo apt install build-essential pkg-config libgtk-4-dev libadwaita-1-dev libvulkan-dev mesa-vulkan-drivers gettext ruby-dev` |
| Fedora 40+ | `sudo dnf install gcc pkgconf-pkg-config gtk4-devel libadwaita-devel vulkan-loader-devel mesa-vulkan-drivers gettext ruby-devel` |
| Arch Linux | `sudo pacman -S base-devel gtk4 libadwaita vulkan-icd-loader vulkan-swrast gettext ruby` |

For the tests that open a window without a desktop (CI, containers), also install `xvfb`.

## Get the source

```bash
git clone https://github.com/InzLukaszFuszara/SketchLinux.git
cd SketchLinux
```

## Build and run the application

```bash
cargo build --release -p sketch-app     # the program: target/release/sketchlinux
cargo run --release -p sketch-app       # build and start it
```

A debug build (`cargo build -p sketch-app`, in `target/debug/`) compiles faster but runs
slower. Useful options:

```bash
cargo run --release -p sketch-app -- table.skl                  # open a document
cargo run --release -p sketch-app -- --locale=pl                # Polish interface (or LANGUAGE=pl)
cargo run --release -p sketch-app -- --migrate old.skl new.skl  # upgrade a file to the current format
cargo run -p sketch-app -- --probe-vulkan                       # list the Vulkan devices found
cargo run -p sketch-app -- --render=vase.png --sample=vase      # render to a PNG without a window
cargo run -p sketch-app -- --headless --rpc=stdio               # JSON-RPC on stdin/stdout, no window
```

To install the program for your user only, copy the binary and its desktop files:

```bash
APP_ID=io.github.inzlukaszfuszara.SketchLinux
install -Dm755 target/release/sketchlinux ~/.local/bin/sketchlinux
install -Dm644 data/$APP_ID.desktop ~/.local/share/applications/$APP_ID.desktop
install -Dm644 data/$APP_ID.metainfo.xml ~/.local/share/metainfo/$APP_ID.metainfo.xml
install -Dm644 data/icons/$APP_ID.svg ~/.local/share/icons/hicolor/scalable/apps/$APP_ID.svg
install -Dm644 data/$APP_ID.mime.xml ~/.local/share/mime/packages/$APP_ID.xml
update-mime-database ~/.local/share/mime
```

## The Ruby gem

The `sketchlinux` gem drives the program from Ruby scripts. It has a native extension written in
Rust.

```bash
bundle install                 # Ruby dependencies of the gem and the tests
bundle exec rake native        # build the native extension for development
bundle exec rake gem:build     # a precompiled gem for this platform and a source gem, in pkg/
gem install pkg/sketchlinux-*-x86_64-linux.gem
```

## Run the tests

```bash
cargo fmt --all --check
scripts/fetch-mujoco.sh            # once: the MuJoCo library for the physics tests
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace             # unit, property and Rust BDD tests, physics in MuJoCo
bundle exec rake i18n:check        # every message translated
bundle exec rake bdd               # BDD scenarios through the Ruby gem, in English and Polish
bundle exec rake verify:math       # independent mathematical verification
reuse lint                         # licence headers (pip install reuse)
bundle exec rake rubocop           # Ruby style and lint (.rubocop.yml)
bundle exec rake spec:gem          # unit tests of the gem's Ruby API (no program needed)
bundle exec rake                   # rubocop, spec:gem, i18n:check, bdd and verify:math together
```

The physics scenarios (`features/physics_simulation.feature`, tagged `@mujoco`) export a
document to MJCF, load it into MuJoCo through the `mujoco-rs` crate and simulate it.
`scripts/fetch-mujoco.sh` downloads the official MuJoCo 3.17.0 for Linux, checks its SHA-256
and unpacks it to `target/mujoco`, where `.cargo/config.toml` points the build. Without it,
building the tests of `sketch-doc` fails with a message about `MUJOCO_DYNAMIC_LINK_DIR`. The
physics tests run on Linux only.

`rake bdd` starts the real program, and some scenarios open its window. Without a desktop or
GPU, run it under Xvfb with lavapipe:

```bash
VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json xvfb-run -a bundle exec rake
```

The ICD path above is Debian's and Ubuntu's. On other distributions, look in
`/usr/share/vulkan/icd.d/` for the lavapipe file (`lvp_icd*.json`).

Slower checks, part of the weekly full check in CI:

```bash
bundle exec rake bench                        # benchmarks with targets
cd fuzz && cargo +nightly fuzz run skl_loader # fuzzing (cargo install cargo-fuzz)
```

## Packages

- **AppImage**:
  - Run `packaging/appimage/build.sh`. It downloads linuxdeploy on the first run and writes
    `SketchLinux-x86_64.AppImage`.
  - The Vulkan loader and the GPU drivers come from the host system.
- **Windows installer** (`SketchLinux-x86_64-setup.exe`):
  - Run `packaging/windows/build.sh` in an MSYS2 UCRT64 shell with Inno Setup installed; the
    packages it needs are listed in [`packaging/windows/README.md`](packaging/windows/README.md).
  - The program is built with MSYS2's Rust and GTK; `dist/SketchLinux` holds it with every DLL
    it needs and can be run from there. The Vulkan loader and the driver come from the system.
  - To check the code for Windows from Linux without building the installer:

    ```bash
    rustup target add x86_64-pc-windows-gnu        # and the MinGW compiler, e.g. gcc-mingw-w64-x86-64
    PKG_CONFIG_ALLOW_CROSS=1 cargo clippy --target x86_64-pc-windows-gnu --all-targets \
      -p sketch-core -p sketch-doc -p sketch-render -p sketch-scripting -p sketch-app -- -D warnings
    ```

## Continuous integration

- **CI** (`.github/workflows/ci.yml`), on every pull request and push to `main`: the partial
  check, the same steps as before a commit (`cargo fmt --check`, `scripts/fetch-mujoco.sh`,
  `cargo clippy -D warnings`, `cargo test`, `bundle exec rake`, `reuse lint`).
- **Full check** (`.github/workflows/nightly.yml`), every Sunday and before every release: the
  partial check, the packages (AppImage, Windows installer, gems) built, installed and tested
  (`.github/workflows/packages.yml`), fuzzing, fresh random seeds, benchmarks, Clippy for Windows,
  the dependency licences and the security audit.
- **Release** (`.github/workflows/release.yml`): the full check on the release commit, then
  the packages it tested, with `SHA256SUMS`.
- Mutation testing (`cargo mutants`) is not run in CI; see CONTRIBUTING.md.

## Troubleshooting

- **"No Vulkan device"** or a black view:
  - run `sketchlinux --probe-vulkan` to see which devices are found;
  - install your GPU's Vulkan driver, or `mesa-vulkan-drivers` (lavapipe) to render on the CPU;
  - Preferences → Diagnostics shows the renderer in use.
- **`pkg-config` cannot find `gtk4` or `libadwaita-1`**: install the `-dev`/`-devel` packages
  from the table above. Your distribution's GTK or libadwaita may also be older than 4.14 / 1.5.
- **`msgfmt: command not found`** while building: install `gettext`.
- **The gem's native extension fails to build**: install the Ruby headers (`ruby-dev` or
  `ruby-devel`), then run `bundle install` again.
- More help for users is in the
  [Troubleshooting](https://github.com/InzLukaszFuszara/SketchLinux/wiki/Troubleshooting) page
  of the manual.
