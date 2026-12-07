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

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                 # unit, property and Rust BDD (@core) tests
bundle exec rake bdd                   # BDD through the Ruby API, English and Polish
bundle exec rake verify:math           # independent mathematical verification
bundle exec rake bench                 # when touching geometry hot paths
reuse lint
```

## Mutation testing and fuzzing

`cargo mutants -p sketch-core` and `cargo mutants -p sketch-doc` must not report survivors
that are missing from `.cargo/mutants-baseline.txt` and `.cargo/mutants-baseline-sketch-doc.txt`
(check with `ruby scripts/check-mutants.rb mutants.out/missed.txt <baseline>`; one file is
quicker with `-f <path>`). If your change kills a listed mutant, delete its line; never add a
line without a reason (equivalent mutant, or an issue number). The Nightly workflow runs the
crates in parallel shards of a few files each (`.github/workflows/nightly.yml`); a file split
off into a new shard must be excluded from its crate's last shard. Fuzz targets live in `fuzz/`
(`cargo +nightly fuzz run <target>`); a crash found there becomes a regression test.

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
   workflow runs the full CI **and the full Nightly suite** (mutation tests, fuzzing, property
   tests and verification with fresh seeds, scenarios in random order, strict benchmarks,
   dependency audit) on that commit. Only when both pass does it attach exactly the packages
   it tested (AppImage, Flatpak bundle, precompiled and source gems, `SHA256SUMS`). The
   Nightly part takes a few hours, mostly for `cargo-mutants`.
