# The `.skl` file format

SketchLinux documents are `.skl` files with the media type `application/x-sketchlinux`. A
`.skl` file is a zip archive. This page describes **format version 6**, which SketchLinux 0.3.5
writes (version 5 was written by SketchLinux 0.3.4, version 4 by SketchLinux 0.3.2, version 3 by SketchLinux 0.3.1, version 2 by development builds of 0.3.1, version 1 by SketchLinux 0.3.0, version 0 by SketchLinux 0.2). The code is in `crates/sketch-doc/src/file.rs`.

## Contents

| Entry | Compression | What it holds |
|---|---|---|
| `manifest.ron` | deflate | `Manifest(format_version: 6, generator: "SketchLinux 0.3.5")` |
| `document.ron` | deflate | the base state, the timeline and the document settings |
| `meshes/<hash>.cbor` | deflate | one polygon mesh in CBOR, stored once per distinct content |
| `thumbnail.png` | stored | optional preview |

The texts are [RON](https://github.com/ron-rs/ron). Readers must look at `manifest.ron` first.

### `document.ron`

```ron
DocumentFile(
    base: DocumentState(        // the state before the first timeline feature
        planes: {               // named sketch planes; the floor plan always exists
            Id(1): Plane(name: "Floor plan", origin: DVec3(0, 0, 0), angles: DVec3(0, 0, 0), scale: 100.0),
        },
        active_plane: Id(1),
        objects: { … },         // bodies, groups and component instances by stable id
        definitions: { … },     // component definitions
        tags: { … },
        sets: { … },            // named selection sets (static ids or a live recipe)
        unit: Millimetre,
        next_id: 100,
        section: Section(mode: "off", depth: 16.0),   // the slab lies on the active plane
        pov_scale: 100.0,       // default scale of 100 % (mm) for new planes and tool frames
        section_planes: {       // saved cuts; left out when there are none
            Id(120): SectionPlane(name: "Middle", origin: (0.0, 0.0, 50.0),
                pov: (0.0, 0.0, 0.0), scale: 100.0, angles: (0.0, 0.0, 0.0),
                size: Some((800.0, 500.0)), depth: 16.0),
        },
        active_section_plane: Some(Id(120)),
    ),
    timeline: Timeline(
        features: [ Feature(id: Id(1), op: add_body(…), suppressed: false), … ],
        marker: 3,              // features before the marker are active (roll-back)
    ),
    parametric: false,          // parametric mode shows the timeline in the window
    issued_ids: 112,            // ids handed out so far; never reused, even after undo
)
```

- **Transforms in the section** (version 5): a `transform` may carry `cut: Some(SlabCut(normal:
  DVec3(…), origin: DVec3(…), range: (lo, hi), pieces: [SlabPiece(body: Id(…), piece: Id(…),
  name: "…")], whole: [Id(…)], keep: false))`, the section slab it cut out first (ROADMAP §3.15,
  `[MATH-15.4]`): `normal` is a unit vector and `lo < hi` the signed distances of the slab's
  two planes from `origin` (mm). On replay each `body` is cut along both planes and closed by
  flat faces, the slice becomes the new object `piece` (same parent, placement and tags) and,
  with the objects in `whole`, is what the transform moves; the body keeps what lies outside
  the slab. A body the slab no longer crosses is left alone, one it wholly holds moves whole.
  With `keep: true` (the transform's `copy`) the body stays whole and the slice is a copy of
  what lies in the slab, and the objects in `whole` are copied too. `pieces` and `whole` are
  left out when empty, `keep` when false, `cut` when there is none.
- **Cut out** (version 6): a `cut_out` feature holds `cut: CutOut(normal: DVec3(…), origin:
  DVec3(…), range: (lo, hi), pieces: [CutOutPiece(body: Id(…), faces: [3, 4], group: Id(…),
  piece: Id(…), name: "…")], keep: false)`, with the slab as for a transform. On replay each
  `body` is cut: with no `faces`, wholly, both parts closed by flat faces; otherwise only the
  listed faces, left open, with the new points also put into the faces they share an edge
  with. The new group `group` takes the body's name, parent, placement and tags; the body
  (keeping what lies outside the slab) and the new body `piece` (the slice, named `name`)
  become its children, placed as the group. A body the slab no longer crosses, or that it
  wholly holds without `keep`, is left alone. With `keep: true` the body stays whole. `faces`
  is left out when empty, `keep` when false.
- **Section planes record their plane** (version 4): every section plane stores `angles`,
  the full turn of the plane it was made on (degrees about X, Y and Z, `[MATH-2.9]`; its normal
  is the one of `pov`), that plane's `size` (left out: sized to the model) and `depth`, the
  section depth when it was made (mm, positive). A version 4 file whose section plane lacks
  `angles` or `depth` is *damaged*. In the timeline `add_section_plane` may carry `angles`,
  `size` and `depth` (when `angles` is left out, as in older files, the turn of `pov` is used;
  without `depth`, the section's depth), and `add_section_planes` adds a whole series of
  section planes, stored as they are, in one feature (ROADMAP §3.15, `[MATH-15.3]`).
- **Section** (version 3): `section` keeps the display `mode`, the slab's `depth` and
  `isolate`. The slab is always centred on the active plane, so the reference plane a section
  had of its own in older versions (`height`, `origin`, `pov`, `placement`) is no longer
  stored, and is ignored when an older file is read.
- **Plane size** (version 3): a plane may store `size: Some(DVec2(width, height))`, its
  width along U and height along W in millimetres, both positive and finite; the plane is
  drawn as a rectangle of that size centred on its origin. A plane without `size` (the field
  is left out) is sized to the model, as every plane was before version 3. In the timeline,
  `set_plane_size` sets or clears it.
- **Plane angles** (version 2): a plane stores `angles`, its turn about the world X, Y and Z
  axes in degrees, applied in that order to the floor plan about the plane's origin (ROADMAP
  §3.2, `[MATH-2.9]`), instead of the percent-offset vector `pov` of version 1. In the
  timeline, `add_plane` keeps its `pov` and may carry `angles: Some(DVec3(…))`, which wins;
  `set_plane_pov` (the normal from a vector) and `set_plane_angles` both turn a plane.
- **Scale of 100 %** (version 1): every plane has a `scale` and the document a `pov_scale`,
  both lengths in millimetres, positive and finite (ROADMAP §3.1). A version 1 file that lacks
  them, or holds a scale that is not positive, is *damaged*.
- **Construction planes** (version 1) also store `construction`, e.g.
  `construction: Some(offset(base: face(body: Id(101), f: 1), distance: percent(50.0)))`, and,
  when they cannot follow their inputs, `broken` with the reason. Both are left out for
  ordinary planes, so older version 1 files read unchanged.
- **Soft selection** (versions 1 to 4): older files may hold the document's soft-selection
  settings (`soft`) and the `set_soft_selection` and `clear_soft_selection` features that
  changed them. Version 5 has no soft selection: the settings are ignored when such a file is
  read, the features are dropped from the timeline (the roll-back marker stays after the same
  features), and nothing of them is written again.
- **Section planes** (version 1, optional): `section_planes` and `active_section_plane` are
  left out while there are none, so older files read unchanged. They are usually added by
  `add_section_plane` features on the timeline, which check the vector and the scale.
- **Tool frame** (version 1, optional): `tool_frame` (`source`, `origin`, `pov`, `scale`,
  `locked`) is left out while the frame follows the active plane, so older files read
  unchanged. It is changed by `set_tool_frame` operations on the timeline. Version 5 adds the
  source `selection` (the centre of the selection) and the optional `angles` (degrees about
  the world X, Y and Z axes, as a plane's), left out when the frame has none, so a frame
  without them reads as before.
- **Transforms** (version 1): `transform(elements: […], frame: (…), kind: move(by: …) |
  rotate(axis: n, degrees: …) | scale(factors: …) | mirror | linear_array(axis: u, count: …,
  spacing: …) | circular_array(count: …, angle: …), copy: …, ids: […], via: […])` is a timeline feature;
  `ids` are the ids of the copies (every object of each copied subtree, depth first), so a
  replay creates the same ids. `via` (on `transform` and `move`, optional) lists the
  component instances that were open when the edit was made, outermost first: the frame and
  the offsets are measured in their placement, and the edit changes the definition. It is
  left out when nothing was open, so older files read unchanged.
- **Component library** (version 1, optional): a definition inserted from the library stores
  the part's id, e.g. `Definition(name: "Chair", library: Some("furniture/chair"))`; the field
  is left out for other definitions. The timeline feature
  `insert_component(definition: …, instance: …, name: …, library: …, bodies: [(id: …, name: …,
  mesh: "meshes/….cbor", transform: …)], transform: …)` makes the definition, its bodies and
  the first instance; later inserts of the same part are `place_instance` features.
- **Physics for MuJoCo** (version 1, optional): an object may carry `mjcf` tags and the
  document an `mjcf` model; both are left out while unset, so older files read unchanged.
  They are changed by `set_mjcf(object: …, mjcf: …)` and `set_mjcf_model(model: …)` features,
  which check the values. Masses, densities, times and gravity are in the units of MJCF (kg,
  kg/m³, kg·m², s, m/s²); positions, site sizes and slide ranges are in millimetres like the
  model (the export converts them to metres); hinge and ball ranges are in degrees:

  ```ron
  mjcf: Some(Mjcf(
      density: Some(2700.0),                    // or mass: Some(kg), not both; bodies only
      friction: Some((1.0, 0.005, 0.0001)),     // also contype, conaffinity, condim, rgba
      inertial: None,                           // Some(Inertial(pos, mass, diag_inertia))
      joints: [Joint(name: "shoulder", kind: hinge, pos: DVec3(0.0, 0.0, 0.0),
          axis: DVec3(0.0, 1.0, 0.0), range: Some((-90.0, 90.0)))],  // also damping, stiffness
      sites: [],                                // Site(name, pos, size)
  )),
  ```

  The document's `MjcfModel(gravity: DVec3(0.0, 0.0, -9.81), timestep: 0.002, meshdir:
  "meshes", actuators: [Actuator(name: "shoulder", kind: position(kp: 10.0), object: Id(101),
  joint: "shoulder")])` holds the simulation settings; an actuator's `kind` is `motor`,
  `position(kp: …)` or `velocity(kv: …)`, with optional `gear` and `ctrlrange`.
- **Ids** are stable. `Id(1)` is the floor plan. New elements start at `Id(100)`. Faces,
  edges and vertices are addressed by the body id together with the face id or the vertex
  id, e.g. `{"face": {"body": 101, "f": 3}}`.
- **Operations** on the timeline are externally tagged and written in snake case, e.g.
  `move(elements: [...], delta: DVec3(0, 0, 5))`. The document is the base state with the
  active, non-suppressed features replayed in order.
- **Meshes** inside the RON are given as paths (`mesh: "meshes/cc69bafeb11b3dfe.cbor"`). The
  name is a hash of the content, so a mesh that several features or component instances share
  is stored only once.
- **Unknown fields are refused**. A newer writer must raise `format_version` and should not
  hope that older readers skip what they do not know.

### Meshes

A mesh is a `PolyMesh` serialised as CBOR. It has `vertices` (each with a stable `id` and
a `position` in millimetres), `faces` (each with a stable `id` and its vertex ids in
counter-clockwise order), `next_vertex` and `next_face`. A reader checks every mesh as it
loads it: ids must be unique, faces need at least three distinct vertices that exist, and
coordinates must be finite. A mesh that fails a check makes the file *damaged*.

## Versions and migrations

- A file whose `format_version` is **newer** than the program knows is refused with the
  message “The file was made with a newer version of SketchLinux. Update SketchLinux to open
  it.” Nothing is guessed.
- A file with an **older** version is upgraded on load by a chain of migrations,
  `MIGRATIONS[v]`, which upgrades a document read from version `v` to version `v + 1`. Fields
  that version `v + 1` adds are read with a placeholder and filled in by the step.

  | Step | Change |
  |---|---|
  | 0 → 1 | Adds the scale of 100 %: the document default and every plane get 100 of the unit the document shows (e.g. `1000.0` mm for a document in cm). |
  | 1 → 2 | Turns planes by angles: each plane of the base state gets the angles of the frame its `pov` gave (ROADMAP `[MATH-2.2]`), so it lies exactly where it did. |
  | 2 → 3 | Adds the plane size: every plane is sized to the model (`size` left out), so it is drawn as before. The section's own reference plane and the soft selection's `pov` are dropped: both follow the active plane. |
  | 3 → 4 | Section planes record their plane: each section plane of the base state gets the angles of the frame its `pov` gives (`[MATH-2.2]`), no size and the file's section depth. Section planes added by the timeline get the same when it is replayed. |
  | 4 → 5 | Older files hold no transform with a `cut`. The version is raised so that older builds refuse files whose transforms cut the section slab out, instead of moving whole bodies. The soft selection is dropped: its settings are ignored and its features leave the timeline (for every file read, also one a development build of version 5 wrote). |
  | 5 → 6 | Older files hold no `cut_out` feature, so nothing changes. The version is raised so that SketchLinux 0.3.4 refuses files with cut-outs and asks for an update, instead of failing on a feature it does not know. |

- `sketchlinux --migrate in.skl [out.skl]` rewrites a file in the current version. Scripts can
  do the same with `SketchLinux.migrate`. Without `out.skl` the file is replaced in place.
- `features/reference/files/` keeps a reference file for every version (`v0-table.skl`,
  `v1-roof.skl`, `v2-wall.skl`, `v3-panel.skl`, `v3-cut.skl`, `v4-slices.skl`, `v4-soft.skl`, `v5-lift.skl`, `v6-cut-out.skl`, written by `scripts/make-reference-files.rb`, which never rewrites an
  existing one), plus `future.skl`
  with `format_version: 99`. `features/files.feature` opens each of them in CI, so a change
  that breaks an older file fails the build.

## Safety

- **Atomic writes.** The program writes to a temporary file in the same directory, syncs it
  and then renames it over the target. If a save fails or is interrupted, the previous file
  stays whole.
- **Limits.** Every zip entry is limited to 2 GiB uncompressed, which protects against zip
  bombs. Entry names outside `meshes/` are ignored.
- The loader is fuzzed (`fuzz/fuzz_targets/skl_loader.rs`). Any input must produce a
  document or a `FileError`, and must never cause a panic.

## Autosave and recovery

While a document has unsaved changes, SketchLinux writes an autosave every two minutes and
after every 50 edits. The autosave goes to
`$XDG_STATE_HOME/sketchlinux/autosave/<key>.skl` (by default
`~/.local/state/sketchlinux/autosave`). It uses the same format and the same atomic write, and
it runs on a worker thread. A clean save or a clean close removes the autosave. At the next
start, any autosave that remains means the program did not close properly, and SketchLinux
offers to recover it. Scripts can do the same with `SketchLinux.autosaves` and
`SketchLinux.recover`. The headless host sets how many edits pass between autosaves with
`SKETCHLINUX_AUTOSAVE_EDITS` (`0` turns autosave off).
