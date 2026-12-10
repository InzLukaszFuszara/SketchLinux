# Developer reference

How to build SketchLinux, its packages and the gem, and how to run the tests, is in
[BUILDING.md](../BUILDING.md). This page describes the JSON-RPC protocol that scripts and tests
use and the start-up switches for screenshots and tests.

## JSON-RPC protocol (protocol 2, M0–M3)

One JSON-RPC 2.0 object per line on stdin/stdout. Public methods (`rpc.methods` lists them).
Elements are referred to by stable ids (`{"face": {"body": 101, "f": 3}}`, `{"object": 101}`,
see [file-format.md](file-format.md)); edits return `changed`, `created`, `deleted` and the
selection elements that vanished.

- `version`, `reset`, `i18n.translate`, `scene.load_sample`
- **Document**: `document.state_hash`, `document.info`, `document.objects`, `document.find`,
  `document.query`, `document.mesh`, `document.add_box`, `document.move` (with `at_ms`, quick
  moves merge into one undo step; `document.end_drag` closes it), `document.delete`,
  `document.split_edge`, `document.merge_vertices`, `document.rename`, `document.group`,
  `document.ungroup`, `document.set_units`
- **Undo**: `document.undo`, `document.redo` (both return the step's translated `label`),
  `document.undo_stack`
- **Files**: `document.save`, `document.open`, `document.migrate`, `document.autosaves`,
  `document.recover`
- **Components and tags**: `component.make`, `component.place`, `component.instances`,
  `component.make_unique`; `tag.create`, `tag.list`, `tag.assign`, `tag.set_visible`,
  `tag.set_locked`
- **Component library**: `library.list` (`query`, `category`; returns `items` with `id`, `name`,
  the translated `label`, `category`, `category_label`, `source` `"bundled"` or `"file"` and
  `path`, and the `categories`), `library.folders`, `library.add_folder`,
  `library.remove_folder` (`path`), `library.insert` (`item`: an id or a `.skl` path; `at`: a
  point or a text, default the active plane's origin; `name`: the component's name the first
  time a part is inserted, by default its translated name). An inserted part stands on the
  active plane, is selected, and reuses the definition of an earlier insert of the same part.
  Instances from `document.find` also report `library` and their world `bounds`.
- **Timeline**: `timeline.features`, `timeline.rollback_to`, `timeline.suppress`,
  `timeline.edit`, `timeline.delete`, `timeline.set_parametric`
- **Selection**: `selection.get`, `selection.pick` (`elements` or a `method`: all, none, invert,
  connected, grow, shrink, loop, ring, angle, similar), `selection.region` (rect, lasso, touch,
  paint; with no filter the kinds selected, or objects), `selection.query` ([selection-queries.md](selection-queries.md)), `selection.clear`,
  `selection.set_filter`, `selection.set_sticky`, `selection.set_scope` (`free`: clicks,
  regions and `all` pick only what the view shows, and coming from `in_section` it turns the
  section mode and isolation off; or `in_section`: they pick only what reaches into the
  section slab, which it isolates; `invert` reaches the whole model in either), `selection.history`,
  `selection.undo_step`, `selection.redo_step`, `selection.edit_step`; every pick takes an
  `operator` (replace, add, subtract, toggle, intersect)
- **Selection sets**: `set.create` (static, live or from a query), `set.list`, `set.elements`,
  `set.apply`, `set.delete`
- **Planes and units**: `plane.list`, `plane.get`, `plane.active`, `plane.add` (`name`,
  `pov` or `text`, `origin`, `scale`), `plane.set_active`, `plane.set_origin` (`at_ms` merges a
  drag), `plane.set_pov` and `plane.set_pov_text` (text may add the scale: `0; 0; 100; 2 m`,
  or give only it: `100 % = 2 m`), `plane.set_scale`, `plane.scale_presets`; every plane
  method takes an optional `plane` id (default: the active plane) and returns the plane with
  `scale`, `vector` and `vector_length`; renaming and deleting go through `document.rename` and
  `document.delete` with `{"plane": id}`; `document.set_pov_scale`; `pov.parse`;
  `units.parse` (`50 %` is a percent length of the active plane's scale), `units.format`
- **Placing planes**: `plane.set_pov_text` also takes the origin (`origin 0; 0; 3 m`);
  `plane.pick_origin` (`at`, `viewport`; snaps to a vertex, a face or the plane and returns
  `snapped`), `plane.drag_gizmo` (`handle` `u`, `w`, `n`, `tilt_u`, `tilt_w`, `path`; one undo
  step), `plane.nudge` (`direction` `u`, `-u`, `w`, `-w`, `n`, `-n`; `step` in mm or text,
  default 10 % of the scale), `plane.save_as` (`name`, `activate`), `camera.look_at_plane`
  (`plane`, `progress`; returns `transition_ms`); `view.set_style` takes `plane_grid` and
  `gizmo`
- **Construction planes**: `plane.construct` (`construction`: `{"kind": "three_points",
  "points": [...]}`, `tangent` with `face` and `point`, `angle_to_edge` with `edge` and
  `angle`, `mid_plane` with `a` and `b`, `offset` with `base` and `distance` — mm, `"2 m"` or
  `"50 %"`; inputs are `[x, y, z]`, text or element references) and
  `plane.set_construction`; plane JSON has `construction` and `broken` (why it cannot follow
  its inputs)
- **Camera**: `camera.state`, `camera.set_view` (any of the 26 navigation-cube views, e.g.
  `"Top Front Right"`; returns `transition_ms`), `camera.cube_views`, `camera.set_mode`,
  `camera.drag` (`about: "cursor"` orbits about the picked surface point and returns
  `orbit_centre`), `camera.orbit_step`, `camera.zoom`, `camera.project`
- **Section slabs**: the slab lies on the active plane, centred on it. `view.set_section` (an
  undoable document edit) takes `mode`, `depth` (mm or `"50 %"`), `isolate` and
  `follow_view` (turns the active plane to face the camera); `height`, `origin`, `pov`, `text`
  and `placement` are refused. `view.slab` returns the slab with `reference` (the plane's
  origin), `normal` and `pov`; `view.slice_through` (`steps`) moves the active plane by the
  depth;
  `selection.slab` (`crossing`, `operator` — *add* by default) picks everything inside;
  `selection.pick` also takes the method `{"slab": {"slab": {...}, "crossing": false}}` and
  `selection.history` lists each step's `slab`; `view.section_outline_length` returns the
  outline's total length from the GPU compute shader (`gpu`) and the CPU reference (`cpu`)
- **See-through pass** (ROADMAP §3.15): `view.preview_move` (`along`: `u`, `w`, `n` of the
  tool frame — the active plane's unless another is set — or `[x, y, z]`; `distance` in mm,
  `"5 mm"` or `"10 %"`; without `along` the preview ends) previews a move without applying it;
  `view.see_through` returns `selected`, `elsewhere` (selected outside the slab in use),
  `affected` (`element`, `point`, `weight`, `inside`, `moved`), `ghosts` (`reference`,
  `normal`, `range`) and `preview`
- **Section planes** (ROADMAP §7 M3.8): `section_plane.add` (`name`, `origin` as a point or
  text, `pov`; defaults from the active plane) adds one and makes it active, returning `id`,
  `name`, `origin`, `pov`, `scale`, `normal`, `active` and what it was made with: `angles`
  (the full turn of the plane it lay on), `size` (that plane's, or `null`) and `depth` (the
  section depth); `section_plane.series` (`depth`, mm or text, default the section's; `name`)
  adds section planes through the whole model in one step, parallel to the active plane and
  `depth` apart (`[MATH-15.3]`, at most 1000) and returns them; `section_plane.list`,
  `section_plane.edit` (`plane`, `origin`, `pov`), `section_plane.set_active` (`plane` or
  `null`), `section_plane.remove`; `section_plane.outline` (`plane`, default the active one)
  returns polylines with `points`, `plane_points` (U, W in mm), `closed` and `length`;
  `section_plane.export_svg` (`plane`, `path`) writes them as SVG in millimetres. While a
  section plane is active and the section mode is off, the view cuts at it as in *Cut* mode
- **Tool frame** (ROADMAP §3.13, §7 M3.10): `tool_frame.get` returns `source` (`plane`,
  `selection`, `typed`, `picked`, `view`, `world`), `origin`, `pov`, `scale`, `angles`
  (degrees, or null), `locked` and the axes `u`, `w`, `n`; `tool_frame.set` (`source` —
  `selection` puts the origin at the centre of the selection and fails with *Nothing
  selected* without one —, `pick` as faces, edges or vertices — implies `picked` —, `angles`
  as `[x, y, z]` degrees, `pov`, `origin`, `scale` as mm or text, `locked`) changes it as one
  undo step;
  `tool_frame.input` (`text`, `origin`) takes what the Measurements box holds (`u; w; n`,
  `pov 0 0 100`, `100 % = 2 m`, `origin …`) and returns `{frame, point}`;
  `tool_frame.to_world` and `tool_frame.to_local` (`point`) convert coordinates.
  `view.set_tool` (`select`, `pen`, `move`, `rotate`, `scale`, `mirror`, `array`, `orbit`)
  returns an unlocked frame to the active plane when the tool changes
- **Transforms** (ROADMAP §7 M3.11): `transform.move` (`by` as `[u, w, n]` mm, a text or
  `"pov"`; or `along` and `distance`), `transform.rotate` (`axis`, default `n`; `angle` in
  degrees; `snap` rounds it to a multiple of that step), `transform.scale` (`factor`, a number
  or `[u, w, n]`), `transform.mirror`, `transform.array` (`count`; `kind` `linear` with `axis`
  and `spacing`, or `circular` with `angle`, default 360). Each also takes `text` (what the
  Measurements box would hold for the tool), `elements` (default: the selection), `copy`,
  `frame` (default: the tool frame), `at_ms` (steps of a drag within 500 ms merge into one undo
  step) and `preview` (sets the see-through preview without changing the model). Each returns
  `copies` (new object ids), `selection` and `revision`. In the section scope
  (`selection.set_scope` `in_section`) a move, rotate, scale or mirror without `copy` first
  cuts the section slab out of the bodies that hold the elements: `copies` then lists the
  slices (new objects named after their body, e.g. *Block slice*) and the bodies wholly in the
  slab, which are what moved and become the selection. With nothing in the slab it fails with
  *Nothing selected reaches into the section*.
  `transform.cut_out` (`elements`, default: the selection; `copy`) takes what lies in the
  section slab out of the selected bodies, closed, or of the selected faces, open (a selected
  edge or vertex counts for the faces all of whose edges or corners are selected). Each body
  cut becomes a group of its name holding the body and the slice (*Block slice*); with `copy`
  the body stays whole. It returns `copies` (the slices, which become the selection),
  `selection` and `revision`. It needs the section in use (the `in_section` scope, a section
  mode, isolation or a switched-on section plane), else it fails with *Turn on the section to
  cut out*; with nothing in the slab, with *Nothing selected reaches into the section*.
  `transform.gizmo` (`tool`, default `move`) returns the transform gizmo of the selection:
  `origin` (the middle of the selection), the tool frame's axes `u`, `w`, `n` and its `size`,
  or `null` with nothing selected. `transform.drag_gizmo` (`tool`, `handle` — `u`, `w`, `n` for
  the arrows, `tilt_u`, `tilt_w`, `turn_n` for the rings —, `path` of pointer positions,
  `viewport`, `copy`, `elements`) drags it as the window does and returns the transform result
  with the `kind` it made and the `gizmo` afterwards
- **View**: `view.section_style`, `view.drawn_section` (the cut the view draws: `mode`,
  `normal`, and its `bottom` and `top` along the normal in mm; a switched-on section plane's
  own slab, else the section slab on the active plane),
  `view.section_outline`, `view.set_style` (`theme`, `horizon`, `reduced_motion`),
  `view.set_tool`, `view.pick` (GPU picking: `kind`, `element`, `object`, `point` or `null`),
  `view.select`, `view.screenshot`

Meta methods: `rpc.methods`, `rpc.coverage`, `rpc.shutdown`. Domain errors use code `-32001` with
a localised `message` and the English `data.message_id`.

## Start-up switches for screenshots and tests

| Variable | Effect |
|---|---|
| `SKETCHLINUX_SAMPLE=torus` | open a built-in test document (vase, torus, cylinder, box) |
| `SKETCHLINUX_VIEW="Top Front"` | start in a navigation-cube view |
| `SKETCHLINUX_TAB=plane` | ribbon tab (view, plane, section, select, modify) |
| `SKETCHLINUX_PANEL=outliner` | side panel page (properties, outliner, history, library) |
| `SKETCHLINUX_SECTION_MODE`, `SKETCHLINUX_UNIT`, `SKETCHLINUX_PLANE` | section mode, unit, plane as typed in the Measurements box (`0; 0; 100`, `origin 0; 0; 1 cm`, `angles 90; 0; 0`, `100 % = 2 m`) |
| `SKETCHLINUX_THEME=dark` | light, dark or system style |
| `SKETCHLINUX_SIZE=560x800` | window size |
| `SKETCHLINUX_ACTION=win.preferences` | run window actions after start, comma-separated (e.g. `win.select-all,win.parametric`) |
| `SKETCHLINUX_NO_RECOVERY=1` | do not offer to recover autosaves at start |
| `SKETCHLINUX_AUTOSAVE_EDITS=50` | headless host: autosave after this many edits (`0` turns it off) |
| `SKETCHLINUX_NO_WELCOME=1` | skip the first-run welcome |
| `SKETCHLINUX_INSPECTOR=0` | start with the inspector hidden |
| `SKETCHLINUX_A11Y_REPORT=file.json` with `GTK_A11Y=test` | write the accessibility report and quit (`@a11y` scenarios) |
| `SKETCHLINUX_A11Y_WATCH=file.json` with `GTK_A11Y=test` | keep running; whenever `file.json.request` appears, delete it and write the accessibility report to `file.json` (the text snapshots of the visual tests) |

The renderer shares frames with GTK through dma-buf when the Vulkan driver can export memory, and
falls back to a CPU copy otherwise; Preferences → Diagnostics shows which path is in use and why.
