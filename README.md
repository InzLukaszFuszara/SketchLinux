# SketchLinux

[![CI](https://github.com/InzLukaszFuszara/SketchLinux/actions/workflows/ci.yml/badge.svg)](https://github.com/InzLukaszFuszara/SketchLinux/actions/workflows/ci.yml)
[![Nightly](https://github.com/InzLukaszFuszara/SketchLinux/actions/workflows/nightly.yml/badge.svg)](https://github.com/InzLukaszFuszara/SketchLinux/actions/workflows/nightly.yml)

**A free 3D sketching program for Linux, built around Bézier curves.**

Draw Bézier curves on tiltable sketch planes, weave them into a 3D mesh, densify and sculpt it,
turn it into solids and print it in several materials — in a native GNOME application rendered
with Vulkan and scriptable in Ruby.

> **Status: early development.** Milestone M3 is in place:
> - sketch planes placed in the document's unit, turned by angles and sized, and construction planes;
> - a tool frame with Move, Rotate, Scale, Mirror and Array;
> - section slabs and section planes with five display modes and a see-through pass;
> - editing groups and components in place;
> - a component library, and export to MuJoCo (MJCF);
> - an installer for Windows.
>
> It builds on M2 and M1:
> - M2: real `.skl` documents with autosave and crash recovery, undo of every edit, a timeline
>   of features, groups, components and tags in an outliner, and one selection model;
> - M1: a GNOME window with a ribbon, a navigation cube with 26 views, GPU picking, light and
>   dark themes, in English or Polish.
>
> Latest pre-release: **[0.3.4](https://github.com/InzLukaszFuszara/SketchLinux/releases)**
> ([notes](docs/releases/0.3.4.md)); next: [0.3.5](docs/releases/0.3.5.md).
> The headless JSON-RPC mode drives everything from Ruby, and the BDD, Rust and mathematical
> verification suites run in CI. Plan and normative mathematics: **[ROADMAP.md](ROADMAP.md)**;
> executable scenarios: [`features/`](features/).

![A table document with its outliner and the parametric timeline](design/screenshots/m3-table-timeline-outliner-en.png)

![The Select tab, the selection history and the query dialog, dark style, in Polish](design/screenshots/m3-dark-select-query-pl.png)

![SketchLinux with the ribbon, the navigation cube and the inspector](design/screenshots/m3-shell-en.png)

![The dark theme with the command palette, in Polish](design/screenshots/m3-dark-palette-pl.png)

![Section display modes: Off, Highlight, X-ray, Cut, and Isolate](design/screenshots/m3-section-modes.png)

![The Plane tab with position, angles and the plane gizmo, dark style, in Polish](design/screenshots/m3-dark-plane-pl.png)

![Cut out on the Modify tab: the slices of two columns in the section](design/screenshots/m3-cut-out-en.png)

## How it works

```
 1. Choose a plane         2. Draw curves          3. Weave                4. Sculpt
    POV (0 %, 0 %, 100 %)     ╭──╮   ╭──╮             ●──●──●──●              soft selection
         ╱                    │  ╰───╯  │             │╲ │╲ │╲ │         r_in: full strength
        ╱  45°                ╰─────────╯             ●──●──●──●         r_out: fades to zero
   ────●──────► X             + add points            nearest points      in the rotated frame
   floor plan = (0, 0, 0)                             joined in 3D
```

## Features (planned)

- **Planes by position and angles** — the floor plan is the default; the plane's origin is
  typed as lengths in any unit (or in percent of the scale of 100 %: `0; 0; 100` → 100 mm up
  when 100 % = 100 mm) and the plane is turned by angles about the world axes (`90; 0; 0` →
  Front plane), in degrees or radians. Type them in the ribbon or the Measurements box.
- **Ribbon** with UTF-8 symbol buttons, captions and tooltips (View, Plane, Section, Select and Modify tabs).
- **Zoom in and out** towards the cursor (wheel) or the view centre (`+`/`−`, ribbon), zoom extents.
- **Metric and US units** — mm, cm, m, in, ft; type lengths in any unit (`2,5 cm`, `3' 6"`,
  `1 1/2 in`), shown in your unit with a decimal comma in Polish.
- **Bézier curves** with SketchUp-style inferences, and **Inkscape-class 2D editing**: Spiro,
  B-Spline, pencil, node tools, simplify, 2D Booleans, offset, non-destructive effects, tracing.
- **Weaving** — nearest points of neighbouring curves joined in 3D, with **density** (along and
  across curves) and **accuracy** (chordal, welding, edge, planarity, angle tolerances) and a
  deviation report.
- **3D object in the main window** — orbit it on a **quaternion trackball** around the point under
  the cursor (no gimbal lock), navigation cube with smooth slerp transitions, turntable option.
- **Section display modes** — Off, Highlight, X-ray, Cut and Isolate: the slab's inside and the
  operation in progress are **highlighted within the object**, with section outlines and caps;
  section planes and slicing the model into them; **Cut out** of what lies in the section.
- **One selection model everywhere** — window/crossing, lasso, paint, query, **section slabs with
  depth**; the selection is kept while rotating slabs, views, tools and planes; editable history,
  own undo, live selection sets.
- **Modelling tools in the same percent-offset frame** — Extrude (also oblique), Push/Pull,
  Revolve, Sweep, Loft, Move/Rotate/Scale, Mirror, Array, Shell, Draft, Split and deformers take
  their direction, axis or plane from one tool frame set like a sketch plane; picking a face
  shows its POV as numbers.
- **Sculpting in the same frame** — sharp in the centre of the selection, soft at its edges.
- **Fusion 360-style precision** — constraints, driving dimensions, user parameters, optional
  history timeline; Push/Pull, Follow Me, Loft, Revolve, Fillet, Booleans, Form mode.
- **3D printing, multi-material** — printability checks and repair, painted materials, 3MF with
  materials, STL per material, slicer hand-off.
- **Designed for people** — GNOME HIG and libadwaita, a context bar that tells you the next step,
  typed values everywhere, undo instead of confirmations, adaptive layout for tablets and pens,
  full keyboard and screen-reader support, usability-tested with real users every milestone.
- **Ruby scripting** accelerated by native Rust extensions; **English and Polish** UI;
  **AppImage** for Linux and an **installer for Windows**.

## Technology

Rust · GTK 4 + libadwaita · Vulkan (`ash`) · Ruby (JSON-RPC, native extensions via `magnus` +
`rb-sys`) · gettext · AppImage · Inno Setup (Windows). Details: [ROADMAP § 4](ROADMAP.md#4-architecture-and-technology),
UI and UX rules: [ROADMAP § 5](ROADMAP.md#5-user-interface-and-experience).

**Requirements (target):** x86_64 Linux, glibc ≥ 2.35, Vulkan 1.2 driver, Wayland or X11
(GNOME 45+ recommended), Ruby ≥ 3.3 (bundled in the full AppImage); or 64-bit Windows 10/11
with a Vulkan driver.

## Getting started

```bash
# run a release from https://github.com/InzLukaszFuszara/SketchLinux/releases
# (LANGUAGE=pl or LANGUAGE=en forces the UI language)
chmod +x SketchLinux-0.3.5-x86_64.AppImage && ./SketchLinux-0.3.5-x86_64.AppImage   # AppImage
# Windows: run SketchLinux-<version>-x86_64-setup.exe
gem install sketchlinux-0.1.0-x86_64-linux.gem                     # Ruby scripting gem

# build (Fedora package names; other distributions in BUILDING.md)
sudo dnf install rust cargo gtk4-devel libadwaita-devel vulkan-loader-devel \
                 vulkan-validation-layers glslc gettext ruby ruby-devel
git clone https://github.com/InzLukaszFuszara/SketchLinux.git && cd SketchLinux
cargo run --release -p sketch-app

# open or upgrade a document (format: docs/file-format.md)
cargo run --release -p sketch-app -- table.skl
cargo run --release -p sketch-app -- --migrate old.skl new.skl

# render without a window
cargo run -p sketch-app -- --render=vase.png --mode=X-ray --slab-height=55 --slab-depth=16

# test (Ubuntu: also libvulkan-dev mesa-vulkan-drivers; then `bundle install`)
scripts/fetch-mujoco.sh           # once: MuJoCo for the physics tests
cargo test --workspace            # unit, property, Rust BDD (@core) and physics (@mujoco) tests
bundle exec rake bdd              # BDD: the real program driven through the Ruby API (en + pl)
bundle exec rake verify:math      # independent mathematical verification
bundle exec rake i18n:check       # translations complete

# benchmarks, gems, fuzzing
bundle exec rake bench            # criterion + native-vs-Ruby targets
cargo bench -p sketch-doc         # selection: rubber band over 1 M faces
bundle exec rake gem:build        # precompiled gem for this platform + source gem in pkg/
cd fuzz && cargo +nightly fuzz run parse_pov   # also parse_length, plane_section, camera,
                                               # skl_loader, selection_query

# package
./packaging/appimage/build.sh
./packaging/windows/build.sh      # Windows installer, in an MSYS2 UCRT64 shell (packaging/windows/README.md)
```

## Scripting

```ruby
require "sketchlinux"

SketchLinux.extension "Lofted vase" do
  menu _("Extensions/Lofted vase") do |doc|
    rings = [1.0, 1.4, 0.8, 1.2].each_with_index.map do |r, i|
      doc.planes.floor_plan.curves.add_circle(center: [0, 0], radius: r).tap { |c| c.translate(z: i) }
    end
    doc.weave(rings, monotonic: true).densify(method: :catmull_clark, levels: 1)
  end
end
```

What works today (M2) — documents, selection and the timeline
([selection queries](docs/selection-queries.md)):

```ruby
SketchLinux.connect
doc = SketchLinux.active_document
box = doc.add_box(size: [40, 30, 20])
doc.selection.query("face.normal.z > 0.9")        # the top face
doc.selection.query("edge.length < 25 mm", operator: :add)
doc.selection.history.size                        # => 2; disable_step(0) recomputes
SketchLinux::SelectionSet.create("Small edges", query: "edge.length < 25 mm")  # live set
doc.undo                                          # model undo; selection steps undo apart
doc.timeline.features.map(&:label)                # => ["Add body"]
doc.save("box.skl")
```

Extensions live in `~/.local/share/sketchlinux/extensions/`. Heavy geometry belongs in
`SketchLinux::Native` (Rust, same crates as the program); `rake sketchlinux:new_native_extension`
creates your own native extension.

## Quality

- **BDD:** every feature starts as a scenario in [`features/`](features/); Ruby steps drive the real
  program **only through the public API**, so every feature is also proven scriptable. Tags add
  undo, save/reopen, both languages and rendering checks.
- **Mathematical verification:** an independent pure-Ruby oracle with exact arithmetic checks every
  shape — closed-form results, invariants, differential and metamorphic tests, mutation testing and
  fuzzing — separately from the program and from BDD.

- **Usability:** design review in every PR and a usability test with real users every milestone.

See [ROADMAP § 6](ROADMAP.md#6-quality).

## Contributing

Code, comments, commits and docs in **English**; every UI string translatable with **English and
Polish** entries; `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, all test suites and
`reuse lint` must pass; behaviour changes come with scenarios, UI changes with a mockup or
screenshots (light and dark, English and Polish). Milestones `M0`–`M14` are labels
on issues.

## Licence

**GPL-3.0-or-later**; geometry crates and the Ruby gem with its native extension
**LGPL-3.0-or-later**; assets and documentation **CC BY-SA 4.0**. Dependencies must be
GPL-3.0-compatible ([details](ROADMAP.md#10-licensing)).

SketchLinux is independent and not affiliated with Trimble (SketchUp), Autodesk (Fusion 360) or
the Inkscape project; these names only describe comparable features.
