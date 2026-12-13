# SketchLinux Roadmap

The planned path from an empty repository to SketchLinux 1.0. This is a living document: scope
changes are made by pull requests that edit this file. It holds the plan and the normative
definitions; where the code lives, the checklist for a change and the commands are in
[KNOWLEDGE.md](KNOWLEDGE.md), the contribution rules in [CONTRIBUTING.md](CONTRIBUTING.md), and
what each release changed in [docs/releases/](docs/releases/).

| | |
|---|---|
| **Status** | M0–M2 done and released (0.0.1, 0.1.0, 0.2.0); M3 (planes, sections and transforms) nearly done: released in 0.3.0–0.3.5 (0.3.5 added Cut out, `.skl` format version 6). Open for M3: 60 fps on a real mid-range iGPU (also open from M1), its usability test and the full check on its final commit. M4 (curves) is next — see the checklists in §7 |
| **Code, comments, commits, docs** | English |
| **User interface** | English (`en`) and Polish (`pl`) from the first release |
| **Licences** | GPL-3.0-or-later; geometry crates and Ruby gem LGPL-3.0-or-later; assets and docs CC BY-SA 4.0 ([details](#10-licensing)) |
| **Distribution** | AppImage (Linux) and an installer for Windows (`.exe`) |
| **Executable scenarios** | [`features/`](features/) |

## Contents

1. [Vision](#1-vision)
2. [Guiding principles](#2-guiding-principles)
3. [Core concepts and mathematics](#3-core-concepts-and-mathematics) — normative (POV, planes,
   selection, curves, weaving, sculpting, modelling tools, camera, rendering, units)
4. [Architecture and technology](#4-architecture-and-technology)
5. [User interface and experience](#5-user-interface-and-experience) — including the user manual in the Wiki
6. [Quality: BDD, mathematical verification, performance, the full check](#6-quality)
7. [Milestones](#7-milestones)
8. [Feature parity map](#8-feature-parity-map)
9. [After 1.0](#9-after-10)
10. [Licensing](#10-licensing)
11. [Risks](#11-risks)
12. [Withdrawn during the work](#12-withdrawn-during-the-work)

---

## 1. Vision

SketchLinux is a native Linux 3D sketching program in the spirit of SketchUp, built around
**Bézier curves instead of push/pull faces**:

1. pick a **sketch plane** — the **floor plan** by default, tilted by a vector given as
   **percentage offsets relative to the default X axis**;
2. draw **Bézier curves** on it and add points whenever needed;
3. see the **3D object rendered** in the main window and orbit it on a **quaternion trackball
   sphere**, as in typical 3D graphics programs; select curves (or just regions of them, slice by
   slice with **section slabs**, whose inside is **highlighted within the object** in the chosen
   section mode);
4. **weave** them: the nearest points of neighbouring curves are joined with straight 3D lines,
   with controlled **density** and **accuracy**;
5. **densify** and **sculpt** the mesh in a space rotated by another percent-offset vector —
   **sharp in the centre of the selection, soft at its edges**;
6. turn it into solids with **Extrude, Revolve, Sweep, Loft and other tools that work in the same
   percent-offset frame**, paint **print materials** and export for **multi-material 3D printing**;
7. automate everything with **Ruby**, accelerated by native Rust extensions.

On top of this curve-first core SketchLinux takes the **speed of SketchUp** (inferences,
Push/Pull, Follow Me, components, scenes), the **precision of Fusion 360** (constraints,
parameters, history timeline, solid operations, Form modelling) and the **2D editing power of
Inkscape** (node tools, path operations, non-destructive effects, tracing). It ships as an
**AppImage** for Linux and an **installer for Windows**, renders with **Vulkan** and is designed as a first-class **GNOME**
application that is easy to learn, fast for experts and accessible to everyone.

## 2. Guiding principles

- **Curves are the source of truth.** Meshes remember their source curves and can be re-woven.
- **One selection model.** Every tool uses the same selection rules (§3.4).
- **Designed with people, not only for them.** GNOME HIG, accessibility and usability tests
  with real users are part of every milestone (§5).
- **Numbers over gizmos when precision matters.** Every value can be typed, including POVs and
  expressions with user parameters.
- **Behaviour first.** Every user-visible feature starts as a Gherkin scenario, executed through
  the public Ruby API against the real program.
- **Shapes are proven, not just clicked.** Geometry is verified by an independent mathematical
  oracle, separately from the program and its BDD tests.
- **Deterministic geometry.** Same input → bit-identical output (stable ordering, `f64`, 1 nm snapping).
- **Fast scripts through native code.** Hot loops of scripts run in Rust, not in Ruby.
- **Bilingual from day one**, **free software all the way down**.

---

## 3. Core concepts and mathematics

These definitions are **normative**: the program, the Ruby API, the BDD scenarios and the
mathematical oracle all implement them. Formula IDs (`[MATH-x.y]`) are referenced by the
verification suite (§6.2).

### 3.1 Percent-Offset Vector (POV) `[MATH-1]`

A POV is a triple of percentages `p = (pₓ, p_y, p_z)` shifting a direction away from the default
X axis `x̂ = (1, 0, 0)`:

```
v = x̂ + p / 100 = (1 + pₓ/100,  p_y/100,  p_z/100)
n = v / |v|
```

- `|v| < ε` (e.g. `(−100, 0, 0)`) is invalid; the UI refuses it and explains why.
- Percentages are unbounded; the UI shows the resulting tilt angles next to the inputs.
- Named presets (*Floor plan*, *Front*, *Right*, …) are stored POVs.
- **Typed on the keyboard** — in the three percentage fields of the ribbon or in the Measurements
  box — a POV is three numbers: `0; 0; 100`, `0 %, 0 %, 100 %`, `x=0 y=0 z=100` or `pov 0 0 100`.
  With `;` as separator `,` is the decimal separator (`12,5; 0; 0`, Polish); otherwise `,` and
  spaces separate the numbers. Anything else is refused with *"Enter three percentages, e.g.
  0; 0; 100"* and nothing changes.

**Scale of 100 %** `[MATH-1.3]` `[MATH-1.4]`. Besides the three percentages, the user sets
**what length 100 % stands for**: the scale `s`, a positive length (e.g. `100 % = 2 m`). The
reference axis is then a vector of length `s`, and every 100 % moves its tip by `s`:

```
V(p, s) = s · Q·v = s · (−p_z/100,  p_y/100,  1 + pₓ/100)      POV vector (world)   [MATH-1.3]
ℓ(q, s) = s · q / 100                                           percent length       [MATH-1.4]
x = o + (s / 100) · F(p) · (a, b, c)                            percent coordinates in the frame
```

(`Q` and `F(p)` are those of §3.2–3.3; the zero POV gives `V = s·ẑ`, straight up from the floor
plan.)

- **Directions do not depend on the scale.** `n = V / |V|` is the same for every `s > 0`, so
  the plane normal, the tilt and the frame `F(p)` of §3.2–3.3 are unchanged; the scale only
  gives the percentages a **length**. Existing planes and documents keep their orientation.
- **Where the scale is used:** the POV vector `V` as a displacement or a step (Move along a POV,
  Array and POV array spacing, §3.11, §3.13); **percent lengths** in any length field — `50 %`
  is half the scale (extrude distance, offsets, slab height and depth, falloff radii); **percent
  coordinates** `a; b; c` in the tool frame; the inspector shows `|V|` and `s` in the
  document's unit next to the tilt.
- **Setting it:** in the Measurements box as a fourth value (`0; 0; 100; 2 m`) or on its own
  (`100 % = 2 m`, `scale 2 m`), in any unit (§3.16: `2 m`, `3' 6"`, `1 1/2 in`), and from
  scripts (`Plane#pov_scale=`, `Document#pov_scale=`). The ribbon types positions and sizes as
  lengths; its *100 % =* field and metre presets were withdrawn in 0.3.4 (§12).
- **Default and storage:** a new document starts with `100 % = 100` of its unit (`100 mm`, so
  `1 % = 1 mm`; `100 in` in an inch document). The scale is stored as a length, so changing the
  document's unit later converts its display but never its value. Each plane and each tool
  frame (§3.13) has its own scale, taken from the document's when it is created; a locked tool
  frame keeps its scale. Presets store directions only and keep the current scale.
- **Refused input:** a number without a unit is in the document's unit; zero, negative or
  non-finite values are refused with *"The scale of 100 % must be a positive length, e.g.
  100 mm"* and nothing changes.

### 3.2 Sketch plane — the floor plan is the default `[MATH-2]`

The world is **Z-up**. The **default plane is the floor plan** (XY, normal `ẑ`) and corresponds to
the **zero POV**; offsets always mean *"tilt away from the floor plan"*. The POV direction is read
in the plan frame, where the default X axis stands for the floor normal (`Q` = −90° about Y):

```
m = Q · n = (−n_z, n_y, n_x)                       plane normal          [MATH-2.1]
u = normalize(x̂ − (x̂·m) m)                        in-plane "right"      [MATH-2.2]
    (fallback when m ∥ x̂:  u = sign(m_x) · ŷ)
w = m × u                                          in-plane "up"
point(s, t) = o + s·u + t·w                        plane (origin o, POV p)
```

| POV `(pₓ, p_y, p_z)` | Normal `m`           | Meaning                                  |
|----------------------|----------------------|------------------------------------------|
| `(0, 0, 0)`          | `(0, 0, 1)`          | **floor plan** (default; `u = x̂`, `w = ŷ`) |
| `(0, 0, 50)`         | `(−0.447, 0, 0.894)` | tilted ≈26.6°, rising towards +X         |
| `(0, 0, 100)`        | `(−0.707, 0, 0.707)` | tilted 45°, rising towards +X            |
| `(0, 100, 0)`        | `(0, 0.707, 0.707)`  | tilted 45°, rising towards −Y            |
| `(−100, −100, 0)`    | `(0, −1, 0)`         | *Front* (vertical XZ, facing −Y)         |
| `(−100, 0, −100)`    | `(1, 0, 0)`          | *Right* (vertical YZ, facing +X)         |

Every orientation is reachable; the zero-length vector is the only degenerate input.

**Position and angles.** A sketch plane itself is placed and turned directly: its origin is
typed as percentages of the scale of 100 % along the world axes (`0 %; 0 %; 100 %` with
100 % = 100 mm is the point `(0, 0, 100 mm)`), and its orientation as angles `(α, β, γ)` in
degrees about the world X, Y and Z axes, applied in that order to the floor plan about the
origin. Unlike a POV, the angles also hold a turn of the plane about its own normal:

```
R = R_z(γ) · R_y(β) · R_x(α),   U = R·x̂,   W = R·ŷ,   N = R·ẑ               [MATH-2.9]
o = s · (pₓ, p_y, p_z) / 100                                plane origin from percentages
```

Zero angles give the floor plan; `(90°, 0, 0)` the *Front* plane, `(90°, 0, 90°)` the *Right*
plane and `(0, −45°, 0)` the slope of the POV `(0, 0, 100)`. A POV typed for a plane (scripts,
format version 1 files) turns it to the frame of `[MATH-2.2]`; slabs, section planes and the
tool frame take the plane's normal as its canonical POV `[MATH-13.1]`.

**Construction planes** are built from other elements and keep references to them; they are
recomputed after every edit, so they follow their inputs, and their timeline feature is
flagged when an input disappears. Each gives an origin `o` and a unit normal `m`, which the
canonical POV `[MATH-13.1]` turns into an ordinary plane (editable like any other: moving or
tilting one by hand frees it from its inputs):

```
three points a, b, c:      o = a,   m = normalize((b − a) × (c − a))                       [MATH-2.4]
tangent to a face at p:    o = p,   m = n_face                                             [MATH-2.5]
angle θ to an edge a → b:  e = normalize(b − a),  m₀ = normal of the edge's first face,
                           m = m₀ cos θ + (e × m₀) sin θ + e (e·m₀)(1 − cos θ),  o = a     [MATH-2.6]
mid-plane, two points:     o = (a + b)/2,   m = normalize(b − a)
mid-plane, two faces:      m = n₁,   o = p₁ + ((p₂ − p₁)·m / 2) m    (|n₁·n₂| ≥ 1 − 10⁻⁹)   [MATH-2.7]
offset d from a plane/face: o' = o + d m   (d a length or a percent length [MATH-1.4])    [MATH-2.8]
```

### 3.3 POV frame — one frame for every tool `[MATH-3]`

The plane basis of §3.2 is also **the** rotated coordinate frame of the program:

```
F(p) = [ u  w  m ]          right-handed orthonormal (u × w = m)                  [MATH-3.1]
axes:  U = u,  W = w,  N = m
local → world:  x = o + F(p) · (a, b, c)
```

**Plane gizmo.** At the plane's origin a gizmo shows `U`, `W` and `N` as arrows with a ring
about each, drawn over the model; it is the same gizmo as on the Modify tab (hover highlight,
right click or long press for a typed value). Dragging an arrow moves the origin along its
axis; dragging a ring turns the whole plane (`U`, `W` and `N`) about that axis and updates its
angles live: the rings about `U` and `W` tilt it, the ring about `N` turns it in its own plane.
One drag is one undo step. The pointer ray `r(s) = p + s·d` drives both:

```
arrow along unit a through o:  t = ((p − o)·a − ((p − o)·d)(a·d)/(d·d)) / (1 − (a·d)²/(d·d))
                               o' = o + (t_now − t_press) a                                  [MATH-3.2]
ring about unit a through o:   xᵢ = rᵢ ∩ {(x − o)·a = 0},  vᵢ = xᵢ − o
                               θ = atan2(a·(v₀ × v₁), v₀·v₁),   (U', W', N') = rot(a, θ)(U, W, N)  [MATH-3.3]
```

**Transform gizmo.** On the Modify tab, with something selected, the same gizmo sits at the
centre of the selection with the tool frame's axes. Dragging
transforms the selection live, as one undo step: an arrow moves it by `Δt = t_now − t_press`
along its axis (`[MATH-3.2]`), a ring rotates it about its axis through the centre by `θ`
(`[MATH-3.3]`) with any tool (there is no Rotate button), and with Scale an arrow of length `g`
scales along its axis about the centre so that its tip follows the pointer:

```
k = max((g + Δt) / g, 0.01)                                                            [MATH-3.4]
```

The handle under the pointer is highlighted; a right click on it, or holding the left button
on it for a second, asks for the value instead (a length, a factor or an angle).

From the keyboard, `Shift+←/→` and `Shift+↑/↓` move the origin along `U` and `W`, and
`Shift+Page Up/Down` along `N`, by 10 % of the scale of 100 %; the percentages can be typed.

"Along X / Y / Z in the rotated space" means along `U` / `W` / `N`. The zero POV gives the world
axes (`U = x̂`, `W = ŷ`, `N = ẑ`), so world-aligned work needs no special case. Sketch planes,
section slabs, soft-selection deformation and **all modelling tools** (§3.13) use this frame;
no tool has hidden world-axis assumptions.

### 3.4 Universal selection model `[MATH-4]`

One selection model serves **the whole program** — sketching, curves, weaving, meshes,
sculpting, solids, materials, export and Ruby. Tools may add defaults, never different rules.

**Kinds and identity.** Plane: curve, segment, anchor/node, handle, weave point, density sample,
shape, text, construction geometry, reference image, constraint, dimension. Mesh: vertex, edge,
face, loop, ring, boundary, shell. Object: body, group, component instance, plane, section plane,
slab, modifier volume. Document: tag, material, selection set, timeline feature, scene.
Every element has a **stable identity** — curve points as `(curve id, t)`, mesh elements by
source ids, solid faces by persistent naming — never raw indices.

**Filters.** One filter bar (also in Ruby) decides which kinds can be picked; presets can be saved.

**Pick methods**, identical wherever they apply: click; rubber band — left→right *window* (fully
inside), right→left *crossing* (touched); lasso; touch (drag a line across); paint (brush);
section slab; connected, loop/ring, grow/shrink, faces within an angle; similar (kind, tag,
material, definition, size within tolerance); query (`face.area < 1 mm² and material == "Red PLA"`);
all / none / invert. In the window: click, the section slab, all / none / invert and queries;
the region picks (rubber band, lasso, touch, paint) are in the scripting API, and come back to
the window with the curve tools in M4. Screen regions `R` act on projected elements `E`
`[MATH-4.3]`:

```
window(E, R)   ⇔ every vertex of E lies in R
crossing(E, R) ⇔ a vertex of E lies in R  ∨  an edge of E crosses ∂R  ∨  R lies inside a face of E
touch(E, L)    ⇔ dist(E, polyline L) ≤ 4 px        paint(E, L, r) ⇔ dist(E, L) ≤ r
```

**Operators** combine a pick `P` with the selection `S` `[MATH-4.4]`:

| replace | add (Shift) | subtract (Ctrl+Shift) | toggle (Ctrl) | intersect (Alt) |
|---------|-------------|-----------------------|---------------|-----------------|
| `P`     | `S ∪ P`     | `S ∖ P`               | `S △ P`       | `S ∩ P`         |

Any operator can be made **sticky**; with an active slab the sticky default is *add*.

**Section slab** — a layer of space oriented like a sketch plane:

```
slab = (origin o, POV p, depth D, mode),   m = plane normal of p (§3.2)
δ(x) = m · (x − o)                                                        [MATH-4.1]
inside ⇔ −D/2 ≤ δ ≤ D/2  ("centred")   |   inside ⇔ 0 ≤ δ ≤ D  ("in front")
```

The **section slab lies on the active sketch plane**, centred on it (`o` and `m` are the plane's
origin and normal, mode "centred"); section planes and slab picks keep their own `(o, p)`. It is
shown as a translucent orange band around the plane, bounded by its two faces; outside can be
dimmed or hidden (*isolate*). Edges/faces count as inside when all vertices are (window) or any
part is (crossing) `[MATH-4.2]`: a connected element's `δ` fills the interval between its least
and greatest value at the vertices, so it crosses the slab when that interval meets the slab's
range, even with no vertex inside (a box spanning a thin slab). Depth is typed, Ctrl+scroll, or a tool preset; the slab moves
and turns with the plane (typing, gizmo, *follow view*), or the plane and slab are **stepped
through the model** by `D`. On a flat sketch it appears as a **band**.

**Scope** (Select tab). *Anywhere*: clicks and *all* reach only what the view shows (not what a
hidden tag, the Cut mode, an isolated slab or a switched-on section plane hides). *In section*:
clicks and *all* reach only elements reaching into the slab, which is isolated so that only
what can be picked is drawn; going back to *Anywhere* turns the section view off and keeps the
selection. *Invert* always reaches the whole model, of the kinds already selected.

**Persistence.** A selection is **never lost implicitly**: it survives orbiting, view changes,
tool and plane switches and **slab rotations or moves**; only *replace*, *select none* or deleting
elements change it. The **selection history** lists every step (method, operator, filter, slab,
count); steps can be edited or disabled and the selection is recomputed. Selection steps have
their **own undo** (Ctrl+Alt+Z), separate from model undo.

**Selection sets.** Static (identities) or live (recipe: history or query, recomputed on change);
combinable with the operators; stored in `.skl`; usable by every tool.

**Soft falloff** (M9). A selection will carry the falloff of §3.8; transforms then move nearby
elements with weight `wᵢ`, shown as a heat map in 2D and 3D. (A first soft selection that only
showed weights was withdrawn in 0.3.4, §12.)

**Under edits.** Split elements pass selection to all children; merged elements are selected if
any parent was; vanished elements are reported, never silently dropped.

**Presentation.** One colour scheme (selected, hover, soft weight, inside slab) everywhere, counts
per kind in the status bar; every tool works *select → act* and *act → select*.

### 3.5 Curves

Piecewise **cubic Bézier splines** in plane coordinates `(s, t)` plus a plane reference (moving a
curve to another plane = changing one POV). Anchors: corner, smooth, symmetric, auto-smooth.
**Adding a point** splits a segment by de Casteljau and keeps the shape exactly `[MATH-5.1]`.
**Weave points** are shape-neutral markers at parameter `t` that take part in weaving.

### 3.6 Weaving (curves → 3D mesh) `[MATH-6]`

**Input.** Ordered curves `C₁ … C_k` (selection order or automatic by centroid along the view).
Each contributes anchors, weave points and density samples; if the selection (§3.4) contains
points of the curves, only those take part.

**Density** — *how many* points and rows:

- *along* the curves: spacing `h_along` (arc length), fixed count `N`, curvature-adaptive
  `h(t) = clamp(c / κ(t), h_min, h_max)`, or original points only;
- *across* the curves: spacing `h_across`; between curves `gap` apart,
  `ceil(gap / h_across) − 1` **intermediate rows** are interpolated linearly or by Catmull-Rom
  through up to four neighbouring curves `[MATH-6.2]`;
- **local multipliers** (×0.5 … ×8) on a selection or selection set;
- preview with expected vertex/face counts; editable later on the timeline (re-weave).

**Accuracy** — *how faithfully* (all tolerances accept expressions):

- **chordal** `ε_chord` (default 0.01 mm). For a cubic segment `P₀…P₃`:
  `n = ceil(√(M / (8·ε_chord)))`, `M = 6·max(|P₀−2P₁+P₂|, |P₁−2P₂+P₃|)` `[MATH-6.3]`;
  the sampler uses `max(n, density count)`, so density never lowers accuracy;
- **matching** `ε_match`: closer points are welded into one vertex;
- **maximum edge length** `L_max`: longer edges are refused and listed;
- **planarity** `ε_plan`: quads split along the shorter diagonal when the diagonals' midpoints
  differ by more than `ε_plan`;
- **angular** `α_max`: forces an intermediate row where neighbouring normals differ more;
- presets *Draft*, *Normal*, *Fine*, *Print* (`ε_chord` ≤ half the nozzle diameter, §3.12);
- an **accuracy report** (max/mean deviation, welds, refused edges, quad/tri ratio, face quality)
  is stored with the mesh.

**Algorithm**, for consecutive point rows `(Rᵢ, Rᵢ₊₁)` (curves and intermediate rows):

1. k-d tree on `Rᵢ₊₁`; join every `a ∈ Rᵢ` to its **nearest point** `b ∈ Rᵢ₊₁` (weld if `|a−b| < ε_match`);
2. repeat in reverse so no point is left unconnected;
3. **monotonic mode** (default): dynamic time warping, edges never cross;
4. fill ladder rungs with quads, or triangles beyond `ε_plan`.

Options: close loop, cap ends, tubes from closed curves. Each vertex stores its source
`(curve id, t)` (or neighbours + blend factor), the settings and the selection set, so a curve
edit **re-weaves** identically. Weaving defaults for selection: anchors/weave points/samples
first, slab depth preset **"one row"** (`D = h_across`).

### 3.7 Densification

Curve-side: resample (uniform, arc length, curvature) and re-weave, keeping the curve link.
Mesh-side: midpoint / Loop (triangles), Catmull-Clark (quads), on all or a selection; new
boundary vertices can be projected back onto their curves. Densification never increases the
deviation from the source curves `[MATH-7.1]`.

### 3.8 Soft-selection deformation `[MATH-8]`

The falloff maths `[MATH-8.1]`–`[MATH-8.3]` is in `sketch-core` and verified; the window and
the scripting API get the soft selection back together with the deformation itself in M9.

With selection centre `c`, inner radius `r_in`, outer radius `r_out`, frame `R` = the axes
`(U, W, N)` of the **active sketch plane** (§3.2; like the section slab, the falloff turns with the
plane), displacement `Δ` in frame coordinates:

```
dᵢ  = ‖ Rᵀ (xᵢ − c) ‖_A        (A = optional ellipsoid radii)                 [MATH-8.2]
τᵢ  = clamp((dᵢ − r_in) / (r_out − r_in), 0, 1)
wᵢ  = 1 − f(τᵢ)                 (f(0) = 0, f(1) = 1)                       [MATH-8.1]
xᵢ' = xᵢ + wᵢ · R · Δ
```

While a section is shown the radius rings are drawn where the falloff cuts the active plane
through `p`, not through the centre:

```
h  = (p − c) · N ,   ρ² = r² − (h / a_n)²
ring: (x_u / a_u)² + (x_w / a_w)² = ρ²  about  c + h·N   (none when ρ² ≤ 0)   [MATH-8.3]
```

Inside `r_in` the weight is exactly 1 — **sharp, full strength in the centre**; towards `r_out`
it fades — **soft edges**. Profiles: smoothstep (default), cosine, Gaussian, linear, constant,
user-drawn Bézier. Metric: Euclidean in the rotated space or geodesic. Operations: translate,
rotate, scale, inflate. Sculpted displacements are stored per `(curve id, t)` and survive re-weaving.

### 3.9 History timeline and user parameters

Every operation is a **feature** on an editable **timeline**; editing an earlier feature
recomputes later ones, failures are flagged. Direct modelling (no timeline) is the default for
new users. **User parameters** carry units and expressions usable in every numeric field,
e.g. `pov_z = tilt * 100 / 45`.

### 3.10 Sketch constraints

Coincident, horizontal/vertical (in `u`/`w`), parallel, perpendicular, tangent (G1), curvature (G2),
symmetric, equal, fixed; driving dimensions (distance, angle, radius, handle length). Solved per
plane by Levenberg–Marquardt; geometry is coloured under / fully / over-constrained.

### 3.11 POV patterns

**POV array**: copies of a curve on planes with interpolated POV (e.g. `p_z` 0 → 100 % in 10 steps
fans planes up from the floor like book pages), then weave — a rotated loft. With the scale of
100 % (§3.1) the planes can also be **spaced** by the POV vector `V(p, s)` or by a percent
length, e.g. ten planes `10 %` apart along `N`. **POV interpolation**
of the deformation frame gives twist and bend. **Mirror** across any POV plane, live.

### 3.12 Print materials

A **print material** has name, colour, type (PLA, PETG, ABS/ASA, TPU, PA, PVA, HIPS, resin…),
density, brand and **tool index** (extruder / AMS slot / MMU channel). Assignment levels (most
specific wins): body → painted face region → modifier volume. Before export bodies are made
**disjoint** by Boolean subtraction in **material priority** order, with optional interface
overlap. Painted regions travel as per-triangle materials or are extruded into volumes for
per-body formats. A **printer profile** holds build volume, tool count, nozzle and minimum
feature size.

### 3.13 Modelling tools in POV space `[MATH-13]`

Every 3D modelling tool works in a **tool frame** `(origin o, POV p)` with axes `U, W, N`
(§3.3) — exactly like sketch planes and slabs. The frame is set with the **same widget in every
tool**: **Position** X, Y, Z in the document unit, *Lock*, and a source that gives its turn
(its angles `[MATH-2.9]` are typed only in scripts):

| Source | Result |
|---|---|
| active sketch plane (default) | its origin and turn — extruding a sketch goes "straight out" of its plane |
| selection | the centre of the selection, turned as the active plane |
| typed | the position typed (scripts may also give angles, a POV or an expression) |
| picked face, edge, two or three points | converted to the **canonical POV** below |
| view / world | the view direction / the world axes |

**Canonical POV of a direction** (used whenever geometry is picked): for a wanted normal `m`,
`n = Q⁻¹·m = (m_z, m_y, −m_x)`, and

```
p = 100 · (0, n_y / n_x, n_z / n_x)        if n_x ≥ 1/2      (offsets from the floor plan only)
p = 100 · (n_x − 1, n_y, n_z)              otherwise                                [MATH-13.1]
```

so a face tilted 45° up towards +X reads `0 %, 0 %, 100 %`, a front face `−100 %, −100 %, 0 %`,
matching the presets. A picked direction keeps the frame's scale; picking **two points**
also sets the scale to their distance, so `100 %` is exactly the picked span. The frame is
drawn as a gizmo, can be **locked** across tool switches, and is always visible in the context
bar. The Measurements box accepts the origin (`origin 0; 0; 3 m`) and frame coordinates
(`u; w; n`).

**Transforms in the frame.** With `F = [U W N]` and the origin `o`, a tool's local transform `T`
acts on a world point as `x' = o + F·T·Fᵀ·(x − o)` — the world transform conjugated by the frame:

```
move by d = (d_u, d_w, d_n):      x' = x + F·d                                       [MATH-13.2]
rotate by θ about axis a ∈ {U,W,N} through o (right hand):
                                  x' = o + R(a, θ)·(x − o)                           [MATH-13.3]
scale by s = (s_u, s_w, s_n):     x' = o + F·diag(s)·Fᵀ·(x − o)                      [MATH-13.4]
mirror across U–W:                x' = x − 2·((x − o)·N)·N                           [MATH-13.5]
linear array, copy k = 1…c−1:     move by k·spacing along the axis
circular array about N:           rotate by k·φ, φ = angle/c for ±360°, angle/(c−1) otherwise
                                                                                     [MATH-13.6]
```

A move "by V" uses the frame's POV vector `V(p, s)` `[MATH-1.3]` (in frame coordinates
`Fᵀ·V`), so with a scale of 1 m it moves exactly 1 m along the POV direction (scripts only
since 0.3.4). A mirror (or a negative scale) flips the winding of the faces, so the renderer and the mesh export reverse
them to keep the faces pointing outwards.

| Tool | Use of the tool frame | Main options |
|---|---|---|
| **Extrude** (closed/open curves, sketch regions, text, mesh faces) | along `N` — perpendicular to the profile's plane by default, **oblique** for any other POV | distance, two-sided / symmetric, taper angle, up to point / face / body, new body / join / cut / intersect, **soft extrude** with the selection falloff (§3.8) |
| **Push/Pull** | extrude of a face along its own canonical POV | typed distance, pull to point, Ctrl = keep original face |
| **Revolve** | axis = `N` through `o` (or a picked edge → POV) | angle, full / partial, both directions |
| **Sweep / Follow Me** | profile in its POV plane; orientation kept relative to the frame or the path | twist, scale along path |
| **Loft** | sections on POV planes (e.g. a POV array, §3.11) | guide rails, closed loft |
| **Move / Rotate / Scale** | along / about `U`, `W`, `N` (rotation by the gizmo rings) | copies, non-uniform scale in the frame, typed values, in the section scope only the slice |
| **Cut out** (done, M3) | the section slab (§3.15) | closed for whole bodies, open for faces; Copy keeps the body |
| **Mirror** | across the `U–W` plane | keep original, merge seam |
| **Array** | linear along `U`/`W`/`N`, circular about `N`, along a path | count, spacing, angle |
| **Shell, Offset faces, Thicken** | thickness along face normals; `N` for directional thickening | inside / outside / both |
| **Draft** | pull direction = `N` | angle, neutral plane = `U–W` |
| **Split / Slice, Section** | the `U–W` plane (same as a slab mid-plane); builds on the cut of `[MATH-15.4]` | keep both, cap |
| **Project, Intersect with plane** | curves projected along `N`; intersection with the `U–W` plane | onto faces / bodies |
| **Mesh tools** (face extrude, inset, bevel, bridge, knife) | along `N` or along face normals | per face / region |
| **Deformers** (bend, twist, taper, stretch) | axis `N`, bend plane `U–N` | angle, falloff, POV interpolation |
| **Align / Orient** | turns an object so a picked face matches the frame's `U–W` plane | flip, keep position |

### 3.14 Camera and quaternion trackball `[MATH-14]`

The camera is `(pivot c, orientation q, distance d, projection)`. Orientation is a **unit
quaternion** — never Euler angles — so orbiting has no gimbal lock, no flips over the poles and
can be interpolated smoothly. It is stored as `[w, x, y, z]` in `.skl` and in the Ruby API.

**Mapping the pointer to the sphere** (Shoemake arcball with Bell's hyperbolic sheet, so dragging
outside the sphere still rotates smoothly). For a viewport `W × H`, `S = min(W, H)` and trackball
radius `r` (default 0.9):

```
x = (2·px − W) / S,   y = (H − 2·py) / S,   d² = x² + y²
z = √(r² − d²)            if d² ≤ r²/2                                      [MATH-14.1]
z = (r²/2) / √d²          otherwise
p = normalize(x, y, z)
```

**Drag rotation** from the press point `p₀` to the current point `p₁` (half-angle form: rotates by
exactly the angle between `p₀` and `p₁` about `p₀ × p₁`, in view coordinates):

```
q_drag = normalize(1 + p₀·p₁,  p₀ × p₁)                                    [MATH-14.2]
```

**Orientation update** — computed from the orientation at the press, not accumulated per event,
so a drag that returns to its start restores the view exactly and rounding cannot drift:

```
q = normalize(q_press ⊗ q_drag⁻¹)                                          [MATH-14.3]
eye = c + q ⊗ (0, 0, d) ⊗ q*,   view matrix = rotation(q*) · translation(−eye)
```

**Look at plane** turns the camera straight onto a plane from the side the camera is on (it
never jumps behind the plane), with `W` up, and moves the pivot to the plane's origin
(shortcut `Shift+V`, command palette, Plane tab, Ruby `Camera#look_at_plane`). With `b₀` the
camera's back axis before the turn:

```
q = quat([  u  w  m ])   if b₀·m ≥ 0   (in front of the plane or edge-on)
q = quat([ −u  w −m ])   otherwise     (behind it: U points left)
                         columns: right, up, back                                    [MATH-14.9]
```

**Animated transitions** (standard views, *look at plane*, navigation cube, zoom extents) use
**slerp** along the shortest arc, eased over 250 ms, and are instant when the system asks for
reduced motion:

```
if q₀·q₁ < 0: q₁ ← −q₁ ;  Ω = acos(q₀·q₁)
slerp(q₀, q₁, t) = (sin((1−t)Ω)·q₀ + sin(tΩ)·q₁) / sin Ω     (nlerp when Ω < 10⁻⁶)   [MATH-14.4]
```

Behaviour, as in common 3D programs:

- **Orbit** — middle-drag (or the orbit tool / two-finger touch); **pivot** = the surface point
  under the cursor at press time (depth buffer), else the selection centre, else the view centre.
- **Free trackball** (default) or **turntable** mode (keeps world `Z` up: yaw about `Z`, pitch
  about the view's `U` axis, both composed as quaternions); *level horizon* removes roll.
- **Pan** Shift+drag, **zoom in / out** with the wheel (towards the cursor), `+` / `−` keys and
  ribbon buttons (towards the view centre), **zoom extents** (Home), **dolly**; orthographic /
  perspective switch keeps the visible scale at the pivot.
- **Zoom towards a point** keeps the point under the pointer fixed on screen. With
  `x_n = 2px/W − 1`, `y_n = 1 − 2py/H`, `h = d·tan(fov/2)`:

  ```
  P  = c + right·x_n·h·W/H + up·y_n·h        (point under the pointer at the pivot's depth)
  c' = P + (c − P) / f,    d' = d / f        (f > 1 zooms in)                    [MATH-14.5]
  ```
- **Orbit about the point under the cursor.** A press over the object picks the surface point
  `P` (GPU picking, depth read back and unprojected); the drag rotates the view by
  `R = q·q_press⁻¹` and moves the pivot so that `P` stays fixed on screen:

  ```
  c' = P + R(c_press − P)                                                     [MATH-14.7]
  ```

  Over the background the view orbits about the pivot as before.
- **Navigation cube** in a corner: faces, edges and corners slerp to the 26 standard views;
  dragging it orbits like the trackball. A view is a direction `d = (x, y, z)`, each in
  `{−1, 0, 1}`, not all zero; the camera's back axis is `normalize(d)`, its up axis is world Z
  projected onto the view plane, except straight down (`d = (0, 0, 1)`, up = +Y) and straight up
  (`d = (0, 0, −1)`, up = −Y):

  ```
  back = d / |d|,  up = normalize(Z − (Z·back)·back),  right = up × back        [MATH-14.6]
  ```
- Keyboard orbit in 15° steps (quaternion products), useful for accessibility and tests.
- Optional inertia after release (off by default).

### 3.15 Rendering the 3D object and section display modes `[MATH-15]`

The **main window renders the document's 3D objects** — woven meshes, solids, curves on their
planes, planes, construction geometry and gizmos — with a headlight plus hemisphere lighting,
edge and silhouette lines, a distinct back-face colour (so the inside is readable when cut), MSAA
and thick anti-aliased lines. Selected and hovered elements get an outline **and** a tint, never
colour alone.

When a section slab (§3.4) is active, the user chooses a **section display mode** (Section
tab, Ctrl+M, or `view.section_mode =` in Ruby). The mode decides how the object is drawn so that the
**operations inside the object are emphasised**:

| Mode | Above the slab (`δ > D/2`) | Inside the slab | Below the slab | Cut faces |
|---|---|---|---|---|
| **Off** | normal | normal | normal | — (slab drawn as two planes) |
| **Highlight** | dimmed | **highlighted** | dimmed | section outline |
| **X-ray** | translucent | **highlighted**, hidden edges dashed | translucent | section outline |
| **Cut** | hidden | **highlighted** | normal | capped with section fill |
| **Isolate** (switch, any mode) | hidden | **highlighted** | hidden | both sides capped |

*Isolate* replaced the *Slab* mode in 0.3.4; it is independent of the mode buttons and works
in every mode, also Off; a switched-on section plane draws its own slab
(origin, angles, depth) in the chosen mode, or isolated when the mode is Off.

Rules:

- **Operations are highlighted inside the object.** While a tool works on elements inside the
  slab — selecting, soft deformation (heat map), extrude or weave preview, node sculpting,
  material painting — the affected elements and the preview are drawn in a separate
  **see-through pass** on top of the outer surfaces (reduced intensity and dashed where they are
  hidden), so the user sees what happens *inside* the object without cutting it.
- **The accumulated selection stays visible.** Elements selected at earlier slab positions keep a
  "selected elsewhere" marker even outside the current slab; ghosts of earlier slab positions can
  be shown from the selection history.
- **Section outline** — where the slab's two planes cut a mesh, closed polylines are computed
  (plane–triangle intersection, chained by shared edges) `[MATH-15.1]`, drawn as thick lines and
  exportable as curves.
- **Clipping** uses GPU clip distances for the two slab planes,
  `c_top = D/2 − δ(x)`, `c_bottom = δ(x) + D/2` (centred mode; `D − δ`, `δ` in front mode),
  where a negative value clips the fragment `[MATH-15.2]`; caps are drawn with the stencil buffer
  for watertight meshes, outline-only otherwise.
- **Section plane series** — *Slice into planes* adds section planes through the whole model in
  one step, parallel to the active plane, one slab depth `D` apart and in step with it: with the
  model spanning `lo … hi` along the plane's normal `N` from its origin `o`,
  `t_k = k·D` for every whole `k` whose slab `k·D − D/2 … k·D + D/2` overlaps the span,
  `⌊lo/D − ½⌋ + 1 ≤ k ≤ ⌈hi/D + ½⌉ − 1` (a flat model on the border of two slabs gets the
  one above), the planes through `o + t_k·N` `[MATH-15.3]` (at most 1000), so their slabs
  cover the whole model. Every section plane records the full turn and size of the
  plane it was made on and the slab depth (format version 4).
- **Transforms in the section** — in the section scope, Move, Rotate, Scale and Mirror first cut
  the slab out of the bodies that hold the selection and change only that slice. Each body is
  split by the slab's two planes: with `f(x) = m·(x − o)`, an edge from `a` to `b` whose ends lie
  strictly on either side of a level `ℓ` is cut at `t = (ℓ − f(a))/(f(b) − f(a))`,
  `x = a + t·(b − a)` `[MATH-15.4]`, and every cut is closed by flat faces: the open boundary
  edges on the plane, reversed, form loops; seen from outside the part, counter-clockwise loops
  are outlines and clockwise ones holes of the smallest outline holding them; a convex outline
  without holes is one face; any other region is ear-clipped after bridging its holes, its
  diagonals are flipped until they are locally Delaunay and neighbouring triangles are joined
  while they stay convex, so a ring is closed by a strip of quads. The
  slice becomes a new object beside its body (*Block slice*), what lies outside the slab stays,
  a body wholly in the slab moves whole, and the selection follows the slices; one undo step,
  also for a whole gizmo drag. With Copy on, the bodies stay whole and a copy of the slice is
  changed. Arrays and edits inside an open group or component do not cut; component instances
  are not cut. Stored with the transform (format version 5). The transform gizmo sits at the
  middle of the selection (in the section scope: its centre with the offset along the normal
  clamped into the slab), follows every change of the selection and is hidden without one.
- **Cut out** — on the Modify tab, *Cut out* takes what lies in the section slab out of the
  selection as a child object, in one undo step. A body selected whole (or in a selected group)
  is cut as above, both parts closed `[MATH-15.4]`; selected faces have only their parts in the
  slab cut out and nothing is closed, and a selected edge or vertex counts for the faces all of
  whose edges or corners are selected. Where a chosen face is cut on an edge it shares with
  another face, the new point is put into that face too, so the rest has an opening and no
  cracks. Each body cut becomes a group of its name, in its place and with its placement and
  tags, holding the body (its rest) and the slice (*Block slice*), which becomes the selection.
  With Copy on, the body stays whole. It needs the section in use (the *In section* scope, a
  section mode, isolation or a switched-on section plane). Stored as a `cut_out` feature
  (format version 6).
- **X-ray** uses weighted blended order-independent transparency.
- **Picking follows what is visible**: clipped elements cannot be picked, so a click in *Cut*
  mode or with *Isolate* reaches the inside of the object.
- Colours come from a colour-blind-safe palette; highlighted elements also get outlines and,
  for faces, a hatch pattern; the active mode is shown and announced for screen readers.
- Target: 60 fps with any section mode on 1 M triangles on a mid-range iGPU.

### 3.16 Units: metric and US customary `[MATH-16]`

Model space is always **millimetres**; units only change input and display. The user picks one of
**mm, cm, m** (metric) or **in, ft** (US customary; feet are shown as feet and inches) in the
ribbon; it is stored per document and applies everywhere — slab height and depth, lengths in the
Measurements box, readouts, grid spacing (10 mm metric, 1 in US) and the Ruby API.

```
1 cm = 10 mm,  1 m = 1000 mm,  1 in = 25.4 mm (exact, 1959),  1 ft = 12 in = 304.8 mm   [MATH-16.1]
```

- **Input** accepts a number with or without a unit, in any unit regardless of the chosen one:
  `25.4 mm`, `2,5 cm`, `0.5 m`, `1 in`, `1 1/2"`, `3' 6"`, `3 ft 6 in`, `5 cali`; a bare number uses
  the chosen unit; a bare number after feet means inches (`3' 6`). Both `.` and `,` are decimal
  separators. Invalid text is refused with *"Not a length"*.
- **Display** uses the chosen unit, trailing zeros removed, decimal comma in Polish, feet and
  inches as `3' 6"`.
- Lengths take fractions (`1/2 m`, `1 ¼ m`, `½ m`, also `1/4 %`); angles are shown and typed in
  degrees or radians, as chosen on the View tab next to the units (0.3.6).
- Later (M6): expressions mixing units (`2 in + 5 mm`) and per-dimension precision settings.

---

## 4. Architecture and technology

```
            sketchlinux (GTK 4 + libadwaita, Vulkan)                Ruby scripts / BDD steps
 sketch-app ─ sketch-render ─ sketch-doc ─ sketch-scripting ◄─ JSON-RPC ─►  sketchlinux gem
                                  │                            + binary         │
                    ┌─────────────┼──────────────┐            attachments       │ native ext
               sketch-core   sketch-solver   sketch-ops   sketch-print          ▼
                    ▲─────────────┴──────────────┴─────────── same crates ─ sketchlinux_native
```

| Area | Choice |
|---|---|
| Language | Rust (stable, edition 2024, MSRV in `rust-toolchain.toml`) |
| UI | GTK 4 + libadwaita (`gtk4-rs`, `libadwaita-rs`), GNOME HIG |
| Rendering | Vulkan 1.2+ via `ash`, `gpu-allocator`, WGSL → SPIR-V with naga at build time (pure Rust); shown in GTK via dma-buf `GdkDmabufTexture` (GTK ≥ 4.14), CPU-copy fallback; quaternion camera (`glam::DQuat`), clip distances and stencil caps for sections, weighted blended OIT for X-ray, compute shader for section outlines, ID buffer for picking |
| Geometry | `glam` (`f64` document, `f32` GPU), `kiddo` k-d tree, own LM solver on `nalgebra`, Manifold (Apache-2.0) for mesh Booleans |
| Files | `.skl` = zip of RON + CBOR; 3MF via own writer (`zip` + `quick-xml`) validated against lib3mf; STL, AMF, OBJ, glTF, PLY, SVG, DXF; MJCF for MuJoCo |
| Scripting | Ruby ≥ 3.3, out of process, JSON-RPC 2.0 over stdio with binary attachments / `memfd` shared memory |
| Native extensions | `magnus` + `rb-sys`, `rake-compiler`, `rb-sys-dock`; links `sketch-core`, `sketch-solver`, `sketch-ops` |
| i18n | gettext (`gettext-rs`), `po/en.po`, `po/pl.po`, shared with Ruby |
| Testing | `cucumber` gem (main BDD) + `cucumber` crate; RSpec, `rantly`, `proptest`, `insta`, `criterion`, `benchmark-ips`, `cargo-fuzz`, RuboCop; Mesa lavapipe in CI; MuJoCo through `mujoco-rs` (MIT, Linux test dependency) simulates exported models |
| Packaging | **AppImage** (`linuxdeploy`, GTK plugin, `appimagetool`; host Vulkan drivers) and a **Windows installer** (MSYS2 UCRT64 Rust and GTK, Inno Setup; system Vulkan driver). The Flatpak was dropped during M3 |
| CI | GitHub Actions: partial check on every pull request, full check every week and before every release (§6.4); `cargo-deny`; REUSE |
| Design | Penpot (open source) files in `design/`; GNOME Icon Library style symbolic icons |
| Later | OpenCASCADE (LGPL) for B-rep/STEP; slicer hand-off only via the slicer's own CLI |

The layout of the repository, file by file, is the map in [KNOWLEDGE.md §2](KNOWLEDGE.md#2-map-where-things-are).

---

## 5. User interface and experience

The UI follows the **GNOME Human Interface Guidelines** and libadwaita patterns, and the
established usability heuristics (visibility of state, match with the real world, user control
and undo, consistency, error prevention, recognition over recall, flexibility for experts,
minimalism, helpful errors, help in context). Rules in this section are binding for every
milestone, like §3.

### 5.1 Who we design for

| Persona | Comes from | Needs most |
|---|---|---|
| **Maker** — hobbyist printing functional parts | Tinkercad, slicers | quick results, printability, multi-material, guidance |
| **Sketcher** — architect / interior designer | SketchUp | inferences, Push/Pull, components, scenes, speed |
| **Designer** — illustrator moving to 3D | Inkscape | node tools, curves, effects, tracing |
| **Engineer** — precise parts | Fusion 360 | constraints, parameters, timeline, exact numbers |
| **Scripter** — automates and extends | Ruby | API, console, reproducibility |

Key journeys (`design/journeys/`), each turned into usability-test tasks: *first sketch in five
minutes*, *curves to woven mesh*, *slice-by-slice selection and sculpting*, *parametric part
with constraints*, *two-colour print export*, *write a first extension*.

### 5.2 Principles

- **Learnable in minutes, fast for years.** Sensible defaults, the **context bar** always says
  what the active tool expects next ("Click the second point or type a length"), and every action
  also has a shortcut, a command-palette entry and a Ruby call.
- **Progressive disclosure.** Basic options visible, advanced ones in expanders or the inspector;
  the timeline, constraints and accuracy settings stay out of the way until used.
- **Direct manipulation + exact input.** Drag with live preview and snapping, or type values
  (expressions, units) into the Measurements box at any moment; both give the same result.
- **Always visible state.** Active plane (with its POV), slab, selection filter, operator,
  units and timeline position are shown in the context bar — never hidden modes.
- **Forgiveness instead of confirmation.** Everything is undoable (model and selection), so no
  "Are you sure?" dialogs except for irreversible data loss; destructive actions show a toast
  with *Undo*.
- **Prevent errors, explain the rest.** Invalid input is refused inline (e.g. a zero-length POV)
  with a reason and a fix; errors never block the window; messages are short, in plain language,
  in both UI languages.
- **Consistency.** One selection model (§3.4), one transform gizmo, one Measurements box, the same
  shortcuts in 2D and 3D, the same terms in UI, docs and Ruby API.
- **Respect the user's focus.** No pop-ups during work; long operations (weaving, Booleans,
  export) run in the background with progress and *Cancel*; autosave and crash recovery.
- **Responsiveness is a feature.** Visual feedback < 100 ms, previews at interactive rates,
  60 fps navigation; if something takes longer, show it.

### 5.3 Main window

```
┌───────────────────────────────────────────────────────────────────────────────────┐
│ ↶ ↷              model.skl — SketchLinux                    [⌕ Command] [◧] [☰]   │ header bar
├───────────────────────────────────────────────────────────────────────────────────┤
│ [View] [Plane] [Section] [Select] [Modify] (+ Draw, Weave, Model, Print later)     │ ribbon tabs
│  ↖     ✎    〰     ⋈    │  ◧    ◨    ◩    ◈  │  ⊕     ⊖     ⤢   │ ⟳      ◫   │ mm ▾ │ ribbon
│ Select Pen Curve Weave  │ Front Right Top Iso │ Zoom+ Zoom− All │ Turn- Par- │ Units│
│        Tools            │       Views         │      Zoom       │   Orbit    │      │
├──────────────────────────────────────────────────────────────────┬────────────────┤
│                                                                  │ Inspector      │
│                     3D viewport (§3.14–3.15)                     │  Selection     │
│                                                                  │  Weave / Mesh  │
│  ⓘ Drag to orbit, Shift+drag to pan, scroll to zoom    renderer  │  Outliner ·    │
├──────────────────────────────────────────────────────────────────┴────────────────┤
│ Measurements [ 0; 0; 100 mm  ]   Plane: Custom (0 mm; 0 mm; 100 mm · 0°; 0°; 0°)  │ context bar
└───────────────────────────────────────────────────────────────────────────────────┘
```

- **Header bar**: undo/redo, document title, command palette, inspector toggle, primary menu.
- **Ribbon** instead of a tool palette: tabs (*View, Plane, Section, Select, Modify* now; *Draw,
  Weave, Model, Print* added as their milestones land) with **groups** of large buttons. Every button shows a
  **UTF-8 symbol** (no image assets needed, scales with text size and themes, e.g. `↖ ✎ ⊕ ⊖ ⤢ ⟳ ◧
  ◐ ▤`) above a short caption, and a **tooltip** with the full name, a one-line hint and the
  shortcut. Groups have captions; fields (POV percentages, slab height/depth) sit directly in
  the ribbon. The ribbon can be collapsed to its tabs (double-click a tab) and keeps keyboard
  navigation (Alt+letter to open a tab). Symbols are chosen from fonts available on GNOME
  (Adwaita/DejaVu/Noto), never emoji, and every button also has an accessible label.
- **Plane tab**: three length fields for the position of the origin (X, Y, Z in the document's
  unit; `1 cm` is converted, `50 %` is a percent of the scale of 100 %; Enter applies, invalid
  input is marked and explained in a toast), the plane's width × height and named planes; the
  gizmo turns the plane (angles `[MATH-2.9]` also in the Measurements box); presets and picking
  the origin by a click are in the command palette.
- **Section tab**: the section view (Off · Highlight · X-ray · Cut, *Isolate* beside them),
  the slab depth, *Follow view*, section planes and *Slice into planes*.
- **Select tab**: filter, operator, scope (*Anywhere* / *In section*), All, None, Invert and
  Query; the selection history and sets are in the side panel.
- **Modify tab**: the tool frame (§3.13), Move, Scale, Mirror, Array, Delete and Cut out, Copy.
- **Viewport**: renders the 3D object (§3.15); navigation never needs a tool switch — quaternion
  trackball orbit around the point under the cursor (middle-drag), Shift+middle pan, wheel zoom to
  cursor, touchpad gestures, navigation cube with animated views (§3.14); hover pre-highlights what
  a click would pick.
- **Inspector** (right, `AdwOverlaySplitView`): context-sensitive properties of the selection
  and active tool; panels for plane/POV, slab, weave settings, materials; outliner, selection
  history and timeline as tabs.
- **Context bar** (bottom): Measurements box (plane position, angles or scale; the slab depth
  on the Section tab; amounts of the Modify tools), active plane with its position and angles,
  slab/filter/operator, units; clicking any
  item opens its setting. Instruction text and renderer status sit on the viewport's edge.
- **Timeline** strip (when enabled) along the bottom, Fusion-style.
- Standard libadwaita components: `AdwToast` for notifications, `AdwPreferencesDialog`,
  `AdwAboutDialog`, `AdwStatusPage` for empty states, `GtkShortcutsWindow`.

### 5.4 Adaptive and multi-device

- Breakpoints (`AdwBreakpoint`): wide — all panels; medium — inspector as overlay, ribbon
  captions hidden; narrow (≥ 360 px, tablets, convertibles) — ribbon collapsed to tabs with a
  scrollable row of symbols, inspector as a bottom sheet. *(M3: a ribbon wider than the window
  shows arrows at its edges that scroll it while pointed at; below 640 sp the tabs become a menu
  and the header bar moves Open, Save, the palette and the inspector into the main menu.)*
- Touch and pen: targets ≥ 44 × 44 px in touch mode, two-finger orbit/zoom, pen pressure for
  pencil and sculpt brushes, palm rejection while drawing.
- HiDPI and fractional scaling; light, dark and high-contrast styles; system accent colour.

### 5.5 Accessibility and internationalisation

- Every control has an accessible name, role and description (AT-SPI); tested with **Orca** and
  Accerciser; `@a11y` scenarios in CI.
- **Complete keyboard operation**, including the viewport: move a 3D cursor, pick, type
  coordinates; visible focus everywhere.
- Information is never carried by colour alone: axes have letters as well as colours, selection
  uses outline + tint, heat maps offer colour-blind-safe palettes and a numeric readout.
- Respect system settings: text size, reduced motion (no animated transitions), high contrast.
- Screen-reader announcements for measurements, snapping results and errors.
- Layouts tolerate ~30 % longer Polish strings; number input follows the locale (**decimal comma**
  in Polish, both separators accepted); units and plural forms via gettext; no text in images.

### 5.6 Design process

1. **Before implementation**: user journey → low-fidelity sketch → Penpot mockup in `design/`,
   linked from the feature's PR together with its `.feature` file.
2. **Design review** in the PR: HIG checklist, heuristics, accessibility, both languages,
   screenshots in light and dark style.
3. **Usability test per milestone**: 5 participants from the matching personas (Polish and
   English speakers), think-aloud, journey tasks; measured task success, time on task, errors and
   SUS; findings filed as issues, critical ones block the milestone. Report in `design/usability/`.
4. **Measure, then change defaults**: opt-in, local-only usage statistics (never uploaded
   without explicit consent) and test results decide defaults and tool placement.
5. **Help in context**: tooltips, context-bar hints, *Learn more* links to Yelp/HTML help pages,
   short interactive tutorials for each key journey, the component library on the empty
   document (it replaced the sample files in M3).

### 5.7 Distribution as part of the experience

- **AppImage**: one file, no installation, works on any recent distribution.
- **Windows installer** (`SketchLinux-<version>-x86_64-setup.exe`): installs for all users or
  only the current one, adds a Start menu entry, opens `.skl` documents and can be uninstalled;
  the program carries GTK, libadwaita and its translations, the Vulkan driver comes with the
  graphics driver. Documents, autosaves and settings are kept in the user's Windows folders.
- Both builds carry the same features, icons and translations; the AppImage also carries the
  AppStream metadata and the desktop file.
- The Flatpak was withdrawn during M3 in favour of the Windows installer (§12).

---

### 5.8 User manual in the GitHub Wiki

The user manual lives in the project's [GitHub Wiki](https://github.com/InzLukaszFuszara/SketchLinux/wiki).
It is written for people who use the program, not for contributors: what a tool is for, how to
do a task step by step, what the program shows and what to do when something goes wrong.
Developer documentation stays in `docs/` and the Ruby API reference in the gem.

- **Sources in the repository.** The pages live in `docs/wiki/` and are changed in pull
  requests together with the code they describe, so they are reviewed like code. After a merge
  to `main`, `.github/workflows/wiki.yml` publishes them to the Wiki. The Wiki itself is only a
  copy: an edit made there directly is overwritten.

- **Written with every milestone.** A milestone is not done until the manual describes every
  feature it added or changed. The pages are written while the milestone is built, not after
  the release.
- **Structure:** *Home* (what SketchLinux is, installation from the AppImage and the Windows installer),
  *Getting started*, one page per area (window and navigation, documents and files, undo and
  timeline, selection, planes, curves, …), *Keyboard shortcuts*, *Scripting with Ruby* (a
  short introduction that links to the API reference), *Troubleshooting* and *Release history*
  (links to the release notes).
- **Matches the program:** button names, menu paths and shortcuts are the ones the program
  shows (in English). Screenshots come from `design/screenshots/` of the same version.
  Behaviour is described as in the milestone's `features/*.feature`, so the manual and the
  tests do not drift apart.
- **Languages:** English first; a Polish quick start (*Pierwsze kroki*) and, where translated,
  Polish versions of the pages with a `-pl` suffix.
- **Licence:** CC BY-SA 4.0, stated on *Home* (the Wiki is a separate repository and is not
  covered by `REUSE.toml`).
- A page that describes a feature not yet released says from which version it applies.

## 6. Quality

A milestone is **done** only when, in CI: its scenarios pass in both BDD runners (on the native
build and the AppImage; the Windows installer passes its smoke tests), the API coverage report has no gaps, its formulas pass
mathematical verification, and benchmarks meet their targets — **and** its UI passed the design
review and usability test of §5.6, **the full check passes on the milestone's final
commit** (§6.4), and **the user manual in the GitHub Wiki describes what the milestone added**
(§5.8).

### 6.1 BDD through the Ruby API

1. Every feature starts as a `.feature` file in [`features/`](features/) (English Gherkin),
   reviewed in a PR before implementation; files are tagged with their milestone (`@M7`).
2. **Ruby step definitions drive the real program** — `sketchlinux --headless --rpc=stdio`, or
   the AppImage in release jobs — **only through the public gem**. No back doors: if a step needs
   something the API cannot do, the API is extended. A feature that is not scriptable is not done.
3. The fast Rust runner (`cargo test -p sketch-doc --test bdd`) runs `@core` scenarios against the crates.

| Tag | Extra check performed by the runner |
|---|---|
| `@undoable` | undo the `When` steps → document hash unchanged; redo → `Then` passes again |
| `@persist` | save `.skl`, reopen, re-run `Then` |
| `@i18n` | run in `en` and `pl`; Polish text must exist and differ |
| `@render` | Vulkan on lavapipe, perceptual diff against `features/reference/` |
| `@ui` | widgets driven through AT-SPI |
| `@a11y` | every reachable widget has an accessible name/role, is keyboard reachable, meets contrast |
| `@core`, `@slow` | Rust runner only · nightly only |

Fresh document per scenario (`SketchLinux.reset!`); on failure the document, RPC log and a
screenshot are kept as CI artefacts. The RPC host records called methods; unexercised public
methods fail CI. Exported files are checked by independent tools (3MF validator, mesh validity,
parsing SVG/DXF back). Expected numbers come from the oracle (§6.2) unless trivially obvious.

```ruby
# features/step_definitions/plane_steps.rb
When("I set the sketch plane vector to {float} % X, {float} % Y, {float} % Z") do |x, y, z|
  @error = capture_api_error { doc.active_plane.pov = [x, y, z] }
end

Then("the sketch plane normal should be approximately {vector}") do |expected|
  expect(doc.active_plane.normal).to be_within(1e-4).of_vector(expected)
end
```

#### Visual tests (AI review of snapshot sequences)

Scenarios in [`visual/features/`](visual/features/) drive the real window **with the mouse**:
clicks, long presses, drags with the left, right and middle button, and the wheel. The keyboard
only types values into fields the window shows. A snapshot is taken **after every operation**:
a screenshot, a text snapshot (the accessibility report) or both, as the scenario's tags say
(`@visual`, `@text`, both). Claude reviews the whole sequence against the scenario and the IDs in
[`visual/preferred-behaviours.md`](visual/preferred-behaviours.md), and answers in `[INFO]`,
`[WARNING]` and `[ERROR]` lines. An `[ERROR]` line fails the sequence.

The work is done by the [VisualBDD_AI](https://github.com/InzLukaszFuszara/VisualBDD_AI) gem.
SketchLinux pins the standalone repository revision in its Gemfile. By default the review happens in the Claude
Code chat (skill `visual-review`); the Claude API is an option (`VISUALBDD_AI_JUDGE=api`).

- Most visual scenarios are translations of BDD scenarios (a line "Translated from …");
  `visual/translation.yml` says why the others have none, and
  `features/visual/plans/translation.log` lists both.
- The feature files are converted to JSON plans (`rake visual:convert`, `features/visual/plans/`):
  every scenario's mode and mouse and keyboard operations, which `visualbdd_ai replay` runs
  again without Cucumber; problems go to `features/visual/plans/conversion.log`.
- The gem's offline unit tests (`rake spec:visual`) are part of `rake`, and so is the check
  that the plans and the translation log match the feature files (`rake visual:plans`).
- The suite itself (`rake visual`) is opt-in: it needs a display.
- It complements `@render` and `@ui`. It is a tool for the design review of §5.6, not a gate.

### 6.2 Independent mathematical verification

BDD proves behaviour; this proves the **geometry**. It runs without GTK, Vulkan or the program
(`bundle exec rake verify:math`, `cargo test -p sketch-core`).

- **Oracle** — `verification/oracle/`, pure Ruby, written **from §3, never ported from Rust**, ideally
  by another contributor; exact `Rational` arithmetic where formulas are rational, `BigDecimal`
  (50 digits) for roots and trigonometry.
- **Formula coverage** — every `[MATH-x.y]` has tests; uncovered formulas of finished milestones fail CI.
- **Checks** — closed-form fixtures with derivations · invariants (`|m| = 1`, right-handed
  `u, w, m`, de Casteljau identity, falloff in `[0,1]` and monotone, manifold meshes with Euler
  characteristic 2/0/1, `|A∪B| = |A|+|B|−|A∩B|`, chordal bound) · **differential** tests Rust
  (through the native extension) vs oracle on thousands of seeded random inputs, fresh seeds
  nightly, failures saved as fixtures · **metamorphic** tests (rotation/translation equivariance,
  scaling `k, k², k³`, curve-order independence, bit-identical re-weave) · Hausdorff distance to
  analytic surfaces · exact robust predicates on near-degenerate input · `cargo-fuzz` (no
  panics, NaNs, endless loops).

```ruby
RSpec.describe "[MATH-2.1] plane normal" do
  it("is exact for presets") { expect(Oracle::Plane.normal([-100, -100, 0])).to eq([0, -1, 0]) }
  it "matches Rust on random POVs" do
    property_of { array(3) { range(-500, 500) } }.check(5_000) do |pov|
      next if Oracle::Pov.degenerate?(pov)
      expect(SketchLinux::Native::Plane.frame(pov)).to be_within(1e-12).of_frame(Oracle::Plane.frame(pov))
    end
  end
end
```

### 6.3 Performance and native Ruby extensions

- The gem ships `sketchlinux_native` built from the **same crates as the program**: identical
  results at native speed (POV maths, Bézier sampling/fitting, k-d queries, weave previews,
  offsets, Booleans, noise, mesh analysis); long calls release the GVL.
- Large data moves as packed `f64`/`u32` attachments or shared memory, never as JSON arrays.
- **Optimisation rule:** a hot loop found by profiling a script or bundled extension moves into
  Rust, with a Rust test, an oracle test and a benchmark.
- Template `rake sketchlinux:new_native_extension` for third-party native extensions.
- Precompiled gems for `x86_64-linux` and `aarch64-linux` per Ruby minor version; source build
  as fallback; the AppImage bundles a matching Ruby + gem.
- Targets: native ≥ 20× pure Ruby for sampling and weaving, ≥ 10× for mesh analysis; 100 curves ×
  500 points woven in < 50 ms; 60 fps orbiting 1 M segments on a mid-range iGPU.

```ruby
pts  = SketchLinux::Native::Bezier.sample_many(curves, chordal_tolerance: 0.01)
mesh = SketchLinux::Native::Weave.preview(pts, h_across: 2.0)
doc.meshes.add_packed(mesh.vertices_f64, mesh.faces_u32)
```

### 6.4 The partial check, the full check and every milestone

**Partial check** (`.github/workflows/ci.yml`), on every pull request and push to `main`: the
same steps a change goes through before it is committed — `cargo fmt --check`, `cargo clippy
-D warnings`, `cargo test` (with the MuJoCo physics tests, `scripts/fetch-mujoco.sh`),
`bundle exec rake` (RuboCop, gem specs, translations, BDD in English and Polish, mathematical
verification) and `reuse lint`. The commands are listed in [KNOWLEDGE.md §4](KNOWLEDGE.md#4-commands).

**Full check** (the Nightly workflow, `.github/workflows/nightly.yml`), every Sunday, by hand,
and as part of every release; the release workflow publishes nothing unless it passes on the
release commit. It contains:

- the partial check;
- the packages built, installed and tested as users get them
  (`.github/workflows/packages.yml`): the AppImage (window smoke test, BDD against it), the
  Windows installer (silent install, JSON-RPC smoke test of the installed program, window
  smoke test) and the gems (precompiled and source, installed outside the repository);
- Clippy for the Windows target, `cargo deny` licences and a Vulkan probe on lavapipe;

- `cargo-fuzz` on every target in `fuzz/fuzz_targets/` (a target missing from the workflow fails
  the job);
- property tests (`PROPTEST_CASES=4096`) and mathematical verification with fresh seeds;
- every BDD scenario in random order, in English and Polish;
- criterion benchmarks against the roadmap targets (`scripts/check-criterion.rb`) and `rake bench`;
  on the shared CI runners a CPU target fails only above 1.5 × the target
  (`CRITERION_CI_FACTOR`), and a mean between the two is reported as over target;
- `cargo audit` of the workspace and the fuzz targets.

**After every milestone**, before its release:

1. The Nightly suite is **extended to the milestone's new code**. Every new parser, file format or importer gets a fuzz
   target. Every new invariant gets a property test. Every new performance target from the
   milestone gets a criterion benchmark checked by `scripts/check-criterion.rb`.
2. The **full check is run on the milestone's final commit** and must be green; the run is
   linked in the milestone's status.

Mutation testing (`cargo mutants`) is not part of CI or the full check: it takes hours, and is
run by hand on the crates a milestone changed (CONTRIBUTING.md).

---

## 7. Milestones

Each milestone builds only on earlier ones. Versions follow SemVer; the file format may change
before 1.0, with a migration tool from M2 onwards. Every milestone ends with the same two
steps before its release: the **full check**, extended to the milestone's new code, passes
on the final commit (§6.4), and the **user manual in the GitHub Wiki** covers what the
milestone added (§5.8).

| # | Version | Goal | Ruby API added | Scenarios |
|---|---|---|---|---|
| M0 | 0.0.x | Foundation, test harness, AppImage (+ Flatpak, withdrawn), design base | `version`, `reset!`, `Testing` | — |
| M1 | 0.1 | Application shell with ribbon, 3D object rendering, quaternion trackball, zoom, units | `Camera` (quaternion, pivot, `zoom`, `set_view`, `cube_views`, `drag(about:)`), `View#screenshot`, `#pick`, `#select`, `#style`, `Units` | `viewport_navigation`, `units`, `accessibility` |
| M2 | 0.2 | Document, undo, timeline, universal selection | `Document`, `Selection`, `SelectionSet`, `Timeline`, `Component` | `selection_rules` |
| M3 | 0.3 | Planes, POV with the scale of 100 %, tool frame, slabs with section display modes and section planes, transforms, Cut out | `Pov`, `Plane`, `ToolFrame`, `SectionSlab`, `View#section_mode`, `Transform` (with `cut_out`) | `planes`, `selection_slabs`, `section_rendering`, `section_planes`, `section_transforms`, `cut_out`, `tool_frame`, `transform_tools` |
| M4 | 0.4 | Bézier curve tools | `Curve`, `Anchor`, `WeavePoint` | — |
| M5 | 0.5 | Advanced plane editing (Inkscape) | `Shape`, `CurveEffect`, `ReferenceImage` | `curve_preparation`, `node_editing`, `path_operations` |
| M6 | 0.6 | Constraints and user parameters | `Constraint`, `Dimension`, `Parameter` | `constraints_parameters` |
| M7 | 0.7 | Weaving with density, accuracy, selection | `Mesh`, `weave`, `WeaveSettings` | `weaving` |
| M8 | 0.8 | Densification and Form mode | `densify`, `FormCage` | — |
| M9 | 0.9 | Soft selection and sculpting in rotated space | `SoftFalloff`, `Sculpt`, `Brush` | `soft_deformation` |
| M10 | 0.10 | Solid and modelling operations in the tool frame | `Extrude`, `PushPull`, `Revolve`, `Sweep`, `Loft`, `Shell`, `Draft`, `Split`, `Boolean` | `solids_timeline`, `modelling_pov` |
| M11 | 0.11 | Ruby extension platform | `extension`, `Ui`, `Native` (complete) | extension features |
| M12 | 0.12 | Interoperability and presentation | importers, exporters, `Scene`, `Style` | — |
| M13 | 0.13 | 3D printing, multi-material | `PrintMaterial`, `PrinterProfile`, `export_3mf` | `print_export` |
| M14 | 1.0 | Release | frozen API v1 | all |

### M0 — Foundation

- [x] Cargo workspace with all crates; `rustfmt`, `clippy`, `cargo-deny`, REUSE headers, `LICENSE` files
- [x] `sketchlinux --headless --rpc=stdio`, JSON-RPC framing, `sketch-scripting` host, gem skeleton
      with `SketchLinux::Testing`; Ruby cucumber runner green on `planes.feature` (en + pl)
- [x] API coverage report (warning now; `SKETCHLINUX_STRICT_API_COVERAGE` makes it fail)
- [x] Rust cucumber runner for `@core`; lavapipe in CI
- [x] Native extension exposing `sketch-core` (plane frame, canonical POV, slab, falloff, Bézier)
- [x] Gems: standalone staging (own Cargo workspace, vendored `sketch-core`), precompiled gems
      for `x86_64-linux` and `aarch64-linux` (rb-sys-dock) and a source gem that builds with Cargo;
      CI installs both outside the repository
- [x] Benchmark harness: criterion (`cargo bench -p sketch-core --bench geometry`) and native vs
      pure Ruby with targets (`rake bench`: Bézier sampling ×57, section outline ×52 locally)
- [x] `verification/` harness: exact oracle, fixtures, `rantly`, differential tests against the native
      extension, formula coverage (19/19 implemented formulas verified)
- [x] Nightly workflow (completed in M2, now the full check of §6.4): `cargo-fuzz` on every
      target, verification and property tests with fresh seeds, scenarios in random order (en
      and pl), criterion targets, `cargo audit`; **every release runs it first** and publishes
      nothing if it fails. Mutation testing ran there until M3 and is now done by hand (§12;
      equivalent mutants with reasons in `.cargo/mutants.toml`)
- [x] Translations `en`/`pl` embedded at build time, completeness check (`rake i18n:check`)
- [x] GitHub Actions (build, lint, tests, BDD, verification, licences, packages); CONTRIBUTING,
      templates; the Flatpak built then was withdrawn in M3 (§12)
- [x] **Design base** in `design/`: personas, key user journeys, HIG checklist, M0 screenshots
- [x] Mockups of the main window as Penpot-importable SVG (wide, medium, narrow; English and
      Polish) in `design/mockups/m1/`
- [x] Usability recruitment kit: quotas, channels and privacy rules, screener and consent
      (English, Polish), anonymised register, M1 test plan, SUS (English, Polish)
- [x] Recruit the first five participants (people, not code: organised by the maintainers;
      the first test with them took place during M2)

**Exit:** the packages open a libadwaita window titled "SketchLinux" in English and in Polish
(window smoke test with screenshots in CI), and the test suites run in CI against them — BDD
against the AppImage, Rust tests, verification and gem installation. Done; the Flatpak of
that time is now the Windows installer (§12).

### M1 — Application shell and Vulkan viewport

- [x] **Ribbon** with UTF-8 symbols, captions and tooltips (tabs View, Plane, Section; Select since M2)
- [x] Context bar with the Measurements box (typed plane vector; `height; depth` on Section)
- [x] **Inspector sidebar** (selection, object, view, plane; F9) that becomes a sheet on narrow
      windows; ribbon collapse (Ctrl+F1, double-click a tab) and Alt+letter tabs; adaptive
      breakpoints at 1000 sp and 640 sp (§5.4)
- [x] **Command palette** (Ctrl+K), keyboard shortcuts window (Ctrl+?), preferences dialog
      (Ctrl+,), about dialog, toasts, empty state (sample files, replaced by the component
      library in M3) and a first-run welcome —
      all built from one command registry
- [x] **Units** mm, cm, m, in, ft (§3.16) with input in any unit, decimal comma in Polish, unit
      switching in the ribbon, unit-dependent grid; [x] stored per document (M2)
- [x] **Plane vector typed on the keyboard** (three fields and Measurements box) with tilt readout
      and the active plane drawn as its own grid

- [x] Device selection, off-screen rendering (WGSL shaders compiled to SPIR-V by naga at build
      time), CPU-copy path into GTK; `--probe-vulkan`, `--render=out.png`
- [x] **dma-buf sharing with GTK** (exported linear buffer, `GdkDmabufTexture`) with automatic
      fallback to the CPU copy; **diagnostics page** in Preferences (device, driver, transfer
      path, dma-buf error, frame time; copy to clipboard)
- [x] **3D object rendering in the main window** (§3.15): headlight + hemisphere lighting,
      back-face colour, woven edges, 2× supersampling; sample objects vase, torus, cylinder
- [x] **Silhouettes**, selection/hover outline and tint (never colour alone), curves and planes
- [x] Grid and RGB axes with **axis letters**, **horizon**, **dark theme** following the system style
- [x] **Quaternion camera** `[MATH-14.1…14.4]` in `sketch-core` with oracle and differential tests
- [x] **Trackball orbit** (free / turntable), level horizon, pan (Shift+drag), keyboard orbit in
      15° steps; **zoom in / out** towards the cursor (wheel) or the view centre (`+`/`−`, ribbon)
      `[MATH-14.5]`, zoom extents (Home), parallel projection toggle, view keys 1/3/7/0
- [x] **Orbit about the point under the cursor** `[MATH-14.7]`
- [x] Standard views with slerp transitions (reduced-motion aware); **full navigation cube with 26
      views** `[MATH-14.6]`
- [x] **GPU picking** (ID buffer) for points, curves, edges, faces; click selection (Shift adds,
      Ctrl toggles, Esc clears), hover highlight; section modes Cut and Slab (now Isolate) are respected

**Exit:** `viewport_navigation.feature` passes; 60 fps orbiting of 1 M segments on a mid-range
iGPU; `@render` and `@a11y` scenarios work on lavapipe; first usability test of navigation
(orbit, pan, zoom, standard views).

Status of the exit criteria: `viewport_navigation.feature` passes (no `@pending` left);
`@render` and `@a11y` (`accessibility.feature`, GTK's test AT context under Xvfb) run on lavapipe
in CI. The first usability test with participants (§5.6) took place during M2. Still open:
measuring 60 fps on a real mid-range iGPU (lavapipe cannot show it).

### M2 — Document, undo, timeline and universal selection

- [x] Document model, command undo/redo with drag merging, `.skl` v0 with autosave, crash recovery
      and format versioning + migration (`sketchlinux --migrate`) — [docs/file-format.md](docs/file-format.md)
- [x] **Timeline infrastructure**: every operation is a feature (roll-back marker, suppress,
      error flags); direct-modelling mode as the default
- [x] Groups, **components** (instances, make unique), tags, outliner
- [x] **CC component library**: 100 bundled CC BY-SA 4.0 parts in 7 categories plus the user's
      folders of `.skl` files; search in the interface language, insert by drag-and-drop onto
      the active plane — [data/library/README.md](data/library/README.md)
- [x] **Universal selection** (§3.4): stable identity, filter bar, all pick methods except slabs,
      operators with sticky mode, persistence, selection history with recomputation, separate
      selection undo, static and live sets, split/merge/vanish rules, common highlight colours;
      queries — [docs/selection-queries.md](docs/selection-queries.md) `[MATH-4.3]` `[MATH-4.4]`
- [x] Recent files via portal, drag-and-drop open
- [x] Nightly suite extended to M2 (§6.4): `cargo-mutants` on `sketch-doc`, fuzz targets for the
      `.skl` loader and the query parser, property tests of ids and selection lineage, the
      rubber-band benchmark target; [ ] full Nightly run green on the 0.2.0 release commit
- [x] User manual in the Wiki (§5.8), sources in `docs/wiki/`, published by `wiki.yml`:
      *Home*, *Getting started*, *Window and navigation* (M1), *Documents and files*, *Undo and
      timeline*, *Selection* (with queries), *Groups, components and tags*, *Keyboard
      shortcuts*, *Scripting with Ruby*, *Troubleshooting*, *Release history*, *Pierwsze kroki*

**Exit:** `selection_rules.feature` passes; every edit is undoable and recorded on the timeline.

Status of the exit criteria: `selection_rules.feature` passes; its curve rows are tagged
`@M4 @pending` until curves exist. Every scenario that edits the document is tagged
`@undoable`: after the scenario, undoing every step restores the starting state hash and
redoing restores the final one; the timeline records each edit (`timeline.feature`). The
JSON-RPC coverage report lists no uncalled methods. Translations are complete
(`rake i18n:check`). The usability test with participants (§5.6) was carried out in M2.

### M3 — Planes, POV, section slabs and transforms

(Named *… and soft falloff* until 0.3.4; the soft selection moved to M9.)

- [x] `Pov`, plane and frame maths `[MATH-1…3]` in `sketch-core`; planes are document
      objects (add, rename, delete, origin, active plane — all undoable and saved); Ruby
      `SketchLinux::Pov` and `Document#planes`; metamorphic frame check in the oracle
- [x] **Scale of 100 %** (§3.1) `[MATH-1.3]` `[MATH-1.4]`: POV vector, percent lengths and percent
      frame coordinates in `sketch-core` with oracle specs (incl. the metamorphic check that the
      normal does not depend on `s`); fourth value and `100 % = …` in the Measurements box, `%`
      accepted in length fields (the *100 % =* field and metre presets: withdrawn, §12);
      per-document default, per-plane and per-frame values; `.skl` format version 1 with a
      migration from version 0 (old files get `100` of their unit); Ruby
      `Pov.new(x, y, z, scale:)`, `Pov#vector`, `Pov#length(percent)`, `Plane#pov_scale=`,
      `Document#pov_scale=`; scenarios in `planes.feature` (the field in the tool frame and
      per-frame values come with the tool frame below)
- [x] Plane panel: three length fields for the origin and three angle fields `[MATH-2.9]` in
      degrees or radians (expressions later in M6), presets; **new documents open on the
      floor plan**; `.skl` format version 2 with a migration from version 1 (planes keep
      their place); Ruby `Plane#angles=`, `Plane#origin_percent=`; the angle fields and
      presets left the tab in 0.3.6 for the gizmo's rings (§12)
- [x] Plane origin by click (snapping to vertices and faces) or typed (`origin x; y; z`);
      on-canvas gizmo `[MATH-3.2]` `[MATH-3.3]` with keyboard nudges and accessible names;
      plane-aligned grid (can be switched off); *look at plane* `[MATH-14.9]`; named planes
      (save the active plane, list them on the Plane tab and in the outliner, activate);
      scenarios in `plane_tools.feature`
- [x] **Plane size**: the user sets the width (along U) × height (along W) of the active plane
      on the Plane tab, in any unit or in % of its scale; the plane is drawn as a rectangle
      with a grid centred on its origin, or sized to the model when no size is set; `.skl`
      format version 3 with a migration (older planes are sized to the model); Ruby
      `Plane#size=`; scenarios in `planes.feature`
- [x] **Construction planes** `[MATH-2.4]`–`[MATH-2.8]`: three points, tangent, angle to edge,
      mid-plane, offset (length or percent) — each converted to a POV `[MATH-13.1]`, editable
      like any plane; timeline features that reference their inputs, follow them and are
      flagged when an input disappears; oracle spec with the canonical POV round trip;
      `construction_planes.feature`
- [x] **Section slabs** `[MATH-4]` as a pick method (window/crossing, filter, *add* by default):
      origin, POV, depth, centred/in front; depth typed, Ctrl+wheel; moved and turned by typing,
      the gizmo on the Section tab or *follow view*; *isolate*; *slice-through* (`[`/`]`); the
      selection is kept while the slab moves and the history records each step's slab; Ruby
      `SectionSlab`, `View#slab`; `selection_slabs.feature`; Criterion: 1 M vertices in < 100 ms
      (the band on sketches comes with the curves in M4)
- [x] **Section display modes** (§3.15): Off, Highlight, X-ray, Cut and *Isolate* (which replaced
      the Slab mode), on the Section tab with the slab depth; clip distances `[MATH-15.2]`
      (fragment discard for now)
- [x] **Selection scope** (§3.4): *anywhere* or *in section* on the Select tab — in section,
      clicks and *all* pick only elements reaching into the slab, which is isolated; *anywhere*
      reaches only what the view shows and turns the section view off; *invert* reaches the
      whole model; the selection is kept across scopes and section planes;
      `selection_slabs.feature`
- [x] **Section on the plane**: the slab is always centred on the active sketch plane and drawn as
      an orange band around it; its own height, vector, origin and placement are gone (format
      version 3 drops them), *slice-through* and *follow view* move and turn the plane;
      `selection_slabs.feature`
- [x] Stencil caps with the hatched section fill on watertight meshes (open meshes get the
      outline only); weighted blended OIT for X-ray (accumulation and revealage images,
      composited before the overlays)
- [x] **See-through highlight** of the slab's edges inside the object (Highlight, X-ray)
- [x] See-through highlight of operation previews; "selected elsewhere" markers and ghosts
      (move previews from scripts until the Move tool arrives)
- [x] **Section outline** polylines `[MATH-15.1]` (CPU reference); compute shader that draws
      the outline indirectly, agreeing with the CPU within 0.5 % in length
- [x] Picking respects clipping (a click in Cut or Slab mode reaches the inside);
      screen-reader announcement of the section mode and the slab; colour-blind-safe section
      fill (Okabe–Ito blue next to the orange highlight) with hatching and outlines;
      frame-time benchmark of every mode on 1 M triangles (target 16.7 ms on a GPU)
- [x] **Section planes** (slab view: a plane switched on shows only its section slab, both
      sides of it `[MATH-4.1]`, with the section fill; outline export as polylines and SVG;
      switched on and off in the outliner, also drawn with its own slab while a section mode
      is on; export as curves on the plane follows with curves in M4); a new document's slab
      is one of its unit deep
- [x] **Soft falloff core** `[MATH-8.1]`–`[MATH-8.3]`: standard profiles, Euclidean metric in
      the POV frame with ellipsoid radii, in `sketch-core` with oracle specs (the soft selection
      in the window and the API: withdrawn in 0.3.4, back in M9)
- [x] **Tool frame** (§3.13): shared widget with position and angles, sources (plane, selection,
      typed, picked geometry, view, world), canonical POV `[MATH-13.1]`, gizmo, frame lock,
      `origin …` and `u; w; n` in the Measurements box — `tool_frame.feature`
- [x] **Move, Rotate, Scale, Mirror, Array** in the tool frame (first users of the frame)
      `[MATH-13.2]`–`[MATH-13.6]`: typed values, copies with new ids, timeline features, a
      dragged step merges into one undo step, preview in the see-through pass; the transform
      gizmo with hover, right click or long press for typed values; rotation by its rings;
      Mirror acts at once, Array asks for count and step — `transform_tools.feature`,
      `transform_gizmo.feature`
- [x] **Delete** of selected vertices, edges, faces and objects (Modify tab, Delete key) —
      `delete_selection.feature`
- [x] **Transforms in the section** `[MATH-15.4]`: in the section scope Move, Rotate, Scale and
      Mirror cut the slab out of the selected bodies, closed by flat faces, and move the slice
      as a new object, in one undo step — `section_transforms.feature`
- [x] **Cut out** on the Modify tab: what lies in the section becomes a child body in a group of
      the cut body's name, closed for whole bodies and open for faces, edges and vertices; Copy
      keeps the body whole; `.skl` format version 6 — `cut_out.feature`
- [x] **Open groups and component instances** to edit them in place (carried over from M2):
      double-click, Enter in the outliner or the palette opens, Esc or a click outside closes;
      the outside is dimmed and cannot be picked; faces, edges and vertices inside an instance
      are picked and edited in the instance's placement, so every instance changes; breadcrumbs
      (*Table › Leg*) in the context bar, announced to screen readers; Ruby `Element#open`,
      `Document#editing`, `Document#close_editing`; `components.feature`
- [x] **Windows and CI**: the code builds for Windows (dma-buf only on Linux, data under
      `%APPDATA%`/`%LOCALAPPDATA%`, the system language); the installer
      `SketchLinux-<version>-x86_64-setup.exe` (MSYS2 GTK, Inno Setup) is built, installed and
      smoke-tested in the full check and shipped with every release; the Flatpak is dropped. CI
      split into the partial check of every pull request (the steps before a commit) and the
      full check every week and before every release (§6.4); no mutation testing in CI
- [x] **Ruby style and lint**: RuboCop (`.rubocop.yml`, `bundle exec rake rubocop`) checks the
      gem, the steps, the oracle and the scripts in CI; mutation testing (`cargo-mutants`) is no
      longer part of CI or the Nightly suite
- [x] **Window details**: the floor grid size in the preferences, the newest feature first on
      the timeline, a long press as a right click, ribbon captions on one line, outliner rows
      that do not flicker
- [x] **Physics tests**: exported MJCF models are loaded and simulated in MuJoCo
      (`mujoco-rs`), checking masses, joints and contacts (`physics_simulation.feature`)
- [ ] 60 fps in every section mode on 1 M triangles on a real mid-range iGPU
- [ ] Usability test of M3 (planes, sections, transforms) and the full check on the final commit

**Exit:** `planes.feature`, `selection_slabs.feature` and `section_rendering.feature` pass; 60 fps
in every section mode on 1 M triangles.

Status of the exit criteria: the three features pass, with `section_planes`,
`section_transforms`, `cut_out`, `tool_frame` and `transform_tools`; released in 0.3.0–0.3.5.
Still open: the 60 fps measurement on a real iGPU (lavapipe cannot show it), the
usability test and the full check on the final commit. Moved on: the slab band on sketches and
the section outline as curves (M4), the soft selection (M9).

### M4 — Bézier curve tools

- [ ] Pen (corner/smooth), edit tool (anchors, handles, types, delete), close path
- [ ] **Add point** by de Casteljau `[MATH-5.1]`, append at ends; **weave points**
- [ ] **Inferences** (endpoint, midpoint, on-curve, on-axis colours, parallel, perpendicular,
      tangent; Shift lock, arrow-key axis lock); Measurements box
- [ ] Construction geometry: Tape Measure, Protractor (excluded from weaving and export)
- [ ] Move a curve to another plane (re-project) or keep its 3D position; live **mirror**
- [ ] From M3: the section slab drawn as a **band** on flat sketches; section-plane outlines
      exported as **curves on the plane**
- [ ] **Region picks in the window** (rubber band window/crossing, lasso), rebuilt on the
      curve and mesh picking so that they work at any depth; the scripting API has them already
      (`selection.region`); box select was withdrawn from the window in 0.3.5 (§12)

### M5 — Advanced plane editing (Inkscape-inspired)

Works in plane coordinates `(s, t)`; `u`/`w` play Inkscape's horizontal/vertical.

- [ ] **Weaving preparation** (first): equalise point counts (arc length / curvature), align start
      points of closed curves, reverse and auto-orient direction, point numbering and arrows
- [ ] Pen modes **Spiro**, **B-Spline**, straight, paraxial; **pencil** with smoothing, fitting
      and recorded pressure; parametric rectangle, ellipse/arc, polygon/star, spiral; **text to curves**
- [ ] Nodes: auto-smooth, join/break, delete/insert segment, straight/curved, retract handles,
      nodes at extrema, N nodes evenly, **simplify**, **node sculpting** (soft falloff), node transform handles
- [ ] Path operations: **2D Booleans** (union, difference, intersection, exclusion, division, cut),
      **offset** (dynamic, linked), **stroke to path**, combine/break apart
- [ ] Non-destructive effects as timeline features: **interpolate**, fillet/chamfer, bend,
      envelope, pattern along path, rotate copies, power stroke/taper, roughen (seeded),
      measure segments; copy/paste effects; **POV array**
- [ ] Snap toggles (incl. path intersections), axonometric grid, angled guides from rulers
- [ ] Align and distribute, transform dialog, **clones**, paste in place/size
- [ ] **Reference images** on planes, **trace bitmap** (own or Potrace, GPL-2.0+), **Match Photo**

### M6 — Constraints and user parameters

- [ ] `sketch-solver`: Levenberg–Marquardt over anchors and handles, constraints of §3.10
- [ ] Driving/reference dimensions, constraint colouring, conflict explanation, auto-constraints
- [ ] **User parameters** with units; expressions in every numeric field, including POVs

### M7 — Weaving

- [ ] Half-edge mesh; nearest-point matching both ways; monotonic mode; quad/tri filling; close
      loop, caps, tubes; ordering by selection or centroid `[MATH-6]`
- [ ] **Density**: along (spacing, count, curvature, original), across (intermediate rows,
      linear/Catmull-Rom), local multipliers, preview with counts
- [ ] **Accuracy**: chordal, matching, `L_max`, planarity, angular; presets; accuracy report
- [ ] Weaving from a selection or set; "one row" slab preset; mesh remembers settings and set
- [ ] Mesh ↔ curve link and **re-weave** on curve edit

**Exit:** `weaving.feature` passes; 100 curves × 500 points in < 50 ms.

### M8 — Densification and Form mode

- [ ] Curve resampling and re-weave; midpoint, Loop, Catmull-Clark on all or a selection
- [ ] Projection of new boundary vertices onto source curves `[MATH-7.1]`
- [ ] **Form mode**: edit the cage, live limit surface, creases, insert/delete edge loops
- [ ] **Mesh tools in the tool frame**: face extrude (along `N` or normals), inset, bevel,
      bridge, knife projected along `N`

### M9 — Soft selection and sculpting in rotated space

- [ ] **Soft selection** back in the window and the API, this time moving the model: radii,
      profile, heat map and radius rings on the plane `[MATH-8.3]`, `SoftFalloff` in Ruby;
      falloff frame from the active plane (the core of M3 is reused)
- [ ] Deformation POV frame (free or linked to the plane); translate, rotate, scale, inflate by
      gizmo or typed values `[MATH-8]`
- [ ] Geodesic metric, ellipsoid radii, user-drawn Bézier falloff, falloff preview
- [ ] **Brush presets** (files), tablet pressure for strength/radius, live symmetry
- [ ] POV interpolation across a selection (twist, bend); sculpting preserved through re-weave
- [ ] **Deformers** bend, twist, taper, stretch about the tool frame's `N` axis

**Exit:** `soft_deformation.feature` passes.

### M10 — Solid operations

- [ ] `sketch-ops`: manifold solids; every tool takes its direction, axis or plane from the
      **tool frame** (§3.13)
- [ ] **Extrude** (perpendicular and oblique, two-sided, taper, up to, new/join/cut/intersect,
      soft extrude) and **Push/Pull**
- [ ] **Revolve** about `N`, **Sweep / Follow Me** (twist, scale), **Loft** with rails
- [ ] **Shell**, **Thicken**, **Offset faces**, **Draft**, **Split / Slice** (on the slab cut and
      capping of *Cut out*, `[MATH-15.4]`), **Project**, **Intersect with plane**, **Align / Orient**
- [ ] **Fillet**, **Chamfer**, **Boolean** (Manifold)
- [ ] All are editable timeline features; their frame (POV + origin) is a feature parameter that
      can reference user parameters

**Exit:** `solids_timeline.feature` and `modelling_pov.feature` pass.

### M11 — Ruby extension platform

- [ ] Freeze and publish the JSON-RPC protocol; YARD reference linking each method to its scenarios
- [ ] API review; SketchUp-like naming (`active_model`, `entities`, observers) and a porting shim
- [ ] **Complete native extension** and binary/shared-memory transfer; profile bundled
      extensions and move hot loops to Rust; third-party native template
- [ ] Extension manifest, install/enable/disable, menus, toolbars, dialogs, Ruby console
- [ ] One undo step per script call; scripts cannot crash the program
- [ ] Scripts read and change user parameters and timeline features
- [ ] Bundled examples: parametric spiral, loft from CSV, random terrain

```ruby
SketchLinux.extension "Spiral" do
  menu _("Extensions/Spiral") do |doc|
    rings = (0...8).map do |i|
      doc.planes.floor_plan.curves.add_circle(center: [0, 0], radius: 1 + i * 0.25)
         .tap { |c| c.translate(z: i * 0.5) }
    end
    doc.weave(rings, monotonic: true)
  end
end
```

### M12 — Interoperability and presentation

- [ ] Import SVG (effects baked, layers → tags), DXF curves, OBJ/glTF/3MF meshes
- [ ] Export glTF, OBJ, STL, PLY, 3MF; curves to SVG/DXF per plane; high-resolution PNG
- [x] **Export to MuJoCo (MJCF)**, done ahead of the milestone: optional physics tags on objects
      (mass or density, friction, contacts, colour, inertia, joints, sites) and simulation
      settings with actuators, saved in `.skl` format v1 and undoable; the export writes one
      `<body>` per object (every component instance its own copy), shared binary STL meshes and
      lengths in metres; *Physics (MJCF)* in the inspector, *Export to MuJoCo…* in the menu
      and the palette, `mjcf.*` RPC and the Ruby API (`mjcf.feature`)
- [ ] **Scenes** (camera, tags, sections, style, transitions), **styles** (shaded, X-ray, hidden
      line, profiles, monochrome, sketchy), **sun shadows** by date and place
- [ ] **Analysis**: zebra, curvature map, draft angle, wall thickness

### M13 — 3D printing and multi-material export

- [ ] `sketch-print`; *Export for 3D printing* dialog; printer profiles (single, IDEX, 4/5/8-slot, resin)
- [ ] Printability checks with highlighting (watertight, holes, self-intersections, normals, thin
      walls per material, small features, overhangs, build volume, units) and one-click repair
- [ ] Orientation helper, plate placement, splitting by a plane with pins/dovetails (on the cut of
      *Cut out*), hollowing
- [ ] Material library; assignment to bodies/components/tags; **painting via the universal
      selection** (brush, angle, connected, slabs) stored as live sets; modifier volumes
- [ ] Priority-based disjoint resolution, interface overlap; colour reduction to N tools (CIELAB);
      soluble-support hints; per-material preview with volume and mass
- [ ] **3MF Core + Materials and Properties + Production**; per-slicer metadata adapters
      (PrusaSlicer, OrcaSlicer, Bambu Studio, Cura) with round-trip tests; **STL per material +
      manifest**; AMF; OBJ+MTL; optional slicer hand-off via CLI

**Exit:** `print_export.feature` passes; a two-colour model opens correctly in two open-source
slicers and passes the 3MF Consortium validator.

### M14 — Release 1.0

- [ ] Complete `en`/`pl` translations (UI, help, API messages); user manual in the GitHub Wiki
      complete and reviewed for 1.0 (English) with the Polish quick start (§5.8)
- [ ] Accessibility review (keyboard-only, screen reader); performance and memory pass; opt-in local crash reports
- [ ] Signed AppImage with zsync updates and a signed Windows installer; AppStream metadata with
      screenshots, release notes and content rating
- [ ] Final accessibility audit (Orca screen reader, keyboard-only, high contrast, large text) and
      usability study; **SUS score ≥ 75** and all critical findings fixed
- [ ] `.skl` format (version 6 now, with migrations from every earlier version) and Ruby API v1
      frozen

---

## 8. Feature parity map

| Capability | SketchUp | Fusion 360 | Inkscape | SketchLinux |
|---|:-:|:-:|:-:|---|
| Inferences, construction lines | ✔ | partial | – | M4 |
| Construction planes | – | ✔ | – | M3 (+ POV planes) |
| One selection model, slabs with depth, selection history, live sets | partial | partial | partial | M2–M3 |
| Spiro, B-Spline, pencil, node tools, simplify | – | partial | ✔ | M5 |
| 2D Booleans, offset, stroke to path, path effects | partial | partial | ✔ | M5 |
| Reference images, trace bitmap, Match Photo | ✔ | partial | ✔ | M5 |
| Constraints, driving dimensions, parameters | – | ✔ | – | M6 |
| Components, tags, outliner | ✔ | ✔ | partial | ✔ M2 |
| History timeline | – | ✔ | – | ✔ M2 |
| Weaving curves into meshes | – | – | – | **M7 (unique)** |
| Subdivision Form modelling | – | ✔ | – | M8 |
| Sculpting in POV space | – | partial | – | **M9 (unique)** |
| Section planes, slicing into planes, Cut out of a section | ✔ | ✔ | – | ✔ M3 |
| Quaternion trackball, orbit about cursor, navigation cube | partial | ✔ | – | M1 |
| Ribbon with symbol buttons and tooltips | – (toolbars) | ✔ (toolbar tabs) | – | M1 |
| Metric and US units with mixed input (`3' 6"`, `2,5 cm`) | ✔ | ✔ | ✔ | M1 |
| Section display modes with operations highlighted inside the object | – | partial | – | **M3 (unique)** |
| Push/Pull, Extrude, Follow Me, Loft, Revolve, Boolean, Fillet | partial | ✔ | – | M10 |
| Every modelling tool in a typed percent-offset frame (oblique extrude, POV axes) | – | partial | – | **M3, M10 (unique)** |
| Ruby API | ✔ | Python | Python | M0–M11 |
| Scenes, styles, shadows, analysis | ✔ | partial | – | M12 |
| 3D-print prep, multi-material 3MF | ext. | partial | – | M13 |
| Drawings, assemblies, CAM | ✔ / – / – | ✔ | – | after 1.0 |

## 9. After 1.0

- OpenCASCADE B-rep with NURBS conversion and STEP/IGES
- Technical drawings (views, sections, dimensions, title block → PDF/SVG)
- Assemblies and joints with motion studies; laser/CNC paths and 2.5D CAM (G-code)
- Advanced printing: material gradients (3MF Volumetric), full-colour textures, Beam Lattice infill
- Texture painting and UV unwrapping; CRDT-based collaborative editing; curated extension repository

## 10. Licensing

| Part | Licence |
|---|---|
| Application crates (`sketch-app`, `sketch-render`, `sketch-doc`, `sketch-scripting`, `sketch-print`), bundled extensions, verification | GPL-3.0-or-later |
| Geometry crates (`sketch-core`, `sketch-solver`, `sketch-ops`), `sketchlinux` gem with `sketchlinux_native` | LGPL-3.0-or-later — scripts and third-party extensions may choose their own licence |
| Icons, cursors, sample models, documentation | CC BY-SA 4.0 (CC BY 4.0 and CC0 accepted) |
| Dependencies | GPL-3.0-compatible only (MIT, Apache-2.0, BSD, MPL-2.0, LGPL, GPL), enforced by `cargo-deny` |

Every file carries an SPDX header (REUSE).

## 11. Risks

| Risk | Mitigation |
|---|---|
| Vulkan ↔ GTK 4 integration is young | CPU-copy fallback; `wgpu` (Vulkan backend) as plan B |
| AppImage with GTK 4 and Ruby is large | "Full" variant with Ruby; slim variant uses system Ruby |
| Nearest-point weaving creates crossings or slivers | Monotonic matching by default, `L_max`, accuracy report |
| Native extension must match Ruby ABI and platform | Precompiled gems per Ruby minor and architecture; Cargo source build fallback |
| Oracle and Rust share a misunderstanding | Oracle written from §3 by another contributor; hand-derived fixtures; formula IDs reviewed |
| End-to-end BDD is slow | Program reused with `reset!`, parallel workers, `@core` locally, `@slow` nightly |
| lavapipe renders differently from GPUs | Perceptual diff with tolerance; references generated on lavapipe |
| Slicer 3MF metadata is unstandardised | Standard Materials extension first; per-slicer adapters; STL + manifest fallback |
| GTK, Vulkan and file paths behave differently on Windows | Windows build with MSYS2's GTK in the weekly full check (installed, smoke-tested, window opened); Clippy for the Windows target; data under `%APPDATA%`/`%LOCALAPPDATA%` |
| Feature richness overwhelms new users | Progressive disclosure, task-based onboarding, usability tests every milestone, defaults chosen from test results |
| Section caps fail on non-manifold or open woven meshes | Outline-only fallback with a hint; capping enabled per watertight body |
| Order-independent transparency is heavy on integrated GPUs | Weighted blended OIT (single pass); quality setting; X-ray off by default |
| Free trackball introduces unwanted roll for SketchUp users | Turntable mode as a one-click option; *level horizon*; usability test decides the default |
| Timeline may confuse SketchUp users | Direct modelling is the default; timeline opt-in per document |
| Constraint solver on Bézier handles | Property tests; partial solutions with highlighted conflicts |
| Booleans on non-manifold woven meshes | Validation and repair step first; clear messages |

## 12. Withdrawn during the work

What was built or planned and then taken out, so that it is not planned again by mistake. Data
of withdrawn features in older files is upgraded or left out when they are opened
([docs/file-format.md](docs/file-format.md)).

| Withdrawn | In | Why | Instead / comes back |
|---|---|---|---|
| Flatpak bundle | 0.3.0 (M3) | A second Linux package with its own runtime to keep green | Windows installer; the AppImage on Linux |
| Mutation testing in CI and the Nightly suite | 0.3.0 | Takes hours | By hand on the crates a milestone changed (CONTRIBUTING.md) |
| Sample objects on the empty document | 0.3.0 | Not documents of the user | The CC component library |
| The section slab's own height, origin, vector and placement | 0.3.1 (format 3) | Two places to set one plane | The slab lies on the active plane |
| Soft selection in the window and the API (radii, heat map, rings, `selection.set_soft` …) | 0.3.4 (format 5 drops it) | Only showed weights, moved nothing | Falloff core kept; back with the deformation in M9 |
| *100 % =* field, metre presets and tilt readout on the Plane tab | 0.3.4 | Positions read better as lengths | Lengths in any unit; the scale stays in the Measurements box and the API |
| *Vector* and *100 % =* fields of the tool frame, Move by `V` in the window | 0.3.4 | Two ways to turn one frame | Position and angles, as for planes; `V` in scripts |
| *Slab* section mode | 0.3.4 | Did what *Isolate* does | *Isolate* beside the modes |
| *Select in slab* | 0.3.4 | Duplicated the scope | Scope *In section* + *All* |
| *Delete*, *Grow*, *Shrink*, *Connected* on the Select tab (Ctrl+], Ctrl+[) | 0.3.4 | The Select tab selects, the Modify tab changes | *Delete* on the Modify tab and the Delete key; the rest in scripts |
| Picking by clicks on the Modify tab | 0.3.4 | Clicks changed the selection a tool was about to use | Select on the Select tab |
| Box select (B) in the window | 0.3.5 | Did not work reliably | `selection.region` in scripts; region picks back in M4 |
| *Rotate* button on the Modify tab | 0.3.5 | The gizmo rings rotate with any tool | Rings, right click or long press for a typed angle |
| *Angles* group (tool frame angles, angle unit) on the Modify tab | 0.3.6 | The source turns the frame; the angle unit is chosen once | Sources (active plane, picked geometry, view, world); angles in scripts; the angle unit on the View tab |
| *Angles* and *Presets* groups on the Plane tab | 0.3.6 | The gizmo turns the plane as on the Modify tab | Gizmo rings (also about N), `angles …` in the Measurements box, presets in the command palette, the angle unit on the View tab |
| *Origin* field, *Pick origin* and *Gizmo* on the Plane tab | 0.3.6 | Two fields for one origin; the gizmo is always shown on the tab | *Position* X, Y, Z; *Pick the origin of the plane* in the command palette |
