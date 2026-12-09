# Contributing to SketchLinux

Thank you for helping! Code, translations, icons, documentation, usability-test participation
and bug reports are all welcome.

## Ground rules

- Code, comments, commit messages and documentation are in **English**; the UI is in **English
  and Polish** — every new string goes into `po/sketchlinux.pot`, `po/en.po` and `po/pl.po`.
- Behaviour first: describe a change as a scenario in `features/` before implementing it.
  Ruby step definitions may use **only the public `sketchlinux` gem** (ROADMAP §6.1).
- Geometry is proven: every formula has a `[MATH-x.y]` ID in ROADMAP §3, a Rust implementation
  with that ID in its docs, and an independent oracle spec in `verification/spec/` (ROADMAP §6.2).
- UI follows the GNOME HIG and ROADMAP §5; include screenshots or a mockup for UI changes.
- Every file carries an SPDX header or is covered by `REUSE.toml`; dependencies must be
  GPL-3.0-compatible (`deny.toml`).

## Set-up (Ubuntu 24.04)

```bash
sudo apt install libgtk-4-dev libadwaita-1-dev libvulkan-dev mesa-vulkan-drivers gettext ruby-dev
bundle install
```

See [BUILDING.md](BUILDING.md) for other distributions, packages and running the tests without a
desktop. Report security problems privately, as described in [SECURITY.md](SECURITY.md).

## Before opening a pull request

These are the checks of every pull request in CI (`.github/workflows/ci.yml`); run them before
you commit:

```bash
cargo fmt --all --check
scripts/fetch-mujoco.sh                # once: MuJoCo for the physics tests (BUILDING.md)
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                 # unit, property, Rust BDD (@core) and physics (@mujoco) tests
bundle exec rake                       # RuboCop, gem specs, translations, BDD (en + pl), verify:math
reuse lint
```

`bundle exec rubocop -a` fixes the safe style findings. When touching geometry hot paths, also
run `bundle exec rake bench`.

The weekly **full check** (`.github/workflows/nightly.yml`) adds the packages (AppImage, Windows
installer, gems), fuzzing, fresh random seeds, benchmarks, Clippy for Windows and the
dependency audit; it also runs before every release.

## Mutation testing

`cargo mutants` is not run in CI (it takes hours). Run it by hand on the crate you changed,
e.g. `cargo mutants -p sketch-doc`, and add tests that catch the mutants it reports as missed.

## Fuzzing

Fuzz targets live in `fuzz/` (`cargo +nightly fuzz run <target>`); a crash found there becomes a
regression test. The weekly full check fuzzes every target for ten minutes.

## Translations

Edit `po/pl.po` (or add a language to `po/LINGUAS`); `msgfmt --check po/pl.po` must pass.
Translations are compiled into the binary at build time.

## Code of conduct

Participation is governed by [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).

## Releasing

1. Set the version in `Cargo.toml` (`[workspace.package]`) and `ruby/sketchlinux/lib/sketchlinux/version.rb`.
2. Write the notes in `docs/releases/<version>.md`.
   Update the [user manual](https://github.com/InzLukaszFuszara/SketchLinux/wiki) in
   `docs/wiki/` so that it covers everything the release adds (ROADMAP §5.8). The Wiki is
   published from there after the merge to `main`; do not edit it directly.
3. Actions → **Release** → *Run workflow* with the version (or push a tag `v<version>`). The
   workflow runs the **full check** on that commit (the CI checks, the packages built,
   installed and tested, fuzzing, property tests and verification with fresh seeds, scenarios
   in random order, strict benchmarks, dependency licences and audit). Only when it passes does
   it attach exactly the packages it tested (AppImage, Windows installer
   `SketchLinux-<version>-x86_64-setup.exe`, precompiled and source gems, `SHA256SUMS`). It
   takes about an hour.
