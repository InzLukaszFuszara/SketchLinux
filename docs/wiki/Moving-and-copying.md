# Moving and copying

The **Modify** tab holds the tools that move, turn, scale, mirror and copy what you have
selected, and the **tool frame** they work in. Every tool works on whatever you selected:
whole objects, faces, edges or vertices (see [[Selection]]).

![The Modify tab with the tool frame taken from a sloping face, a mirrored copy and a row of copies](https://raw.githubusercontent.com/InzLukaszFuszara/SketchLinux/main/design/screenshots/m3-tool-frame-en.png)

## The tool frame

The tool frame is a small coordinate system: an **origin** and three axes, **U** and **W** in
its plane and **N** across it. It is set by a vector in percent of its **scale of 100 %**
(the scale works as for a sketch plane, see [[Sketch planes]]). One frame is shared by all the tools, so a direction you
set up once is used by the next tool too.

Choose where the frame comes from in **Source**:

| Source | The frame |
|---|---|
| **Active plane** (default) | follows the active sketch plane |
| **Typed** | the vector you type in **Vector**, e.g. `0; 0; 100` for a 45° slope |
| **Picked geometry** | the selected face, edge, or two or three vertices; two vertices also set the scale of 100 % to their distance |
| **View** | faces you, from the current view direction |
| **World** | the world axes, with a zero vector |

A picked face tilted 45° up towards +X reads `0 %; 0 %; 100 %`, and a front face
`−100 %; −100 %; 0 %`, the same numbers as the plane presets.

The frame is drawn as a gizmo while the Modify tab is open; drag its arrows and rings as with
the plane gizmo. The status bar always shows it, e.g.
`Frame: Picked geometry (0 %; 0 %; 100 %; 100 % = 40 mm) · locked`.

When you pick another tool, an unlocked frame goes back to the active plane. Press **Lock** to
keep the frame and its scale while you switch tools.

On the Modify tab the **Measurements** box also sets the frame:

- `pov 0 0 100` sets the vector;
- `100 % = 2 m` sets the scale of 100 %;
- `origin 0; 0; 3 m` sets the origin;
- `u; w; n`, e.g. `50 %; 0; 25 mm`, moves the origin in frame coordinates (when no tool is on).

## Move, Rotate, Scale, Mirror and Array

### With the gizmo

With **Move**, **Rotate** or **Scale** on and something selected, the gizmo sits at the
middle of the selection and stays there while you change it. Its arrows and rings point along
the tool frame's axes U, W and N.

- Hover over an arrow or a ring: it lights up in amber, so you see what a drag will take.
- Drag an **arrow** to move the selection along that axis. With **Scale** on, dragging an
  arrow scales the selection along that axis: dragging by the arrow's length doubles it.
- Drag a **ring** to rotate the selection about that axis. The ring about N is drawn too.
- **Right-click** an arrow or a ring to type the amount: a length (`10 mm`, `2 cm`), an angle
  in degrees, or a scale factor. Press Enter to apply it, Escape to cancel. A value that cannot
  be read is marked red.
- With **Copy** on, a drag transforms a copy and the copy becomes the selection.

Each drag, and each typed amount, is one step of undo.

### With typed values

Select something, press a tool on the Modify tab and type the amount in the **Measurements**
box, then press Enter. Lengths without a unit are in the document unit; percent is of the
frame's scale of 100 %.

| Tool | Type | Example |
|---|---|---|
| **Move** | `u; w; n`, one length along N, or `V` for the frame's vector | `0; 0; 50 mm`, `10 %`, `V` |
| **Rotate** | an angle about N through the origin, or an axis and an angle | `90`, `u 45`, `w -30°` |
| **Scale** | one factor, or three factors along U, W and N | `2`, `2; 1; 1` |
| **Mirror** | nothing: press Enter to mirror across the frame's U–W plane | |
| **Array** | `count; spacing` in a row along U (or `w`, `n` first), `count; angle°` in a circle about N | `5; 20 mm`, `w 3; 60 mm`, `6; 360°` |

With **V** and a scale of 1 m, Move moves exactly 1 m in the direction of the frame's vector.
A full circle (`360°`) spreads the copies evenly; a smaller angle puts the last copy at the end
of the arc.

Turn on **Copy** to keep the original and transform a copy. Copies are new objects with new
ids, and they become the selection; after an array, the original and all its copies are
selected. Only whole objects can be copied.

Each tool is one step on the timeline and one step to undo. Inside a section slab, the preview
of a tool is drawn in the see-through pass, so you can see where hidden parts would go (see
[[Window and navigation]]).
