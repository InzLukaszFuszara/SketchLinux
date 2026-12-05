# SketchLinux

**A free 3D sketching program for Linux, built around Bézier curves.**
SketchLinux takes the friendly, "draw it and it is 3D" feel of SketchUp and puts curves first:
you draw Bézier curves on tiltable sketch planes, weave them into a 3D mesh, densify it and
sculpt it with soft, falloff-based deformations — all in a native GNOME application rendered
with Vulkan and extensible with Ruby.

> **Status: planning.** There is no usable code yet. See [ROADMAP.md](ROADMAP.md) for the plan,
> the milestones and the exact mathematical definitions used throughout the project.

---

## Features (planned)

- **Percent-offset sketch planes** — a plane is defined by a vector given as percentage offsets
  of its coordinates relative to the default X axis. The default — `0 % X, 0 % Y, 0 % Z` — is
  the **floor plan**, and offsets tilt away from it: `0 % X, 0 % Y, 100 % Z` gives a 45° slope
  rising towards +X, `-100 % X, -100 % Y, 0 % Z` the vertical *Front* plane. The resulting angles
  are always shown next to the inputs.
- **Bézier curve tools** — pen and edit tools, corner/smooth/symmetric anchors, shape-preserving
  **point insertion** anywhere on a curve, snapping and typed measurements.
- **Inkscape-class plane editing** — Spiro, B-Spline and freehand pencil, parametric shapes,
  text to curves; join/break/simplify nodes, nodes at extrema, **node sculpting** with soft
  falloff; 2D Booleans, offset, stroke to path; non-destructive curve effects (interpolate,
  fillet, bend, envelope, pattern along path, rotate copies, power stroke, roughen); align and
  distribute, clones, reference images with **trace bitmap** and Match Photo. Tools made for
  weaving: **equalise point counts**, **align start points**, show point order and direction.
- **Weaving** — orbit the view on a trackball sphere, select curves, and SketchLinux connects the
  points that lie **closest to each other** on neighbouring curves with straight 3D lines,
  producing a quad/triangle mesh. The mesh remembers its source curves and can be re-woven.
  **Density** is set along the curves (spacing, point count or curvature-adaptive) and across them
  (intermediate rows, linear or smooth), with local multipliers; **accuracy** is controlled by
  chordal, welding, edge-length, planarity and angular tolerances, and every weave reports its
  maximum deviation from the curves.
- **One selection model for the whole program** — the same rules in 2D sketching, curves,
  weaving, meshes, sculpting, solids, material painting, export and Ruby. Pick anything inside a
  **section slab** of a given **depth**, oriented by a percent-offset vector (on a flat sketch it
  becomes a band); rotate and move the slab, or step it through the model, and the **selection
  is kept and accumulated** with the add / subtract / toggle / intersect operators. A selection
  is never lost by orbiting, switching tools or planes; its history can be edited and
  recomputed, it has its own undo, carries an optional soft falloff, and can be saved as a
  static or live **named selection set** usable by every tool.
- **Densification** — resample curves (uniform, arc-length, curvature-adaptive) or subdivide the
  mesh (midpoint, Loop, Catmull-Clark).
- **Soft-selection sculpting in rotated space** — move, rotate, scale or inflate a selection
  inside a coordinate frame rotated by another percent-offset vector. The change is **sharp and
  full-strength in the centre** of the selection and **fades softly towards its edges**
  (smoothstep, cosine, Gaussian, linear or a custom Bézier falloff).
- **SketchUp-style speed** — coloured inferences, construction lines (Tape Measure, Protractor),
  **Push/Pull**, **Follow Me**, groups and **components**, tags, outliner, **scenes**, styles and
  sun shadows.
- **Fusion 360-style precision** — **sketch constraints** (tangent, G2, parallel, symmetric…),
  **driving dimensions**, **user parameters** with expressions (also inside POV fields),
  construction planes and an editable **history timeline** (optional; direct modelling remains
  the default).
- **Form mode and solids** — subdivision cage editing with creases, Loft, Revolve, Sweep, Shell,
  Fillet, Chamfer and Boolean operations.
- **POV patterns** — copy a curve onto planes with interpolated percent-offset vectors, mirror
  across POV planes, twist and bend by interpolating the deformation frame.
- **Section planes and analysis** — POV-defined cuts, zebra stripes, curvature map, draft angle,
  watertightness check and repair before 3D printing.
- **Ruby scripting** — extensions add menus, tools and generators through the `sketchlinux` gem,
  with naming close to the SketchUp Ruby API for easy porting.
