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
cargo run -p sketch-app -- table.skl                 # open a document
cargo run -p sketch-app -- --migrate old.skl new.skl # upgrade a file to the current format
bundle exec rake native                              # native Ruby extension
```

## Packages

- **AppImage**: `packaging/appimage/build.sh` (downloads linuxdeploy on first run).
- **Flatpak**: generate `packaging/flatpak/cargo-sources.json` with
  [flatpak-cargo-generator](https://github.com/flatpak/flatpak-builder-tools/tree/master/cargo), then
  `flatpak-builder --user --install --force-clean build-flatpak packaging/flatpak/io.github.inzlukaszfuszara.SketchLinux.yml`.
  CI does both automatically. Keep `runtime-version` on a supported GNOME runtime.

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
- **Timeline**: `timeline.features`, `timeline.rollback_to`, `timeline.suppress`,
  `timeline.edit`, `timeline.delete`, `timeline.set_parametric`
- **Selection**: `selection.get`, `selection.pick` (`elements` or a `method`: all, none, invert,
  connected, grow, shrink, loop, ring, angle, similar), `selection.region` (rect, lasso, touch,
  paint), `selection.query` ([selection-queries.md](selection-queries.md)), `selection.clear`,
  `selection.set_filter`, `selection.set_sticky`, `selection.history`,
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
- **Section slabs**: `view.set_section` (an undoable document edit) takes `mode`, `height` and
  `depth` (mm or `"50 %"`), `origin`, `pov` or `text` (turns the slab about its reference
  point), `placement` (`centred`, `in_front`), `isolate` and `follow_view`; `view.slab`
  returns the slab with `reference` and `normal`; `view.slice_through` (`steps`, by the depth);
  `selection.slab` (`crossing`, `operator` — *add* by default) picks everything inside;
  `selection.pick` also takes the method `{"slab": {"slab": {...}, "crossing": false}}` and
  `selection.history` lists each step's `slab`; `view.section_outline_length` returns the
  outline's total length from the GPU compute shader (`gpu`) and the CPU reference (`cpu`)
- **Soft selection** (ROADMAP §3.8): `selection.set_soft` (an undoable document edit) takes
  `centre` (`[x, y, z]`, a text such as `"0; 0; 3 m"`, or `"selection"`), `r_in` and `r_out`
  (mm, `"2 cm"` or `"50 %"`), `profile` (`smoothstep`, `cosine`, `gaussian`, `linear`,
  `constant`), `pov` and `radii` (ellipsoid factors along `U`, `W`, `N`); unset values keep
  their current setting. `selection.soft` returns the settings or `null`;
  `selection.soft_weights` (`all`) returns `[{element, weight}]` for the vertices of the
  selection's bodies (every body when nothing is selected or with `all: true`).
  `view.set_style` takes `heat_map` to show or hide the heat map and the radius rings
- **See-through pass** (ROADMAP §3.15): `view.preview_move` (`along`: `u`, `w`, `n` of the
  soft selection's frame — the active plane's without one — or `[x, y, z]`; `distance` in mm,
  `"5 mm"` or `"10 %"`; without `along` the preview ends) previews a move without applying it;
  `view.see_through` returns `selected`, `elsewhere` (selected outside the slab in use),
  `affected` (`element`, `point`, `weight`, `inside`, `moved`), `ghosts` (`reference`,
  `normal`, `range`) and `preview`
- **Section planes** (ROADMAP §7 M3.8): `section_plane.add` (`name`, `origin` as a point or
  text, `pov`; defaults from the active plane) adds one and makes it active, returning `id`,
  `name`, `origin`, `pov`, `scale`, `normal`, `active`; `section_plane.list`,
  `section_plane.edit` (`plane`, `origin`, `pov`), `section_plane.set_active` (`plane` or
  `null`), `section_plane.remove`; `section_plane.outline` (`plane`, default the active one)
  returns polylines with `points`, `plane_points` (U, W in mm), `closed` and `length`;
  `section_plane.export_svg` (`plane`, `path`) writes them as SVG in millimetres. While a
  section plane is active and the section mode is off, the view cuts at it as in *Cut* mode
- **Tool frame** (ROADMAP §3.13, §7 M3.10): `tool_frame.get` returns `source` (`plane`,
  `typed`, `picked`, `view`, `world`), `origin`, `pov`, `scale`, `locked` and the axes `u`, `w`,
  `n`; `tool_frame.set` (`source`, `pick` as faces, edges or vertices — implies `picked` —,
  `pov`, `origin`, `scale` as mm or text, `locked`) changes it as one undo step;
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
  `copies` (new object ids), `selection` and `revision`
- **View**: `view.section_style`,
  `view.section_outline`, `view.set_style` (`theme`, `horizon`, `reduced_motion`),
  `view.set_tool`, `view.pick` (GPU picking: `kind`, `element`, `object`, `point` or `null`),
  `view.select`, `view.screenshot`

Meta methods: `rpc.methods`, `rpc.coverage`, `rpc.shutdown`. Domain errors use code `-32001` with
a localised `message` and the English `data.message_id`.

## Start-up switches for screenshots and tests

| Variable | Effect |
|---|---|
| `SKETCHLINUX_SAMPLE=torus` | open a sample (vase, torus, cylinder, box) |
| `SKETCHLINUX_VIEW="Top Front"` | start in a navigation-cube view |
| `SKETCHLINUX_TAB=plane` | ribbon tab (view, plane, section, select) |
| `SKETCHLINUX_PANEL=outliner` | side panel page (properties, outliner, history) |
| `SKETCHLINUX_SECTION_MODE`, `SKETCHLINUX_UNIT`, `SKETCHLINUX_PLANE` | section mode, unit, plane vector |
| `SKETCHLINUX_THEME=dark` | light, dark or system style |
| `SKETCHLINUX_SIZE=560x800` | window size |
| `SKETCHLINUX_ACTION=win.preferences` | run window actions after start, comma-separated (e.g. `win.select-all,win.parametric`) |
| `SKETCHLINUX_NO_RECOVERY=1` | do not offer to recover autosaves at start |
| `SKETCHLINUX_AUTOSAVE_EDITS=50` | headless host: autosave after this many edits (`0` turns it off) |
| `SKETCHLINUX_NO_WELCOME=1` | skip the first-run welcome |
| `SKETCHLINUX_INSPECTOR=0` | start with the inspector hidden |
| `SKETCHLINUX_A11Y_REPORT=file.json` with `GTK_A11Y=test` | write the accessibility report and quit (`@a11y` scenarios) |

The renderer shares frames with GTK through dma-buf when the Vulkan driver can export memory, and
falls back to a CPU copy otherwise; Preferences → Diagnostics shows which path is in use and why.
