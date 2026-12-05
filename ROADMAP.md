# SketchLinux Roadmap

This document describes the planned path from an empty repository to SketchLinux 1.0 and beyond.
It is a living document: milestones are re-ordered or split when development reveals something new,
and every change to scope is made through a pull request that edits this file.

- **Status:** planning (no code yet)
- **Language of code, comments, commits and documentation:** English
- **User interface languages:** English (`en`) and Polish (`pl`) from the very first release
- **Licence:** code under GPL-3.0-or-later, assets under Creative Commons (see [Licensing](#licensing-policy))

---

## Table of contents

1. [Vision](#vision)
2. [Guiding principles](#guiding-principles)
3. [Core concepts and mathematics](#core-concepts-and-mathematics)
4. [Technology stack](#technology-stack)
5. [Repository layout](#repository-layout)
6. [Development process (BDD)](#development-process-bdd)
7. [Milestones](#milestones)
8. [Post-1.0 ideas](#post-10-ideas)
9. [Licensing policy](#licensing-policy)
10. [Risks and open questions](#risks-and-open-questions)

---

## Vision

SketchLinux is a native Linux 3D sketching program in the spirit of SketchUp, but built around
**Bézier curves instead of push/pull faces**. The user:

1. picks a **sketch plane**, defined by a vector given as **percentage offsets of its coordinates
   relative to the default X axis**;
2. draws **Bézier curves** on that plane, and adds extra points to them whenever needed;
3. orbits the scene on a **trackball sphere** and selects several curves;
4. lets SketchLinux **weave** them: the points lying closest to each other on the selected curves
   are joined with straight 3D lines, producing a **3D mesh**;
5. **densifies** the mesh where more detail is needed;
6. **sculpts** the mesh inside a space rotated by another percent-offset vector, with a deformation
   that is **sharp (full strength) in the centre of the selection and soft at its edges**;
7. extends everything with **Ruby scripts**.

SketchLinux ships as a single **AppImage**, renders with **Vulkan** and looks and behaves like a
proper **GNOME** application.

On top of this curve-first core, SketchLinux borrows the **speed of SketchUp** (inferences,
Push/Pull, Follow Me, components, scenes, styles) and the **precision of Fusion 360**
(constraints, driving dimensions, user parameters, an editable history timeline, solid operations,
subdivision "Form" modelling, analysis and manufacturing-oriented export).

### Feature parity map

| Capability                         | SketchUp | Fusion 360 | SketchLinux milestone |
|------------------------------------|:--------:|:----------:|-----------------------|
| Inferences / smart snapping        | ✔        | partial    | M3                    |
| One selection model for all tools: section slabs with depth, operators, history, live sets | partial | partial | M4 |
| Spiro / B-Spline / freehand pencil (Inkscape) | – | partial | M3.2                  |
| Node join/break/simplify, node sculpting (Inkscape) | – | partial | M3.2            |
| 2D path Booleans, offset, stroke to path (Inkscape) | partial | ✔ | M3.2              |
| Non-destructive path effects (Inkscape LPE) | – | –          | M3.2                  |
| Reference images, trace bitmap, Match Photo | ✔ (photo) | ✔ (canvas) | M3.2         |
| Construction lines and points      | ✔        | ✔          | M3                    |
| Construction planes                | –        | ✔          | M2 (+ POV planes)     |
| Sketch constraints, driving dimensions | –    | ✔          | M3.5                  |
| User parameters and formulas       | –        | ✔          | M3.5                  |
| Groups, components, tags, outliner | ✔        | ✔          | M4                    |
| Editable history timeline          | –        | ✔          | M4                    |
| Weaving curves into meshes         | –        | –          | M5 (unique)           |
| Subdivision "Form" modelling, creases | –     | ✔ (T-Splines) | M6                 |
| Soft-selection sculpting in POV space | –     | partial    | M7 (unique)           |
| Section planes                     | ✔        | ✔          | M7                    |
| Push/Pull, Follow Me               | ✔        | (Extrude/Sweep) | M7.5             |
| Loft, Revolve, Sweep, Shell, Fillet, Boolean | partial | ✔   | M7.5                  |
| Ruby API                           | ✔        | – (Python) | M8                    |
| Scenes, styles, sun shadows        | ✔        | partial    | M9                    |
| Surface analysis, watertightness check | –    | ✔          | M9                    |
| 3MF / DXF / STEP exchange          | partial  | ✔          | M9 / post-1.0         |
| Technical drawings (LayOut / Drawings) | ✔    | ✔          | post-1.0              |
| Assemblies and joints              | –        | ✔          | post-1.0              |
| 3D-print preparation and repair    | partial (ext.) | ✔    | M9.5                  |
| Multi-material painting and 3MF materials | – | partial   | M9.5                  |
| Manufacturing (CAM paths)          | –        | ✔          | post-1.0              |

## Guiding principles

- **Curves are the source of truth.** Meshes remember which curves (and which curve parameters)
  they were woven from, so editing a curve can re-weave the mesh.
- **Numbers over gizmos when precision matters.** Every interactive tool also accepts typed values
  (SketchUp-style "Measurements" box), including percent-offset vectors.
- **Behaviour first.** Every user-visible feature starts life as a Gherkin scenario.
- **Deterministic geometry.** The same input always gives the same mesh (stable ordering, no
  hash-map iteration order in geometry code), so tests and scripts are reproducible.
- **Free software all the way down.** Only GPL-3.0-compatible dependencies; only Creative Commons
  (or more permissive) assets.
- **Bilingual from day one.** No string reaches the UI without going through the translation layer.
- **Shapes are proven, not just clicked.** The geometry of every shape is verified mathematically
  by an independent reference implementation, separately from the program and its BDD tests.
- **Fast scripts through native code.** Performance-critical script work runs in native Rust
  Ruby extensions built from the same crates as the program, not in pure Ruby loops.

---

## Core concepts and mathematics

These definitions are normative: tests, the UI and the Ruby API all use them.

### 1. Percent-Offset Vector (POV)

A POV is a triple of percentages `p = (pₓ, p_y, p_z)` describing how far a direction is shifted
away from the default X axis `x̂ = (1, 0, 0)`:

```
v = x̂ + p / 100 = (1 + pₓ/100,  p_y/100,  p_z/100)
n = v / |v|                         (unit direction)
```

Rules:

- `|v| < ε` (e.g. `(-100, 0, 0)`) is invalid; the UI refuses it and explains why.
- Percentages are unbounded (`250 %` is legal); the UI shows the resulting tilt angles next to
  the inputs so the user always sees what a POV means.
- Named presets (*Floor plan*, *Front*, *Right*, …) are just stored POVs.

### 2. Sketch plane — the floor plan is the default

The world is **Z-up** (like SketchUp). The **default plane of the program is the floor plan**
(the XY ground plane, normal `ẑ`): new documents open with it active, and it corresponds to the
**zero POV** `(0 %, 0 %, 0 %)`. Percent offsets therefore always mean *"tilt away from the floor
plan"*.

To achieve this, the POV direction `n` is read in the **plan frame**, in which the default X axis
stands for the floor normal. The fixed rotation `Q` (−90° about Y) maps `x̂ → ẑ`:

```
m = Q · n = (−n_z, n_y, n_x)                       plane normal
u = normalize(x̂ − (x̂·m) m)                        in-plane "right" axis
    (fallback when m ∥ x̂:  u = sign(m_x) · ŷ)
w = m × u                                          in-plane "up" axis
```

A sketch plane is `(origin o, POV p)`; a 2D point `(s, t)` on it is `o + s·u + t·w`.
On the floor plan `u = x̂`, `w = ŷ`, so plane coordinates equal world X and Y.

| POV `(pₓ, p_y, p_z)` | Plane normal `m`        | Meaning                                         |
|----------------------|-------------------------|-------------------------------------------------|
| `(0, 0, 0)`          | `(0, 0, 1)`             | **floor plan** (default)                        |
| `(0, 0, 50)`         | `(−0.447, 0, 0.894)`    | floor tilted ≈26.6°, rising towards +X          |
| `(0, 0, 100)`        | `(−0.707, 0, 0.707)`    | floor tilted 45°, rising towards +X             |
| `(0, 100, 0)`        | `(0, 0.707, 0.707)`     | floor tilted 45°, rising towards −Y             |
| `(−100, −100, 0)`    | `(0, −1, 0)`            | *Front* (vertical XZ plane, facing −Y)          |
| `(−100, 0, −100)`    | `(1, 0, 0)`             | *Right* (vertical YZ plane, facing +X)          |
| `(−100, 0, 0)`       | —                       | invalid (zero-length vector)                    |

Every orientation is reachable and the only degenerate input is the zero-length vector.

### 3. Rotated space (POV frame)

The same POV also defines a **rotated coordinate frame** used by the deformation tools:
`R(p)` is the minimal rotation (Rodrigues formula) that maps `x̂` onto `n`. The frame axes are
`R·x̂ = n`, `R·ŷ` and `R·ẑ`. Moving "along X in the rotated space" therefore means moving along `n`;
with the zero POV the rotated space equals the world axes. (For `n = −x̂` the rotation is the
180° turn about `ẑ`.) Tools that work relative to a plane can alternatively use the **plane
frame** `(u, w, m)` of §2.

### 4. Curves

- Piecewise **cubic Bézier splines** stored in plane coordinates `(s, t)` plus a plane reference,
  so a curve can be moved to another plane by changing one POV.
- Anchor types: *corner*, *smooth* (collinear handles), *symmetric*.
- **Adding a point** splits a segment at parameter `t` with de Casteljau subdivision, which
  **keeps the curve shape exactly**. Points can also be appended at either end.
- Extra **weave points**: markers placed on a curve at parameter `t` that do not change its shape
  but take part in weaving (see below).

### 5. Weaving (curves → 3D mesh)

#### 5.1 Input

An **ordered** list of curves `C₁ … C_k` (selection order, or automatic ordering by centroid along
the view direction). Each curve contributes a point list built from its anchors, its weave points
and the samples generated by the **density** settings (5.2). If a **selection** (§12, e.g. built
with section slabs) contains points of the curves, only the selected points take part, so a
mesh can be woven from just a region of the curves.

#### 5.2 Density

Density decides **how many points and rows** the mesh gets. It is set in two directions:

- **Along the curves** — one of:
  - *target spacing* `h_along` (e.g. 2 mm): each curve is resampled by arc length so that
    neighbouring points are at most `h_along` apart;
  - *fixed count* `N` points per curve (the same `N` on every curve, see M3.2 "equalise");
  - *curvature-adaptive*: spacing shrinks where the curve bends, `h(t) = clamp(c / κ(t), h_min, h_max)`;
  - *original points only*: anchors and weave points, no extra samples.
- **Across the curves** — *target spacing* `h_across`: when two neighbouring curves are farther
  apart than `h_across`, `m = ceil(gap / h_across) − 1` **intermediate rows** are inserted.
  Their points are interpolated between the matched points of the neighbouring curves, linearly
  or with a Catmull-Rom spline through the matched points of up to four neighbouring curves
  (smooth surface instead of flat strips).
- **Local density multipliers**: a selected region (any selection or selection set, §12) can get a factor
  (×0.5 … ×8) on both spacings, so detail goes only where it is needed.

Density is shown before weaving as a preview of points and rows with the expected vertex and
face count, and can be changed later on the mesh's timeline feature (re-weave).

#### 5.3 Accuracy

Accuracy decides **how faithfully** the mesh follows the curves; it is a set of tolerances,
all in model units and accepting user-parameter expressions:

- **Chordal tolerance** `ε_chord` (default 0.01 mm): maximum distance between a Bézier segment and
  the straight edges that replace it. For a cubic segment with control points `P₀…P₃` the number
  of sub-intervals needed is
  `n = ceil( sqrt( M / (8 · ε_chord) ) )`, with `M = 6 · max(|P₀ − 2P₁ + P₂|, |P₁ − 2P₂ + P₃|)`;
  the sampler uses `max(n, density-driven count)`, so density can only add points, never lose accuracy.
- **Matching tolerance** `ε_match`: points of neighbouring curves closer than this are treated as
  the **same vertex** (welded), which closes seams and joins curves that touch.
- **Maximum edge length** `L_max`: edges longer than this are refused (with a warning listing
  them) instead of creating long sliver faces.
- **Planarity tolerance** `ε_plan`: a ladder quad is split into two triangles when its two
  diagonals' midpoints are farther apart than `ε_plan`; the split uses the shorter diagonal.
- **Angular tolerance** `α_max`: maximum angle between neighbouring face normals before an
  intermediate row is forced (adds rows only where the surface bends between curves).
- **Numeric precision**: geometry is computed in `f64`; results are snapped to a 1 nm grid before
  storing so that the same input always produces bit-identical meshes.

After weaving an **accuracy report** is shown and stored with the mesh: maximum and mean
deviation from the source curves, number of welded points, refused edges, triangle/quad ratio,
minimum angle and aspect ratio of faces.

Presets: *Draft* (`ε_chord` 0.5 mm, coarse density), *Normal*, *Fine*, *Print*
(`ε_chord` ≤ half the nozzle diameter from the printer profile, M9.5).

#### 5.4 Algorithm

For every consecutive pair of point rows `(Rᵢ, Rᵢ₊₁)` (curves and intermediate rows):

1. Build a k-d tree on the points of `Rᵢ₊₁`; for every point `a ∈ Rᵢ` find the **nearest point**
   `b ∈ Rᵢ₊₁` and create the 3D edge `a–b` (welding when `|a − b| < ε_match`).
2. Do the same in reverse so that no point of `Rᵢ₊₁` is left unconnected.
3. Optional **monotonic mode** (default on): matching is computed with a dynamic-time-warping
   pass so edges never cross; plain nearest-neighbour mode is kept for free-form results.
4. Fill each "ladder rung" quadrilateral (two consecutive points on each curve) with a quad, or
   two triangles when it is non-planar beyond a tolerance.

Options: *close loop* (join `C_k` back to `C₁`), *cap ends*, *closed-curve handling* (tubes).
The resulting mesh stores, per vertex, the source `(curve id, t)` (or, for intermediate rows,
the two neighbouring sources and the blend factor) so that it can be **re-woven** with the same
density and accuracy settings when a curve changes.

#### 5.5 Selection for weaving

Weaving uses the **universal selection model of §12** — the same slabs, operators, history and
named sets as every other tool. Weaving only adds its own defaults:

- selectable kinds offered first: curve anchors, weave points, density samples;
- a slab depth preset **"one row"** (`D = h_across`), so stepping the slab through the model
  picks exactly one row at a time;
- the woven mesh records which selection set it was built from, so re-weaving uses the same
  selection.

### 6. Densification

- **Curve-side densify:** resample the source curves (uniform, arc-length or curvature-adaptive)
  and re-weave. Keeps the link to curves.
- **Mesh-side densify:** midpoint / Loop subdivision for triangles, Catmull-Clark for quads,
  applied to the whole mesh or to a selection; new boundary vertices can be **projected back onto
  their Bézier curves**.

### 7. Soft-selection deformation

The soft falloff is a property of the **universal selection** (§12.8), so the same rule applies to
curve nodes on a plane (M3.2 node sculpting), mesh vertices, and any other selectable points.
Given a selection with centre `c`, an inner (sharp) radius `r_in`, an outer radius `r_out`, a POV
frame `R` and a displacement `Δ` expressed in that frame:

```
dᵢ  = ‖ Rᵀ (xᵢ − c) ‖_A                (distance in the rotated space, A = optional ellipsoid radii)
τᵢ  = clamp((dᵢ − r_in) / (r_out − r_in), 0, 1)
wᵢ  = 1 − f(τᵢ)                         (f = falloff profile, f(0)=0, f(1)=1)
xᵢ' = xᵢ + wᵢ · R · Δ
```

- Inside `r_in` the weight is exactly 1 → the change is **sharp and full-strength in the centre**.
- Between `r_in` and `r_out` the weight fades smoothly → **soft edges**.
- Falloff profiles: smoothstep (default), cosine, Gaussian, linear ("cone"), constant, and a
  **user-drawn Bézier falloff curve**.
- Distance metric: Euclidean in the rotated space (default) or geodesic along the mesh surface.
- Operations: translate, scale and rotate in the POV frame, plus *inflate* along vertex normals.
- When a woven mesh is **re-woven** after its source curves change, sculpted displacements are
  stored per `(curve id, t)` and transferred onto the new vertices, so sculpting is not lost.

### 8. Parametric history and user parameters

- Every modelling operation (plane, curve, constraint, weave, densify, deform, solid operation) is
  a **feature** in an ordered, editable **timeline**. Editing an earlier feature recomputes the
  later ones; a feature that can no longer be computed is flagged, not silently dropped.
- **User parameters** are named values with units (`height = 120 mm`, `tilt = 45 deg`). Any numeric
  field — including POV percentages — accepts an expression, e.g. `pov_y = tilt * 100 / 45`.
- Direct-modelling mode (SketchUp style) is still available: the timeline can be turned off per
  document, and then operations are baked immediately.

### 9. Sketch constraints

- Geometric constraints between curve anchors and segments: coincident, horizontal/vertical
  (relative to the plane basis `u`, `w`), parallel, perpendicular, **tangent (G1)**,
  **curvature-continuous (G2)**, symmetric about a line, equal length, fixed.
- **Driving dimensions**: distance, angle, radius of a fitted arc, Bézier handle length.
- Solved per sketch plane by a damped Newton (Levenberg–Marquardt) solver over the 2D anchor and
  handle coordinates; the UI colours geometry as under-constrained (blue), fully constrained (black)
  or over-constrained (red).

### 10. POV-driven patterns and animation

- **POV array:** copy a curve onto `N` planes whose POV is interpolated between two values
  (e.g. `p_z` from 0 % to 100 % in 10 steps — planes fanning up from the floor plan like the
  pages of a book), then weave the copies — a fast rotated loft.
- **POV interpolation** of a deformation frame over a selection gives twist and bend effects.
- **Mirror / symmetry** across a POV-defined plane, live while drawing and sculpting.

### 11. Print materials and multi-material models

- A **print material** is a document resource: name, display colour, filament/resin type
  (PLA, PETG, ABS/ASA, TPU, PA, PVA, HIPS, resin…), optional density, optional brand, and the
  **tool index** (extruder / AMS slot / MMU channel) it is printed with in a given printer profile.
- Material is assigned at three levels, the most specific one wins:
  **body** (whole solid) → **face region** (painted triangles) → **modifier volume**
  (a closed mesh whose interior overrides the material of whatever it intersects).
- Before export, all bodies of one print job are made **disjoint**: overlapping volumes are
  resolved by Boolean subtraction according to a **material priority** list, so no point of space
  belongs to two materials. An optional **interface overlap** (e.g. 0.1–0.2 mm) can be kept
  between touching materials for better bonding.
- Painted face regions are turned into material volumes either by the slicer (when the target
  format can carry per-triangle materials) or by SketchLinux itself (**region extrusion** to a
  chosen depth) for formats that only carry per-body materials.
- A **printer profile** stores build volume, number of tools, nozzle diameter and minimum
  feature size; it drives the printability checks and the tool-index mapping.
- Faces to paint are chosen with the universal selection (§12): slabs give height bands,
  selection sets keep painted regions editable.

### 12. Universal selection model

One selection model serves **the whole program** — 2D plane editing, curves, weaving, meshes,
sculpting, solids, materials, export and Ruby scripts. Every tool reads the same selection and
every rule below holds everywhere; tools may only add defaults (e.g. weaving's "one row" depth),
never different rules.

#### 12.1 Selectable kinds and stable identity

| Level          | Kinds                                                                                |
|----------------|--------------------------------------------------------------------------------------|
| Plane (2D)     | curve, segment, anchor/node, handle, weave point, density sample, shape, text, construction line/point, reference image, constraint, dimension |
| Mesh           | vertex, edge, face, edge loop, edge ring, boundary, shell                             |
| Object         | body/solid, group, component instance, plane, section plane, slab, modifier volume   |
| Document       | tag, material, selection set, timeline feature, scene                                |

Every element has a **stable identity**: curve points are addressed as `(curve id, t)`, mesh
elements carry their source ids (curves, weave rows, operations), solids use persistent face
naming from the feature that created them. Selections refer to these identities, never to raw
array indices.

#### 12.2 Filters

A single **selection filter bar** (same in every tool, also in the Ruby API) decides which kinds
can be picked: one kind, several kinds, or "auto" (the kind under the cursor with the highest
priority for the active tool). Filters can be saved as presets.

#### 12.3 Pick methods

All methods exist in every context where they make sense, with the same shortcuts:

- **click**; **rubber band** in two modes as in SketchUp — dragged left→right selects elements
  *fully inside* (window), right→left selects elements *touched* (crossing);
- **lasso**, **touch selection** (drag a line across elements, Inkscape), **paint selection**
  (brush with radius);
- **section slab** (12.5): "all in slab", or any other method restricted to the slab;
- **topological**: select connected, edge loop/ring, grow/shrink by one step or by a distance,
  faces within an angle of the picked face;
- **similar**: same kind, tag, material, component definition, length/area within a tolerance;
- **query**: an expression, e.g. `face.area < 1 mm² and material == "Red PLA"`, also from Ruby;
- **all / none / invert** within the active filter.

#### 12.4 Operators

Each pick is combined with the current selection `S` by an operator:

| Operator     | Result          | Default shortcut |
|--------------|-----------------|------------------|
| replace      | `P`             | plain pick       |
| add          | `S ∪ P`         | Shift            |
| subtract     | `S ∖ P`         | Ctrl+Shift       |
| toggle       | `S △ P`         | Ctrl             |
| intersect    | `S ∩ P`         | Alt              |

The operator bar can make any operator **sticky**; when a section slab is active the sticky
operator defaults to **add**, so picks from successive slab positions accumulate.

#### 12.5 Section slab

A section slab is a layer of space between two parallel planes, oriented by a POV exactly like a
sketch plane (§2):

```
slab = (origin o, POV p, depth D, mode)
m    = plane normal of the POV (§2)
δ(x) = m · (x − o)                        signed distance from the slab's mid-plane
inside(x) ⇔ −D/2 ≤ δ(x) ≤ D/2            (mode "centred")
inside(x) ⇔  0   ≤ δ(x) ≤ D               (mode "in front")
```

- Shown as two translucent planes; elements inside are highlighted, everything outside can be
  dimmed or hidden (**isolate slab**). An edge or face counts as inside in *window* mode when all
  its vertices are inside, in *crossing* mode when any part of it is inside.
- **Depth** is typed (or an expression), changed with Ctrl+scroll, or chosen from tool presets.
- The slab is moved and rotated by typing its POV and origin, by its gizmo, by "slab follows
  view" while orbiting, or **stepped through the model** by `D` (slice through).
- In 2D plane editing the slab appears as a **band** — its intersection with the sketch plane —
  so the same tool and the same rules work on a flat sketch.
- Several slabs can be combined in one selection (see 12.6).

#### 12.6 Persistence and selection history

- **A selection is never lost implicitly.** It survives camera orbiting and zooming, view and
  style changes, switching tools, switching the active sketch plane, and **rotating or moving
  the slab**. Only a pick with the *replace* operator, "select none", or deleting the elements
  changes it.
- The **selection history** panel lists every step that built the current selection: method,
  operator, filter, slab (POV, origin, depth), number of elements. Steps can be revisited,
  edited, disabled or deleted, and the selection is **recomputed** from the list.
- Selection steps have their **own undo** (Ctrl+Alt+Z / Ctrl+Alt+Shift+Z), separate from model
  undo so that model history is not cluttered; model undo restores the selection that was
  active when the change was made.

#### 12.7 Named selection sets

- Any selection can be saved as a **named selection set** in the document and the `.skl` file.
- **Static** sets store element identities; **live** sets store their recipe (the selection
  history or a query) and are recomputed when the model changes.
- Sets can be combined with the operators of 12.4 and used as input by **every tool**: weaving
  (§5), local density, densification, soft-selection deformation (§7), Boolean operands,
  material painting (§11), export of a subset, and Ruby scripts.

#### 12.8 Soft selection

Any selection can carry a **soft falloff** (`r_in`, `r_out`, profile, metric — §7). Transform
tools then move unselected elements nearby with the weight `wᵢ`; the falloff is displayed as a
heat map in every context, 2D and 3D.

#### 12.9 Behaviour under edits

- Elements that are **split** (curve split, subdivision, densification) pass their selection to
  all children; elements that are **merged** are selected if any parent was (configurable).
- Elements that **disappear** are listed in a notification and removed from the selection,
  never silently.
- Re-woven meshes and recomputed timeline features keep the selection through stable identity.

#### 12.10 Presentation and scripting

- One colour scheme for selected, pre-highlighted (hover), soft-weighted and slab-inside
  elements in all modes; the status bar shows counts per kind.
- Tools work both ways: *select, then act*, or *act, then select* (the tool asks for a pick).
- Ruby exposes the same model: `doc.selection` (filters, operators, history, slabs, soft
  falloff), `SectionSlab`, `SelectionSet`, `Selection.query`. Formula IDs `[MATH-12.x]` cover
  slab membership and window/crossing tests.

---

## Technology stack

| Area                 | Choice                                                                                 |
|----------------------|----------------------------------------------------------------------------------------|
| Language             | Rust (stable, edition 2024), MSRV pinned in `rust-toolchain.toml`                       |
| UI toolkit           | GTK 4 + libadwaita via `gtk4-rs` / `libadwaita-rs` (GNOME HIG)                          |
| Rendering            | Vulkan 1.2+ via `ash`, memory via `gpu-allocator`, shaders in GLSL → SPIR-V (`shaderc`) |
| Vulkan ↔ GTK         | Off-screen Vulkan rendering exported as dma-buf and shown with `GdkDmabufTexture` (GTK ≥ 4.14); fallback: CPU copy into `GdkMemoryTexture` |
| Maths                | `glam` (f64 for document data, f32 on the GPU)                                          |
| Spatial queries      | `kiddo` (k-d tree)                                                                      |
| Constraint solver    | own Levenberg–Marquardt solver in `sketch-solver`, linear algebra via `nalgebra`        |
| Mesh Booleans        | Manifold library (Apache-2.0) through C bindings; own fallback for simple cases          |
| B-rep / STEP (post-1.0) | OpenCASCADE (LGPL-2.1 with exception, GPL-compatible) through Rust bindings          |
| 3D-print formats     | own 3MF writer/reader (`zip` + `quick-xml`) in `sketch-print`, validated in CI against lib3mf (BSD-2-Clause) and the 3MF Consortium test suite; STL, AMF, OBJ+MTL writers |
| Slicer hand-off      | optional, through the slicer's own CLI or `xdg-open`/Flatpak; no slicer code is bundled  |
| Serialisation        | `serde` + RON (human-readable) / CBOR inside a zip container (`.skl`)                  |
| i18n                 | GNU gettext (`gettext-rs`), `po/en.po`, `po/pl.po`; Ruby side uses the same catalogues  |
| Scripting            | Ruby ≥ 3.3, out-of-process, JSON-RPC 2.0 over stdio; `sketchlinux` Ruby gem              |
| Native Ruby extensions | Rust via `magnus` + `rb-sys`, built with `rake-compiler`, cross-compiled with `rb-sys-dock`; links `sketch-core`, `sketch-solver` and parts of `sketch-ops` |
| Bulk data to/from scripts | binary RPC attachments (packed `f64`/`u32` arrays, MessagePack) and shared memory (`memfd`) for large meshes |
| Math verification    | independent pure-Ruby oracle (`Rational` exact arithmetic, `BigDecimal` for roots/trig), `rantly` property tests in Ruby, `proptest` in Rust, `cargo-mutants`, `cargo-fuzz` |
| BDD                  | primary: `cucumber` gem + RSpec matchers driving the real program through the Ruby API; secondary: `cucumber` crate (Rust) on the core crates; shared `.feature` files |
| Head-less GPU in CI  | Mesa lavapipe (software Vulkan); reference-image comparison for `@render` scenarios     |
| Other tests          | `cargo test`, `proptest` (geometry invariants), `insta` (snapshots), `criterion` (benchmarks) |
| Packaging            | AppImage via `linuxdeploy` + `linuxdeploy-plugin-gtk` + `appimagetool`                  |
| CI                   | GitHub Actions: fmt, clippy, tests, BDD, `cargo-deny`, AppImage artefact                |

The Vulkan loader and GPU drivers are **not** bundled in the AppImage; the host's ICDs are used.

## Repository layout

```
SketchLinux/
├── Cargo.toml                 # workspace
├── crates/
│   ├── sketch-core/           # POV, planes, Bézier, mesh, weaving, deformation (no UI, no GPU)
│   ├── sketch-solver/         # 2D constraint solver, expressions and user parameters
│   ├── sketch-ops/            # solid operations: Push/Pull, Follow Me, Loft, Revolve, Boolean, Fillet
│   ├── sketch-print/          # print materials, printability checks, 3MF/STL/AMF/OBJ export
│   ├── sketch-doc/            # document model, timeline, components, undo/redo, file format
│   ├── sketch-render/         # Vulkan renderer (ash)
│   ├── sketch-scripting/      # JSON-RPC host for Ruby
│   └── sketch-app/            # GTK4/libadwaita application, tools, i18n
├── features/                  # Gherkin .feature files (shared by Rust and Ruby runners)
│   ├── step_definitions/      # Ruby steps — use only the public sketchlinux gem
│   ├── support/               # env.rb (launches the real program), hooks, parameter types
│   └── reference/             # reference images for @render scenarios
├── tests/bdd.rs               # Rust cucumber runner
├── verification/              # independent mathematical verification (no GTK, no Vulkan)
│   ├── oracle/                # pure-Ruby reference implementation of the normative formulas
│   ├── fixtures/              # closed-form expected values (TOML), reviewed by hand
│   └── spec/                  # property, differential and metamorphic tests
├── ruby/
│   ├── sketchlinux/           # the Ruby gem (API client)
│   │   └── ext/sketchlinux_native/   # native Rust extension (magnus + rb-sys)
│   └── extensions/            # bundled example extensions
├── po/                        # en.po, pl.po, POTFILES
├── assets/                    # icons, cursors, sample models (Creative Commons)
├── data/                      # .desktop, AppStream metainfo, GSettings schema
├── packaging/appimage/        # AppImage recipe
└── docs/                      # user guide, developer guide, Ruby API reference
```

## Development process (BDD)

1. A feature starts as a `.feature` file in `features/`, written in English Gherkin.
2. The scenario is reviewed in a pull request **before** implementation.
3. **The Ruby API is the test driver.** Step definitions are written in Ruby
   (`features/step_definitions/*.rb`) and use the public `sketchlinux` gem to control a **real,
   running SketchLinux process** — exactly the way an extension author would. Every feature is
   therefore tested end-to-end *and* proves that the Ruby API can do it (see
   [Ruby API as the BDD driver](#ruby-api-as-the-bdd-driver)).
4. The same `.feature` files are also run by the fast Rust runner (`cargo test --test bdd`)
   against `sketch-core` / `sketch-doc` directly, for quick feedback while developing.
   A small set of `@ui` scenarios drives widgets through an accessibility harness (AT-SPI).
5. A milestone is done when all its scenarios are green **in both runners** in CI, together with
   unit and property tests, the API coverage report shows no gaps, and the **independent
   mathematical verification** of every shape it introduces passes (see below).

### Independent mathematical verification

BDD proves that a feature *behaves* as described; it does not prove that the geometry behind it
is *correct*. Therefore the logic of every shape the program creates (planes, curves, offsets,
Booleans, woven meshes, densification, deformation, slabs, solids, print volumes) is verified
mathematically, **independently of the program, the UI and the BDD suite**.

- **Independent oracle.** `verification/oracle/` is a pure-Ruby reference implementation written
  from the normative formulas in this document — never ported from the Rust code, and preferably
  written by a different contributor than the Rust implementation of the same formula. It uses
  exact `Rational` arithmetic wherever the formula is rational (POV vectors before
  normalisation, Bézier evaluation, de Casteljau, slab membership, polygon areas, orientation
  predicates) and `BigDecimal` with 50 digits for square roots and trigonometry.
- **Formula IDs.** Every normative formula carries an ID (e.g. `[MATH-2.1]` plane normal,
  `[MATH-5.3a]` chordal bound, `[MATH-7.1]` falloff weight). Oracle tests reference these IDs and
  a coverage report lists formulas that are not yet verified; CI fails on gaps for finished
  milestones.
- **Kinds of checks**
  - *Closed-form fixtures* (`verification/fixtures/*.toml`): circle and sphere areas/volumes,
    cylinder volume, Bézier points at given `t`, exact POV normals, offset of a square, stroke
    outline area `L·w`, hand-reviewed numbers with their derivation.
  - *Invariants* (property tests, `rantly` in Ruby, `proptest` in Rust): `|m| = 1`,
    `u ⊥ w ⊥ m` and right-handed; de Casteljau split reproduces the original curve; falloff
    weights lie in `[0, 1]` and decrease monotonically; woven meshes are manifold with the
    expected Euler characteristic (`V − E + F = 2` closed, `0` tube, `1` disc); Boolean areas obey
    `|A ∪ B| = |A| + |B| − |A ∩ B|`; chordal deviation ≤ `ε_chord`; densification never
    increases the deviation from the source curves.
  - *Differential tests*: the Rust implementation (called through the native Ruby extension)
    and the oracle are run on the same random inputs — thousands per CI run with fixed seeds,
    plus a nightly run with fresh seeds; any difference above the declared tolerance fails and
    the input is saved as a regression fixture.
  - *Metamorphic tests*: rotating or translating the input transforms the output identically;
    scaling by `k` scales lengths by `k`, areas by `k²`, volumes by `k³`; reversing curve order
    gives the same mesh up to face orientation; re-weaving unchanged curves is bit-identical.
  - *Hausdorff distance* between generated meshes and analytic surfaces (sphere, cylinder,
    cone, torus) stays within the declared accuracy.
  - *Robust predicates*: floating-point orientation and in-circle tests used by Booleans and
    triangulation are compared with the exact `Rational` oracle on adversarial near-degenerate
    inputs.
  - *Mutation testing* (`cargo-mutants`) on `sketch-core`, `sketch-solver`, `sketch-ops`: mutants
    that survive both the Rust tests and the oracle comparison are tracked as test gaps.
  - *Fuzzing* (`cargo-fuzz`): no panics, NaNs or infinite loops on arbitrary curves and meshes.
- **Runs on its own**: `bundle exec rake verify:math` and `cargo test -p sketch-core` need neither
  GTK, Vulkan nor a running program, and are a required CI job of their own.
- **Expected values in BDD** come from the oracle (or from fixtures) rather than from numbers
  typed into scenarios by hand, whenever the value is not trivially obvious.
- A shape feature is done only when **both** its BDD scenarios **and** its mathematical
  verification pass.

```ruby
# verification/spec/plane_spec.rb
RSpec.describe "[MATH-2.1] plane normal from POV" do
  it "is exact for the presets" do
    expect(Oracle::Plane.normal(pov: [0, 0, 0])).to eq([0, 0, 1])
    expect(Oracle::Plane.normal(pov: [-100, -100, 0])).to eq([0, -1, 0])
  end

  it "matches the native implementation on random POVs" do
    property_of { array(3) { range(-500, 500) } }.check(5_000) do |pov|
      next if Oracle::Pov.degenerate?(pov)
      expected = Oracle::Plane.frame(pov: pov)            # exact / BigDecimal
      actual   = SketchLinux::Native::Plane.frame(pov)    # Rust, sketch-core
      expect(actual).to be_within(1e-12).of_frame(expected)
    end
  end
end
```

### Native Ruby extensions for fast scripts

Ruby is the scripting language, but heavy geometry is not computed in Ruby loops:

- The `sketchlinux` gem ships a **native Rust extension** (`sketchlinux_native`, `magnus` +
  `rb-sys`) built from the **same crates as the program** (`sketch-core`, `sketch-solver`, parts
  of `sketch-ops`). Scripts can therefore compute locally, at native speed and with results
  identical to the program: POV and plane maths, Bézier sampling and fitting, k-d tree queries,
  weaving previews, offsets and Booleans, noise, mesh analysis.
- Large results travel to the program as **binary attachments** (packed `f64`/`u32` arrays) or
  through **shared memory** instead of JSON, and come back the same way.
- Long native calls **release the GVL**, so the Ruby UI thread and other Ruby threads keep running.
- **Optimisation rule**: when profiling shows a hot loop in a script or in a bundled extension,
  it is moved into a Rust function of the native extension (with a Rust test, an oracle test and
  a benchmark) rather than micro-optimised in Ruby or written as ad-hoc C.
- Extension authors get a template (`rake sketchlinux:new_native_extension`) to write **their own
  native Rust extensions** against the published `sketch-core` crate.
- Precompiled native gems for `x86_64-linux` and `aarch64-linux` are built in CI; the AppImage
  contains the one matching its bundled Ruby ABI. If no matching binary exists, the gem builds
  from source with Cargo.
- Benchmarks (`criterion` + `benchmark-ips`) compare pure Ruby with the native path; targets:
  ≥ 20× for Bézier sampling and weaving, ≥ 10× for mesh analysis.

```ruby
require "sketchlinux"

pts  = SketchLinux::Native::Bezier.sample_many(curves, chordal_tolerance: 0.01) # Rust, GVL released
mesh = SketchLinux::Native::Weave.preview(pts, h_across: 2.0)                   # Rust
doc.meshes.add_packed(mesh.vertices_f64, mesh.faces_u32)                        # binary RPC attachment
```

### Ruby API as the BDD driver

```
 features/*.feature ──► cucumber (Ruby) ──► step_definitions/*.rb
                                                   │ uses only the public gem
                                                   ▼
                                     sketchlinux gem (Ruby client)
                                                   │ JSON-RPC 2.0 over stdio
                                                   ▼
                     sketchlinux --headless --rpc=stdio  (the real program)
                     sketch-app → sketch-doc → sketch-core / sketch-ops / sketch-print
                                                   │ optional: Vulkan on lavapipe
                                                   ▼
                                  rendered frames, exported files, document state
```

Rules:

- **No back doors.** Ruby steps may use only the public, documented gem API. If a step needs
  something the API cannot do, the API is extended (with documentation) — never the test.
  This keeps the API complete and honest; a feature that is not scriptable is not done.
- **Real program, real pipeline.** The test process starts the actual `sketchlinux` binary
  (or the built AppImage in the release job) in `--headless` mode: full document model, undo
  stack, timeline, exporters and — for `@render` scenarios — the Vulkan renderer on the
  software driver **lavapipe** (Mesa), writing PNG frames that are compared with reference
  images (perceptual diff with tolerance).
- **One fresh document per scenario**; a `Before` hook calls `SketchLinux.reset!`, an `After`
  hook saves the document, the RPC log and a screenshot as CI artefacts when a scenario fails.
- **Undo is checked for free.** An `@undoable` tag makes the runner execute the `When` steps,
  undo them through the API and assert that the document returned to its previous state
  (document hash), then redo and assert the `Then` steps again.
- **Round-trip is checked for free.** A `@persist` tag saves to `.skl`, reopens and re-runs the
  `Then` steps.
- **Translations are checked too.** `@i18n` scenarios run once with `LANGUAGE=en` and once with
  `LANGUAGE=pl`; message assertions use message ids, and the runner verifies that the Polish
  text exists and differs from the English one.
- **API coverage report.** The RPC host records every method called during the BDD run;
  CI fails if a public RPC method is never exercised, or if a feature file has no Ruby-run
  scenario.
- **Exported files are checked by independent tools**: 3MF by lib3mf / the 3MF Consortium
  validator, STL/OBJ by mesh validity checks, SVG/DXF by parsing them back.

Tags: `@core` (Rust runner only, pure maths), `@api` (default; Ruby runner), `@render`,
`@ui`, `@undoable`, `@persist`, `@i18n`, `@slow`.

Example step definitions:

```ruby
# features/step_definitions/plane_steps.rb
When("I set the sketch plane vector to {float} % X, {float} % Y, {float} % Z") do |x, y, z|
  @error = capture_api_error { doc.active_plane.pov = [x, y, z] }
end

Then("the sketch plane normal should be approximately {vector}") do |expected|
  expect(doc.active_plane.normal).to be_within(1e-4).of_vector(expected)
end

Then("I should see the message {string}") do |text|
  expect(@error&.localized_message).to eq(SketchLinux.t(text))
end
```

```ruby
# features/support/env.rb
require "sketchlinux/testing"            # ships with the gem: process launcher, matchers

SketchLinux::Testing.launch(
  binary:   ENV.fetch("SKETCHLINUX_BIN", "target/debug/sketchlinux"),
  headless: true,
  vulkan:   ENV["SKETCHLINUX_VULKAN"] || "lavapipe"
)

Before { |scenario| SketchLinux.reset!(locale: scenario.locale) }
After  { |scenario| SketchLinux::Testing.collect_artifacts(scenario) if scenario.failed? }

def doc = SketchLinux.active_document
```

Example:

```gherkin
Feature: Sketch plane from a percent-offset vector

  Scenario: The default plane is the floor plan
    Given a new empty document
    Then the active sketch plane vector should be 0 % X, 0 % Y, 0 % Z
    And the sketch plane normal should be approximately (0.0, 0.0, 1.0)
    And the plane axes u and w should be the world X and Y axes

  Scenario: Tilting the floor plan by 100 % Z
    Given a new empty document
    When I set the sketch plane vector to 0 % X, 0 % Y, 100 % Z
    Then the sketch plane normal should be approximately (-0.7071, 0.0, 0.7071)
    And the vector readout should show a tilt of 45° rising towards +X

  Scenario: Reaching the Front plane
    Given a new empty document
    When I set the sketch plane vector to -100 % X, -100 % Y, 0 % Z
    Then the sketch plane normal should be approximately (0.0, -1.0, 0.0)
    And the plane axis w should point up along +Z

  Scenario: Rejecting a degenerate vector
    Given a new empty document
    When I set the sketch plane vector to -100 % X, 0 % Y, 0 % Z
    Then the sketch plane should be unchanged
    And I should see the message "The vector has zero length"
```

```gherkin
Feature: Soft-selection deformation

  Scenario: Full strength in the centre, fading at the edges
    Given a flat 21 by 21 grid mesh on the floor plan
    And a soft selection centred at (0, 0, 0) with inner radius 2 and outer radius 6
    And the deformation space vector is -100 % X, 0 % Y, 100 % Z
    When I move the selection by 1 along the rotated X axis
    Then every vertex within distance 2 of the centre should rise by exactly 1
    And every vertex farther than 6 from the centre should not move
    And vertex heights should decrease monotonically between distance 2 and 6
```

```gherkin
Feature: Sketch constraints and user parameters

  Scenario: A driving dimension follows a user parameter
    Given a user parameter "width" equal to 40 mm
    And a closed rectangle of Bézier segments on the floor plan
    And the bottom edge has a driving dimension "width"
    When I change the user parameter "width" to 60 mm
    Then the bottom edge should be 60 mm long
    And all existing constraints should still be satisfied

  Scenario: Tangency between two Bézier segments
    Given two Bézier segments sharing the anchor A
    When I add a tangent constraint at A
    Then the incoming and outgoing handles at A should be collinear
```

```gherkin
Feature: Push/Pull and the history timeline

  Scenario: Editing an earlier feature updates the solid
    Given a closed circle of radius 10 mm on the floor plan
    And I push/pull the circle by 30 mm
    When I edit the circle feature in the timeline and set its radius to 15 mm
    Then the solid should be a cylinder of radius 15 mm and height 30 mm
    And the timeline should contain 2 features without errors
```

```gherkin
Feature: Multi-material 3D-print export

  Scenario: Two painted materials end up on two tools in 3MF
    Given a printer profile "Generic 4-slot" with 4 tools
    And a material "White PLA" on tool 1 and a material "Red PLA" on tool 2
    And a closed cube of size 20 mm with material "White PLA"
    When I paint the top face of the cube with "Red PLA"
    And I export the model as 3MF
    Then the 3MF file should pass the 3MF Consortium validator
    And it should contain a basematerials group with 2 materials
    And the top-face triangles should reference "Red PLA"
    And all other triangles should reference "White PLA"

  Scenario: Overlapping bodies are made disjoint by priority
    Given a sphere with material "Red PLA" overlapping a cube with material "White PLA"
    And the material priority is "Red PLA" before "White PLA"
    When I export the model as one STL per material
    Then the "White PLA" STL should not intersect the "Red PLA" STL
    And the manifest should map "Red PLA" to tool 2 and "White PLA" to tool 1

  Scenario: Thin walls are reported before export
    Given a printer profile with a 0.4 mm nozzle
    And a body with a wall 0.2 mm thick
    When I run the printability check
    Then I should see a "Wall thinner than nozzle" warning highlighting that wall
```

```gherkin
Feature: Preparing curves for weaving

  @undoable
  Scenario: Equalising point counts
    Given a closed curve "A" with 7 points and a closed curve "B" with 12 points
    When I equalise the point count of "A" and "B" to 16 by arc length
    Then both curves should have 16 weave points
    And the shape of both curves should be unchanged within 0.001 mm

  Scenario: Aligning start points prevents a twisted mesh
    Given two concentric closed circles whose start points are 180° apart
    When I align the start points of both circles
    And I weave the two circles
    Then no woven edge should be longer than the distance between the circles plus 1 %

Feature: Node editing

  @undoable
  Scenario: Simplify keeps the shape within tolerance
    Given a freehand curve with 240 nodes
    When I simplify it with a tolerance of 0.5 mm
    Then it should have fewer than 40 nodes
    And its maximum deviation from the original should be at most 0.5 mm

  Scenario: Node sculpting uses the soft-selection falloff
    Given a straight curve with 21 evenly spaced nodes along u
    And node sculpting with inner radius 2 nodes and outer radius 6 nodes
    When I Alt-drag the middle node by 10 mm along w
    Then the middle 5 nodes should move by exactly 10 mm
    And nodes farther than 6 nodes from the middle should not move

Feature: Path operations on the plane

  @persist
  Scenario: Stroke to path produces a closed outline
    Given an open curve of length 100 mm
    When I convert its stroke of width 4 mm to a path
    Then the result should be a single closed curve
    And its enclosed area should be approximately 400 mm²

  Scenario: Interpolating between two curves
    Given a circle of radius 10 mm and a square of side 30 mm on the floor plan
    When I interpolate between them with 3 intermediate steps
    Then there should be 5 curves in total
    And the intermediate curves should be editable as one effect in the timeline
```

```gherkin
Feature: Weaving density and accuracy

  Scenario: Spacing across curves inserts intermediate rows
    Given two parallel straight curves 10 mm apart, each 20 mm long
    And weave density 2 mm along the curves and 2.5 mm across the curves
    When I weave the two curves
    Then the mesh should have 5 rows of 11 vertices
    And no edge should be longer than 2.5 mm

  Scenario: Chordal tolerance bounds the deviation from the curve
    Given a closed circle of radius 50 mm made of 4 Bézier segments
    And weave accuracy with chordal tolerance 0.01 mm and density "original points only"
    When I sample the circle for weaving
    Then the maximum distance between the polyline and the circle should be at most 0.01 mm
    And the accuracy report should state a maximum deviation of at most 0.01 mm

  Scenario: Matching tolerance welds touching curves
    Given two curves whose end points are 0.003 mm apart
    And weave accuracy with matching tolerance 0.005 mm
    When I weave the two curves
    Then the accuracy report should list 1 welded point
    And the mesh should have no boundary edge between the two end points

Feature: Universal selection — section slabs

  Background:
    Given a woven cylinder of radius 20 mm and height 100 mm with 2 mm density

  Scenario: Selecting points in a slab of given depth
    When I place a section slab at height 50 mm with vector 0 % X, 0 % Y, 0 % Z and depth 4 mm
    And I select all points in the slab
    Then every selected point should lie between height 48 mm and 52 mm
    And no point outside the slab should be selected

  @undoable @persist
  Scenario: Selection is kept between slab rotations
    Given a section slab at height 50 mm with vector 0 % X, 0 % Y, 0 % Z and depth 4 mm
    And I select all points in the slab
    When I rotate the slab to vector -100 % X, -100 % Y, 0 % Z
    And I add all points in the slab to the selection
    Then the selection should contain the points of both slab positions
    And the selection history should list 2 steps

  Scenario: Subtracting a slab from the stored selection
    Given all points of the cylinder are selected
    When I place a section slab at height 0 mm with depth 10 mm in mode "in front"
    And I subtract all points in the slab from the selection
    Then no selected point should lie below height 10 mm

  Scenario: Weaving only the selected region
    Given three parallel curves with 21 points each
    And a named selection set "middle" containing points 6 to 15 of every curve
    When I weave the curves using the selection set "middle"
    Then the mesh should have 30 vertices

Feature: Universal selection — the same rules everywhere

  Scenario Outline: Operators behave identically for every kind
    Given a model with 10 selectable <kind> numbered 1 to 10
    And <kind> 1 to 6 are selected
    When I pick <kind> 5 to 8 with the operator "<operator>"
    Then exactly <kind> <result> should be selected

    Examples:
      | kind               | operator  | result     |
      | curve nodes        | add       | 1 to 8     |
      | curve nodes        | subtract  | 1 to 4     |
      | mesh faces         | intersect | 5 to 6     |
      | mesh faces         | toggle    | 1 to 4, 7 to 8 |
      | bodies             | replace   | 5 to 8     |

  Scenario: A slab works as a band on a flat sketch
    Given a sketch on the floor plan with 50 curve nodes spread along X from 0 to 49 mm
    When I place a section slab at origin (20, 0, 0) with vector -100 % X, 0 % Y, -100 % Z and depth 5 mm
    And I select all nodes in the slab
    Then exactly the nodes with X between 17.5 mm and 22.5 mm should be selected

  Scenario: The selection survives tool, view and plane changes
    Given 12 mesh faces are selected
    When I switch to the pen tool, orbit the camera by 90° and activate the Front plane
    And I switch back to the select tool
    Then the same 12 mesh faces should be selected

  Scenario: Splitting an element passes its selection to the children
    Given a curve segment is selected
    When I insert a point in the middle of the segment
    Then both resulting segments should be selected

  Scenario: Selection steps have their own undo
    Given a box with 6 faces and no selection
    When I select the top face
    And I move the selection by 10 mm along Z
    And I add the bottom face to the selection
    And I undo the last selection step
    Then only the top face should be selected
    And the box should still be moved by 10 mm
```

```gherkin
Feature: POV array

  Scenario: Ten copies of a curve on interpolated planes
    Given a closed curve on the plane with vector 0 % X, 0 % Y, 0 % Z
    When I create a POV array from 0 % Z to 100 % Z with 10 copies
    Then there should be 10 curves
    And the last copy's plane normal should be approximately (-0.7071, 0.0, 0.7071)
```

---

## Milestones

Version numbers follow SemVer; until 1.0 every minor version may break the file format
(a migration tool is provided from 0.6 onwards).

### M0 — Foundation · `v0.0.x`

- [ ] Cargo workspace with the crates listed above; `rust-toolchain.toml`, `rustfmt`, `clippy` config
- [ ] `LICENSE` (GPL-3.0-or-later), `assets/LICENSE` (CC BY-SA 4.0), REUSE-compliant headers (`reuse lint` in CI)
- [ ] `cargo-deny` licence allow-list (GPL-3.0-compatible only)
- [ ] Cucumber runner wired into `cargo test --test bdd`; first trivial scenario green
- [ ] **Minimal Ruby bridge** (moved forward from M8 because BDD depends on it):
      `sketchlinux --headless --rpc=stdio`, JSON-RPC 2.0 framing, `sketch-scripting` host,
      `sketchlinux` gem skeleton with `SketchLinux::Testing` (process launcher, matchers,
      artefact collection), `reset!`, `version`, `active_document`
- [ ] Ruby cucumber runner (`bundle exec cucumber`) green on the first scenario, driving the
      real binary; API coverage report wired into CI
- [ ] CI image with Mesa **lavapipe** for head-less Vulkan
- [ ] **Native Ruby extension skeleton** (`magnus` + `rb-sys`) exposing the first `sketch-core`
      function; precompiled gem job in CI; benchmark harness
- [ ] **Mathematical verification harness**: `verification/` with oracle, fixtures, `rantly`
      property tests, differential test against the native extension, formula-ID coverage
      report, `cargo-mutants` and `cargo-fuzz` jobs (nightly)
- [ ] gettext scaffolding, `po/pl.po` and `po/en.po`, CI check for untranslated strings
- [ ] GitHub Actions: build, test, BDD, lint, nightly AppImage artefact
- [ ] `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, issue and PR templates

**Exit criteria:** an AppImage that opens an empty libadwaita window titled "SketchLinux" in English or Polish depending on `LANG`.

### M1 — Viewport and Vulkan renderer · `v0.1`

- [ ] Vulkan device selection, swap-less off-screen rendering, dma-buf export to GTK
- [ ] Fallback CPU-copy path; diagnostics page in *About → Troubleshooting*
- [ ] Ground grid, RGB axes, horizon, MSAA, anti-aliased thick lines
- [ ] **Trackball (sphere) orbit**, pan, zoom-to-cursor, zoom extents; standard views
- [ ] Orthographic / perspective toggle
- [ ] GPU picking (ID buffer) for points, curves, edges and faces
- [ ] Light/dark theme following GNOME settings

**Exit criteria:** smooth 60 fps orbiting of 1 M line segments on a mid-range iGPU.

### M2 — Sketch planes and percent-offset vectors · `v0.2`

- [ ] `Pov` type and plane maths in `sketch-core` (with property tests: unit length, presets, degenerate input)
- [ ] Plane panel: three percentage spin buttons, live tilt readout, presets
      (*Floor plan* default, *Front*, *Right*, …); new documents open on the floor plan
- [ ] Plane origin by click (snap to existing points) or typed coordinates
- [ ] On-canvas plane gizmo with grid aligned to the plane
- [ ] "Look at plane" (camera aligned with the plane normal)
- [ ] Multiple named planes stored in the document
- [ ] **Construction planes** (Fusion 360 style): through three points, tangent to a surface,
      at an angle to an edge, mid-plane between two planes, offset from a plane
- [ ] Every construction plane can be converted to and shown as an equivalent POV

### M3 — Bézier curve tools · `v0.3`

- [ ] Pen tool: click for corner, drag for smooth anchors; close path
- [ ] Edit tool: move anchors/handles, convert anchor type, delete anchor
- [ ] **Add point** on a segment (de Casteljau split, shape-preserving) and at either end
- [ ] **Weave points** (shape-neutral markers) with adjustable `t`
- [ ] **SketchUp-style inferences**: endpoint, midpoint, on-curve, on-axis (red/green/blue),
      parallel to, perpendicular to, tangent at; coloured guide lines and tooltips;
      Shift locks the current inference, arrow keys lock an axis
- [ ] Measurements box for typed lengths/angles
- [ ] **Construction geometry**: Tape Measure (guide lines and points), Protractor (angled
      guides); excluded from weaving and export
- [ ] Move a curve to another plane (re-project) or keep its 3D position (convert)
- [ ] **Mirror / symmetry** across a POV plane, live while drawing
- [ ] **POV array**: copies of a curve on planes with interpolated POV

### M3.2 — Advanced plane editing (Inkscape-inspired) · `v0.32`

Everything here works in the 2D coordinates `(s, t)` of the active sketch plane; the `u`/`w` plane
axes play the role of Inkscape's horizontal/vertical.

**Preparing curves for weaving** (highest priority — unique to SketchLinux)

- [ ] **Equalise point count**: give every selected curve the same N weave points, distributed
      by arc length or by curvature; preview before applying
- [ ] **Align start points** of closed curves: rotate each curve's start so that start points
      are nearest to each other (prevents twisted woven meshes); option to set the start manually
- [ ] **Reverse curve direction**; auto-orient all selected closed curves the same way
      (clockwise / counter-clockwise relative to the plane normal)
- [ ] Overlay with **point numbering and direction arrows** on all selected curves

**Drawing tools**

- [ ] Pen tool modes: regular Bézier, **Spiro** (curve through clicked points), **B-Spline**
      (control points off the curve), **straight segments**, **paraxial** (only along `u`/`w`)
- [ ] **Pencil**: freehand drawing with smoothing and Bézier fitting (tolerance slider);
      tablet pressure is recorded for later use by width effects
- [ ] **Parametric shapes** on the plane: rectangle with rounded corners, ellipse / arc / segment,
      polygon and star, spiral — editable by parameters, convertible to plain curves
- [ ] **Text to curves**: text on the plane (system fonts via Pango) converted to Bézier outlines
      for engraving and embossing

**Node editing**

- [ ] Node types: corner, smooth, symmetric and **auto-smooth**
- [ ] **Join** two end nodes, **break** a curve at a node, **delete segment**,
      **join with a new segment**
- [ ] Make segment **straight / curved**, **retract handles**
- [ ] **Insert nodes at extrema** (in `u` and `w`) and **insert N nodes evenly** on a segment
- [ ] **Simplify** (reduce node count within a tolerance, keeping corners)
- [ ] **Node sculpting**: Alt-drag moves the selected nodes with a soft falloff — the 2D sibling
      of M7 soft selection (same falloff profiles and inner/outer radius)
- [ ] **Transform handles for selected nodes**: scale, rotate and skew a group of nodes
- [ ] Node selection uses the universal selection model (§12, built in M4) — rubber band,
      touch selection, slabs as bands on the plane, operators, history; status bar shows node
      count and types

**Path operations**

- [ ] **Boolean operations on closed regions**: union, difference, intersection, exclusion,
      division, cut path (moved forward from post-1.0, needed by Push/Pull in M7.5)
- [ ] **Offset**: inset / outset, dynamic offset, and **linked offset** that follows the source
- [ ] **Stroke to path**: curve + width → closed outline, ready for Push/Pull
- [ ] **Combine / break apart** compound curves (outer contour with holes)

**Non-destructive curve effects** (Inkscape Path Effects; each effect is a timeline feature in M4)

- [ ] **Interpolate between curves**: N intermediate curves between two curves — ideal input for
      weaving, complementary to the POV array
- [ ] **Fillet / chamfer** corners with a per-node radius
- [ ] **Bend** and **envelope** deformation
- [ ] **Pattern along path** and **rotate copies** (circular array around a point)
- [ ] **Power stroke / taper**: variable width producing an outline (uses pencil pressure)
- [ ] **Roughen** (seeded, reproducible noise) for organic shapes
- [ ] **Measure segments** (displays segment lengths as an overlay)
- [ ] Copy an effect from one curve and paste it onto others

**Snapping, guides and grids**

- [ ] Snap toolbar with individual toggles: smooth nodes, cusp nodes, **path intersections**,
      segment midpoints, rotation centre, grid, guides, bounding boxes
- [ ] **Axonometric grid** on the plane besides the rectangular one
- [ ] **Guides** dragged from rulers at the viewport edges, at any angle

**Arrangement**

- [ ] **Align and distribute** curves and nodes on the plane (edges, centres, equal gaps)
- [ ] **Transform dialog** with typed move / scale / rotate / skew / matrix
- [ ] **Clones**: linked copies of a curve that follow their original (2D counterpart of
      components), with "unlink clone"
- [ ] **Paste in place** and **paste size**

**Reference images**

- [ ] **Reference image on a plane**: placed with a POV, opacity, scale set by a typed dimension
      between two clicked points, lockable
- [ ] **Trace bitmap**: brightness / edge / colour-quantisation tracing into Bézier curves
      (own implementation or Potrace, GPL-2.0-or-later — compatible with GPL-3.0-or-later)
- [ ] **Match Photo** (SketchUp style): set camera and plane from two pairs of vanishing lines in
      a photo

### M3.5 — Constraints, dimensions and parameters · `v0.35`

- [ ] `sketch-solver` crate: Levenberg–Marquardt solver over anchors and handles
- [ ] Constraints: coincident, horizontal/vertical, parallel, perpendicular, tangent (G1),
      curvature-continuous (G2), symmetric, equal, fixed
- [ ] Driving and reference dimensions (distance, angle, radius, handle length)
- [ ] Constraint status colouring (under / fully / over-constrained) and conflict explanation
- [ ] **User parameters** table with units and expressions; expressions accepted in every
      numeric field including POV percentages
- [ ] Auto-constraints from inferences (optional, like Fusion 360)

### M4 — Document model, undo and files · `v0.4`

- [ ] Command-based undo/redo with merging of drag operations
- [ ] **Universal selection model** (§12) in `sketch-doc`, used by every later tool:
  - [ ] stable element identity for all kinds of 12.1; selection filter bar and presets
  - [ ] pick methods: click, window/crossing rubber band, lasso, touch, paint, connected,
        loop/ring, grow/shrink, similar, query, all/none/invert
  - [ ] operators replace / add / subtract / toggle / intersect with sticky operator
  - [ ] **section slab** with typed depth and POV, centred / in-front modes, isolate slab,
        slab follows view, slice-through stepping, band display in 2D
  - [ ] selection **kept across view changes, tool switches, plane switches and slab
        rotations/moves**; selection history panel with recomputation; separate selection undo
  - [ ] static and live **named selection sets**, set algebra, stored in `.skl`
  - [ ] soft falloff attached to any selection; split/merge/disappear rules of 12.9
  - [ ] `[MATH-12.x]` verification of slab membership and window/crossing tests
- [ ] Groups and layers ("tags") with visibility and lock
- [ ] **Components**: reusable definitions with instances; editing one instance updates all;
      "make unique"; component library with Creative Commons content
- [ ] **History timeline** (Fusion 360 style): ordered, editable features, roll-back marker,
      suppress feature, error flags; per-document switch to direct-modelling mode
- [ ] `.skl` file format (zip: `document.ron`, `meshes.cbor`, thumbnail), autosave, crash recovery
- [ ] Recent files via GNOME portal; drag-and-drop open
- [ ] Outliner panel (curves, meshes, planes)

### M5 — Weaving curves into a 3D mesh · `v0.5`

- [ ] Half-edge mesh structure in `sketch-core`
- [ ] Nearest-point matching with k-d trees, both directions
- [ ] Monotonic (non-crossing) matching mode
- [ ] Quad/triangle filling, close loop, end caps, max edge length
- [ ] Selection-order and automatic curve ordering
- [ ] **Density** settings (§5.2): spacing along curves, fixed count, curvature-adaptive,
      spacing across curves with intermediate rows (linear / Catmull-Rom), local multipliers
- [ ] **Accuracy** settings (§5.3): chordal, matching (welding), max edge length, planarity and
      angular tolerances; presets Draft / Normal / Fine / Print; accuracy report after weaving
- [ ] Weaving from a selection or selection set (§5.5, §12): only the selected points of each
      curve take part; slab depth preset "one row"; mesh remembers its selection set
- [ ] Live preview while choosing curves on the orbiting view, with point/row/face counts
- [ ] Mesh ↔ curve link; **re-weave on curve edit** (optional, per mesh)
- [ ] Benchmarks: 100 curves × 500 points woven in < 50 ms

### M6 — Densification · `v0.6`

- [ ] Curve resampling: uniform, arc-length, curvature-adaptive
- [ ] Midpoint, Loop and Catmull-Clark subdivision (whole mesh or selection)
- [ ] Project new boundary vertices back onto source curves
- [ ] **Form mode** (T-Splines-like): edit the woven cage, see the smooth subdivision limit
      surface live; edge **creases** (sharp/semi-sharp), insert/delete edge loops
- [ ] File-format migration tool (`sketchlinux --migrate`)

### M7 — Soft-selection sculpting in rotated space · `v0.7`

- [ ] Sculpting tools on top of the universal soft selection (§12.8): on-canvas radius rings,
      scroll-to-resize
- [ ] Deformation POV frame (independent of the sketch plane, or linked to it)
- [ ] Falloff profiles incl. user-drawn Bézier falloff; falloff preview widget
- [ ] Euclidean and geodesic distance
- [ ] Translate / rotate / scale / inflate in the rotated frame, typed or by gizmo
- [ ] Weight visualisation (heat-map overlay)
- [ ] Symmetry (mirror across a POV-defined plane)
- [ ] **Brush presets** (inner/outer radius, falloff, operation) saved and shared as files;
      **tablet pressure** controls strength or radius (Wayland tablet protocol)
- [ ] **POV interpolation** of the deformation frame across a selection (twist, bend)
- [ ] **Re-weave preserving sculpting**: displacements transferred via `(curve id, t)`
- [ ] **Section planes** defined by a POV: cut view, section fill, export of the section
      outline as curves

### M7.5 — Solid operations · `v0.75`

- [ ] `sketch-ops` crate; watertight (manifold) mesh solids
- [ ] **Push/Pull** of closed curve regions along the plane normal (SketchUp style), with
      typed distance and "pull to point" inference
- [ ] **Follow Me / Sweep**: a profile curve along a path curve, with twist and scale along path
- [ ] **Loft** through ordered closed curves (complementing weaving, with guide rails)
- [ ] **Revolve** a profile around an axis given by a POV
- [ ] **Shell**, **Fillet** and **Chamfer** on mesh solids
- [ ] **Boolean** union, difference, intersection (Manifold library)
- [ ] All operations are timeline features and editable afterwards

### M8 — Ruby extensions · `v0.8`

The Ruby API itself grows **in every milestone** from M0 onwards, because each milestone's BDD
scenarios are executed through it: M1 adds `Camera` and `View#screenshot`, M2 `Plane`/`Pov`,
M3 `Curve`, M3.2 `Shape`/`CurveEffect`/`ReferenceImage` and node operations,
M3.5 `Constraint`/`Parameter`, M4 `Selection`/`SectionSlab`/`SelectionSet`/`Component`/`Timeline`, M5 `WeaveSettings`, M5–M7 `Mesh`,
`weave`, `densify`, `SoftSelection`, M7.5 solid operations, M9/M9.5 importers, exporters and
`PrintMaterial`. M8 turns that API into a full extension platform:

- [ ] Freeze and publish the JSON-RPC 2.0 protocol specification (`docs/ruby-api/protocol.md`)
- [ ] API reference generated from the gem (YARD), every method linked to the BDD scenario that
      exercises it
- [ ] Review the API grown in M0–M7.5 for consistency: `Document`, `Plane`, `Pov`, `Curve`,
      `Mesh`, `Selection`, `Tool`, `Ui`
- [ ] Complete the **native extension** (`SketchLinux::Native`): Bézier sampling/fitting,
      weaving preview, offsets, Booleans, noise, mesh analysis; GVL release; binary RPC
      attachments and shared-memory transfer; benchmarks meet the targets
- [ ] Profile the bundled extensions and move every hot loop into native Rust
- [ ] Template and guide for third-party native Rust extensions
- [ ] Extension manifest (`extension.toml`), install from file, enable/disable in Preferences
- [ ] Menu items, toolbar buttons and dialogs contributed by scripts
- [ ] Each script call is a single undo step; batched geometry calls for speed
- [ ] Ruby console panel (REPL)
- [ ] Naming close to the **SketchUp Ruby API** (`Sketchup.active_model`-like entry points,
      `entities`, `selection`, observers) plus a compatibility shim for porting simple
      SketchUp extensions
- [ ] Access to user parameters and the timeline from scripts
- [ ] Bundled examples: parametric spiral, loft-from-CSV, random terrain
- [ ] BDD scenarios for extension behaviour itself (install, enable/disable, menus, errors in
      scripts do not crash the program, script calls are single undo steps)

Example of the target API:

```ruby
require "sketchlinux"

SketchLinux.extension "Spiral" do
  menu _("Extensions/Spiral") do |doc|
    plane = doc.planes.floor_plan                                     # default, POV (0, 0, 0)
    curves = (0...8).map do |i|
      plane.curves.add_circle(center: [0, 0], radius: 1 + i * 0.25)
           .tap { |c| c.translate(z: i * 0.5) }
    end
    doc.weave(curves, monotonic: true, close_loop: false)
  end
end
```

### M9 — Interoperability · `v0.9`

- [ ] Import SVG paths as Bézier curves onto the current plane (keeping Inkscape path effects as baked curves; layers become tags)
- [ ] Export glTF 2.0, OBJ, STL, PLY, **3MF**; export curves to SVG and **DXF** (per plane)
- [ ] Import OBJ/glTF/3MF meshes and DXF curves for reference and sculpting
- [ ] Screenshot / high-resolution render export (PNG)
- [ ] **Scenes**: saved camera, visible tags, section planes and style; animated transitions;
      export as video frames
- [ ] **Styles**: shaded, X-ray, hidden line, profile edges, monochrome, hand-drawn sketch style
- [ ] **Sun shadows** by date, time and geographic location
- [ ] **Analysis**: zebra stripes, curvature map, draft angle, wall thickness

### M9.5 — 3D printing and multi-material export · `v0.95`

**Print preparation**

- [ ] `sketch-print` crate; *File → Export for 3D printing…* dialog with live preview
- [ ] Printer profiles (build volume, tool count, nozzle, min. feature size); bundled generic
      profiles for single-tool, 2-tool (IDEX), 4-/5-/8-slot (MMU/AMS-style) and resin printers
- [ ] Printability checks with on-model highlighting: watertightness, holes, self-intersections,
      flipped normals, thin walls (per material), small features below nozzle size,
      overhangs above a chosen angle, model outside build volume, units/scale sanity check
- [ ] One-click repair: close holes, fix normals, remove self-intersections, merge duplicate
      vertices (Manifold library)
- [ ] Orientation helper (minimise overhang area or height) and placement on the build plate
- [ ] Splitting large models into parts with alignment pins or dovetails, cut by a POV plane
- [ ] Optional hollowing with wall thickness and drain holes (resin printing)

**Multi-material**

- [ ] Material library panel (create, edit, import/export as `.toml`), Creative Commons swatches
- [ ] Assign materials to bodies, components and tags
- [ ] **Material painting** of face regions through the universal selection (§12): paint
      brush, faces within an angle, connected regions, section slabs (height bands), saved as
      live selection sets so painted regions stay editable
- [ ] **Modifier volumes** that override material inside their interior
- [ ] Material priority list, automatic disjoint resolution, optional interface overlap
- [ ] **Colour reduction**: map many display colours to the N available tools (nearest colour in
      CIELAB, user-editable mapping table)
- [ ] Assignment of **support / soluble interface material** (e.g. PVA, HIPS) as a hint for the slicer
- [ ] Per-material preview: show / isolate one material, exploded view, volume and estimated
      mass per material (from density)

**Export formats**

- [ ] **3MF Core** with units, multiple objects and build items
- [ ] **3MF Materials and Properties extension**: `basematerials` per object and per triangle,
      display colours; one shared mesh with per-triangle material indices
- [ ] **3MF Production extension**: components and multiple build plates/items with UUIDs
- [ ] Slicer-oriented 3MF metadata (best effort, documented per slicer and covered by
      round-trip tests): object/volume names, tool index per volume, painted-region data
      where the slicer publishes its format (PrusaSlicer, OrcaSlicer, Bambu Studio, Cura)
- [ ] **Multi-file STL**: one STL per material with a shared origin, plus a `manifest.json`
      describing material ↔ file ↔ tool index (for slicers without 3MF material support)
- [ ] **AMF** with `<material>` and per-volume material ids (legacy multi-material workflow)
- [ ] **OBJ + MTL** with per-material groups and colours (full-colour printing services)
- [ ] Optional **slicer hand-off**: open the exported 3MF in an installed slicer, or slice
      head-less via its CLI with a chosen profile and save G-code / BGCode
- [ ] Ruby API: `doc.print_materials`, `body.material=`, `doc.export_3mf(path, printer:, tools:)`

**Exit criteria:** a two-colour model painted in SketchLinux opens in at least two open-source
slicers with the correct colours on the correct tools, and passes the 3MF Consortium validator.

### M10 — Release 1.0

- [ ] Complete Polish and English translations (UI, help, Ruby API messages)
- [ ] User guide (Yelp/Mallard or HTML) in English, quick-start in Polish
- [ ] Accessibility review (keyboard-only workflow, screen-reader labels)
- [ ] Performance pass and memory budget; crash reporter (local only, opt-in)
- [ ] Signed AppImage with zsync update information; AppStream metadata
- [ ] Frozen `.skl` format v1 and Ruby API v1 (SemVer from here on)

---

## Post-1.0 ideas

- Flatpak build alongside the AppImage
- **B-rep kernel (OpenCASCADE)**: NURBS conversion of woven and Form surfaces; STEP and IGES
  import/export
- **Technical drawings** (LayOut / Fusion 360 Drawings): views, projections, sections, dimensions,
  title block, PDF/SVG output
- **Assemblies and joints**: rigid, revolute, slider, cylindrical, ball; motion study animation
- **Manufacturing**: 2D cutting paths (SVG/DXF) for laser and CNC, simple 2.5D CAM toolpaths
  (G-code)
- **Advanced multi-material printing**: material gradients and blends between tools
  (3MF Volumetric extension once widely supported by slicers), full-colour texture export
  (3MF texture groups, VRML/PLY with vertex colours) for colour-jet and PolyJet services,
  lattice infill bodies (3MF Beam Lattice extension)
- Texture painting and UV unwrapping
- Collaborative editing over a CRDT-based document model
- Extension repository (curated, GPL/CC licensed)

## Licensing policy

| Part                              | Licence                                   |
|-----------------------------------|-------------------------------------------|
| Rust application code (`sketch-app`, `sketch-render`, `sketch-doc`, `sketch-scripting`, `sketch-print`) | GPL-3.0-or-later |
| Geometry crates linked into the native Ruby extension (`sketch-core`, `sketch-solver`, `sketch-ops`) | LGPL-3.0-or-later, so the gem and third-party scripts are not forced under the GPL |
| Native Ruby extension (`sketchlinux_native`) | LGPL-3.0-or-later                  |
| Verification oracle and tests     | GPL-3.0-or-later                          |
| Bundled Ruby extensions           | GPL-3.0-or-later                          |
| `sketchlinux` Ruby gem (API)      | LGPL-3.0-or-later (so third-party scripts may choose their own licence) |
| Icons, cursors, sample models     | CC BY-SA 4.0 (CC BY 4.0 and CC0 also accepted) |
| Documentation                     | CC BY-SA 4.0                              |
| Third-party dependencies          | must be GPL-3.0-compatible (MIT, Apache-2.0, BSD, MPL-2.0, LGPL, GPL-3.0); enforced by `cargo-deny` |

Every file carries an SPDX header; the repository follows the [REUSE](https://reuse.software) specification.

## Risks and open questions

| Risk / question | Mitigation / decision path |
|-----------------|----------------------------|
| Vulkan ↔ GTK 4 integration is young (dma-buf textures need GTK ≥ 4.14) | CPU-copy fallback; consider `wgpu` with Vulkan backend if `ash` maintenance cost is too high |
| AppImage + GTK 4 + Ruby is large | Bundle Ruby optionally; default to system Ruby, with a "full" AppImage variant |
| Nearest-point weaving can produce crossing or degenerate faces | Monotonic matching by default; max edge length; validation pass with warnings |
| Out-of-process Ruby may be slow for heavy geometry | Batched RPC calls; shared-memory buffers for large arrays (post-1.0) |
| Native extension binaries must match the Ruby ABI and platform | Precompiled gems per Ruby minor version and architecture; source build with Cargo as fallback; AppImage bundles a matching pair |
| Oracle and Rust implementation could share the same misunderstanding of a formula | Oracle written from this document by a different contributor; closed-form fixtures with hand derivations; formula IDs reviewed in PRs |
| Changing POV semantics to the floor-plan convention breaks earlier assumptions | Done before any code exists; §2 is normative and covered by `[MATH-2.x]` tests from M0 |
| Slicer-specific 3MF metadata is not standardised and changes between slicer versions | Standard 3MF Materials extension first; vendor metadata behind a per-slicer adapter with round-trip tests; multi-file STL as universal fallback |
| End-to-end BDD through the Ruby API is slower than in-process tests | Persistent program process reused between scenarios (`reset!`), parallel workers, `@core` scenarios on the Rust runner for fast local feedback, `@slow` only in nightly CI |
| Software Vulkan (lavapipe) renders slightly differently from GPUs | Perceptual image diff with tolerance; reference images generated on lavapipe only |
| Parametric timeline vs. direct modelling may confuse SketchUp users | Direct mode is the default for new users; timeline is opt-in per document |
| Constraint solver robustness on Bézier handles | Property tests with random sketches; fall back to "partially solved" with highlighted conflicts |
| Mesh Booleans on non-manifold woven meshes | Validation and repair step before Booleans; clear error messages |