- **3D printing, including multi-material** — printer profiles, printability checks with
  one-click repair, orientation and part splitting; assign materials to bodies, **paint them onto
  faces** or use modifier volumes; overlaps are resolved by material priority; colours are mapped
  to the printer's tools (extruders, MMU/AMS slots). Export as **3MF with the Materials and
  Production extensions**, slicer-friendly 3MF metadata, one STL per material with a manifest,
  AMF or OBJ+MTL, and optionally open or slice the result in an installed slicer.
- **Import/export** — SVG, DXF, glTF 2.0, OBJ, STL, PLY, 3MF, AMF (STEP/IGES planned after 1.0).
- **Bilingual interface** — English and Polish.
- **AppImage** — one file, runs on most modern Linux distributions.

## How it works — in four steps

```
 1. Choose a plane          2. Draw curves           3. Weave                 4. Sculpt
    POV (0 %, 0 %, 100 %)      ╭──╮   ╭──╮              ●──●──●──●               soft selection
         ╱                     │  ╰───╯  │              │╲ │╲ │╲ │          r_in: full strength
        ╱  45°                 ╰─────────╯              ●──●──●──●          r_out: fades to zero
   ────●──────► X              + add points             nearest points       in the rotated frame
                                                        joined in 3D
```

The precise definitions (percent-offset vectors, plane basis, weaving algorithm, falloff
formula) are in [ROADMAP.md → Core concepts](ROADMAP.md#core-concepts-and-mathematics).

## Technology

| Area        | Choice                                                    |
|-------------|-----------------------------------------------------------|
| Language    | Rust                                                      |
| Scripting   | Ruby (out-of-process, JSON-RPC over stdio) — also the BDD test driver |
| UI          | GTK 4 + libadwaita (GNOME)                                |
| Rendering   | Vulkan (`ash`)                                            |
| Native extensions | Rust → Ruby (`magnus` + `rb-sys`), same geometry crates as the program |
| Tests       | BDD with Cucumber/Gherkin (Rust `cucumber` crate, Ruby `cucumber` gem), unit and property tests, **independent mathematical verification** (pure-Ruby exact oracle, differential, metamorphic and mutation tests) |
| i18n        | GNU gettext — English and Polish                          |
| Packaging   | AppImage                                                  |

## System requirements (target)

- x86_64 Linux with glibc ≥ 2.35 (Ubuntu 22.04, Fedora 38, Debian 12 or newer)
- GPU and driver with **Vulkan 1.2** (Mesa RADV/ANV/NVK or the NVIDIA proprietary driver)
- Wayland or X11; best experience on GNOME 45+
- Ruby ≥ 3.3 for scripting (bundled in the "full" AppImage)

## Getting started

### Running the AppImage (once releases exist)

```bash
chmod +x SketchLinux-x86_64.AppImage
./SketchLinux-x86_64.AppImage
```

The interface language follows your system locale. To force one:

```bash
LANGUAGE=pl ./SketchLinux-x86_64.AppImage   # Polski
LANGUAGE=en ./SketchLinux-x86_64.AppImage   # English
```

### Building from source

Dependencies (Fedora names; Debian/Ubuntu equivalents in `docs/building.md`):

```bash
sudo dnf install rust cargo gtk4-devel libadwaita-devel vulkan-loader-devel \
                 vulkan-validation-layers glslc gettext ruby ruby-devel
```

Build and run:

```bash
git clone https://github.com/InzLukaszFuszara/SketchLinux.git
cd SketchLinux
cargo run --release -p sketch-app
```

Run the tests:

```bash
cargo test --workspace            # unit and property tests
cargo build                       # the BDD suite drives this binary
bundle exec cucumber              # main BDD suite: real program driven through the Ruby API
cargo test --test bdd             # fast Rust runner on the core crates (@core scenarios)
bundle exec rake verify:math      # independent mathematical verification of all shapes
SKETCHLINUX_BIN=./SketchLinux-x86_64.AppImage bundle exec cucumber   # test the AppImage itself
```

Build the AppImage:

```bash
./packaging/appimage/build.sh     # produces SketchLinux-x86_64.AppImage
```

## Scripting with Ruby

Extensions are ordinary Ruby files using the `sketchlinux` gem:

```ruby
require "sketchlinux"

SketchLinux.extension "Lofted vase" do
  menu _("Extensions/Lofted vase") do |doc|
    ground = doc.planes.floor_plan                                  # default plane, POV (0, 0, 0)
    rings = [1.0, 1.4, 0.8, 1.2].each_with_index.map do |r, i|
      ground.curves.add_circle(center: [0, 0], radius: r).tap { |c| c.translate(z: i) }
    end
    mesh = doc.weave(rings, monotonic: true)
    mesh.densify(method: :catmull_clark, levels: 1)
  end
end
```

Place extensions in `~/.local/share/sketchlinux/extensions/` or install them from
*Preferences → Extensions*. The API reference will live in `docs/ruby-api/`.

### Fast scripts with native Rust extensions

Heavy geometry should not run in Ruby loops. The gem contains a native Rust extension,
`SketchLinux::Native`, built from the same crates as the program, so results are identical and
computed at native speed (the GVL is released during long calls). Large meshes travel to the
program as packed binary arrays instead of JSON:

```ruby
pts  = SketchLinux::Native::Bezier.sample_many(curves, chordal_tolerance: 0.01)
mesh = SketchLinux::Native::Weave.preview(pts, h_across: 2.0)
doc.meshes.add_packed(mesh.vertices_f64, mesh.faces_u32)
```

When a script is slow, profile it and move the hot loop into Rust: run
`rake sketchlinux:new_native_extension` for a template that builds your own native extension
against the `sketch-core` crate.

## Mathematical verification

Every shape SketchLinux creates — planes, curves, offsets, Booleans, woven meshes, deformations,
slabs, solids — is checked **independently of the program and of the BDD tests** by
`verification/`: a pure-Ruby reference implementation written from the formulas in
[ROADMAP.md](ROADMAP.md#core-concepts-and-mathematics), using exact rational arithmetic where
possible. It checks closed-form results, invariants (unit normals, manifold meshes, Euler
characteristic, area identities), compares the Rust implementation with the reference on
thousands of random inputs, and applies metamorphic tests (rotating, moving or scaling the input
must transform the output the same way). Mutation testing and fuzzing run nightly.

## Behaviour-driven development

Every feature is first described as a scenario in `features/`, for example:

```gherkin
Feature: Weaving curves into a mesh

  Scenario: Two parallel lines become a strip of quads
    Given a straight curve from (0, 0, 0) to (4, 0, 0) with 5 points
    And a straight curve from (0, 1, 0) to (4, 1, 0) with 5 points
    When I select both curves and weave them
    Then the mesh should have 10 vertices and 4 quad faces
    And every edge between the curves should connect nearest points
```

The scenarios are executed by **Ruby step definitions that use the public `sketchlinux` gem** to
control the real program started in head-less mode — the same API that extensions use.
So every feature is tested end-to-end and, at the same time, proves that it is scriptable:

```ruby
When("I select both curves and weave them") do
  @mesh = doc.weave(doc.curves.to_a, monotonic: true)
end

Then("the mesh should have {int} vertices and {int} quad faces") do |v, f|
  expect(@mesh.vertices.count).to eq(v)
  expect(@mesh.faces.count { _1.quad? }).to eq(f)
end
```

Steps may not bypass the API: if a test needs something the API cannot do, the API gets
extended. Tags such as `@undoable`, `@persist`, `@i18n` and `@render` additionally check undo,
save/reopen, both UI languages and rendered output (Vulkan on Mesa lavapipe in CI).

Pull requests that add behaviour must add or update scenarios and the Ruby API they use.

## Contributing

Contributions are welcome — code, translations, icons, documentation and bug reports.

- Code, comments, commit messages and documentation are written in **English**.
- UI strings must be translatable (gettext) and need both an English and a **Polish** entry.
- Run `cargo fmt`, `cargo clippy --all-targets -- -D warnings` and all tests before opening a PR.
- Add an SPDX licence header to every new file (`reuse lint` must pass).
- See [ROADMAP.md](ROADMAP.md) for what is being worked on; milestone issues are labelled `M0` … `M10` (including `M3.2`, `M3.5`, `M7.5` and `M9.5`).

## Licence

- **Code:** [GNU General Public License v3.0 or later](https://www.gnu.org/licenses/gpl-3.0.html)
  (`GPL-3.0-or-later`).
- **Geometry crates used by the native Ruby extension** (`sketch-core`, `sketch-solver`,
  `sketch-ops`) and the **Ruby API gem** with its native extension: `LGPL-3.0-or-later`, so
  third-party extensions may choose their own licence.
- **Assets** (icons, cursors, sample models) and **documentation:**
  [Creative Commons Attribution-ShareAlike 4.0](https://creativecommons.org/licenses/by-sa/4.0/)
  (`CC-BY-SA-4.0`); CC BY 4.0 and CC0 contributions are also accepted.
- Dependencies must be GPL-3.0-compatible; this is checked in CI with `cargo-deny`.

SketchLinux is an independent project and is not affiliated with or endorsed by Trimble Inc.,
the owner of the SketchUp trademark, or by Autodesk, Inc., the owner of the Fusion 360 trademark.
These names are used only to describe comparable features.
