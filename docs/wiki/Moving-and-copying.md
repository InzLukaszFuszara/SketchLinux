# Moving and copying

The **Modify** tab holds the tools that move, turn, scale, mirror and copy what you have
selected, and the **tool frame** they work in. Every tool works on whatever you selected:
whole objects, faces, edges or vertices (see [[Selection]]).

![The Modify tab with the tool frame, the gizmo on the selected box, a mirrored copy and a row of copies](https://raw.githubusercontent.com/InzLukaszFuszara/SketchLinux/main/design/screenshots/m3-tool-frame-en.png)

## The tool frame

The tool frame is a small coordinate system: an **origin** and three axes, **U** and **W** in
its plane and **N** across it. It is set as a sketch plane is (see [[Sketch planes]]): its
**Position** X, Y and Z in the document unit, and its **Angles** about the world X, Y and Z
axes in degrees or radians, as chosen next to them. One frame is shared by all the tools, so a
direction you set up once is used by the next tool too.

Choose where the frame comes from in **Source**:

| Source | The frame |
|---|---|
| **Active plane** (default) | follows the active sketch plane |
| **Selection** | sits at the centre of what is selected, turned as the active plane |
| **Typed** | the position and angles you type; typing angles makes the frame typed |
| **Picked geometry** | the selected face, edge, or two or three vertices |
| **View** | faces you, from the current view direction |
| **World** | the world axes at the world origin |

The tools work on what you selected on the **Select** tab: clicks in the view on the Modify
tab do not change the selection.

The frame is drawn as a gizmo while the Modify tab is open; drag its arrows and rings as with
the plane gizmo. The status bar always shows it, e.g.
`Frame: Selection (110 mm; 10 mm; 10 mm · 0°; 0°; 0°) · locked`.

When you pick another tool, an unlocked frame goes back to the active plane. Press **Lock** to
keep the frame while you switch tools.

Type in a **Position** or **Angles** field and press Enter to apply all three. On the Modify
tab the **Measurements** box also moves the frame:

- `origin 0; 0; 3 m` sets the origin;
- `u; w; n`, e.g. `50 mm; 0; 25 mm`, moves the origin in frame coordinates (when no tool is on).

## Move, Rotate, Scale, Mirror and Array

### With the gizmo

On the Modify tab the gizmo sits at the middle of the selection and stays there while you
change it; when you select something else it moves to the middle of the new selection. In
the **In section** scope it sits at the middle of what lies in the slab. With nothing
selected there is no gizmo. Its arrows and rings point along the tool frame's axes U, W and N.
Its arrows move the selection, or scale it with **Scale** on, and its rings rotate it, with
any tool: the Modify tab has no Rotate button. Shift with the arrow keys and Page
Up/Down moves the selection one step along U, W or N.

- Hover over an arrow or a ring: it lights up in amber, so you see what a drag will take.
- Drag an **arrow** to move the selection along that axis. With **Scale** on, dragging an
  arrow scales the selection along that axis: dragging by the arrow's length doubles it.
- Drag a **ring** to rotate the selection about that axis. The ring about N is drawn too.
  Right-click a ring to type the angle.
- **Right-click** an arrow or a ring, or hold the left button on it for a second, to type the
  amount: a length (`10 mm`, `2 cm`), an angle
  in degrees, or a scale factor. Press Enter to apply it, Escape to cancel. A value that cannot
  be read is marked red.
- With **Copy** on, a drag transforms a copy and the copy becomes the selection.

Each drag, and each typed amount, is one step of undo.

### With typed values

Select something, press **Move** or **Scale** on the Modify tab and type the amount
in the **Measurements** box, then press Enter. Lengths without a unit are in the document unit.
**Mirror** acts as soon as you press it. **Array** opens a box for its count and step; press
Enter there to make the copies.

| Tool | Type | Example |
|---|---|---|
| **Move** | `u; w; n`, or one length along N | `0; 0; 50 mm`, `10 mm` |
| **Scale** | one factor, or three factors along U, W and N | `2`, `2; 1; 1` |
| **Mirror** | nothing: press the button to mirror across the frame's U–W plane | |
| **Array** | in its own box: `count; spacing` in a row along U (or `w`, `n` first), `count; angle°` in a circle about N | `5; 20 mm`, `w 3; 60 mm`, `6; 360°` |

A full circle (`360°`) spreads the copies evenly; a smaller angle puts the last copy at the end
of the arc.

Turn on **Copy** to keep the original and transform a copy. Copies are new objects with new
ids, and they become the selection; after an array, the original and all its copies are
selected. Only whole objects can be copied.

### Changing only what lies in the section

With the selection scope **In section** (on the Select tab, see [[Selection]]), **Move**,
**Rotate**, **Scale** and **Mirror** change only what lies in the section slab:

1. The slab is cut out of every selected object it passes through, along its two faces. Both
   cuts are closed by flat faces, so the slice and what is left of the object stay solid; a
   cut through a ring or a tube leaves its hole open.
2. The slice becomes a new object next to the original, named after it (*Block slice*), and
   the tool moves, turns, scales or mirrors only the slice. The rest of the object stays where
   it was.
3. The slice becomes the selection, so the next tool changes it again.

An object that lies wholly in the slab is changed whole; selected objects that do not reach
into the slab stay as they are. If nothing selected reaches into the slab, the tool says
*Nothing selected reaches into the section*. Cutting and changing the slice is one step of
undo, also for a whole gizmo drag. With **Copy** on, the objects stay whole: a copy of the
slice is made and changed, and becomes the selection. Arrays, edits inside an open group or
component, and component instances are not cut. In the **Anywhere** scope the tools change the whole
selection as before.

### Cutting out what lies in the section

![Cut out: the middle of a column taken out whole and closed, and a band of one side of a second column cut out open; each column is now a group](https://raw.githubusercontent.com/InzLukaszFuszara/SketchLinux/main/design/screenshots/m3-cut-out-en.png)

**Cut out** (✂) on the Modify tab takes what lies in the section slab out of the selection and
makes it an object of its own. It works while the section is in use: with the selection
scope **In section**, a section mode, **Isolate** or a switched-on section plane. Otherwise
it says *Turn on the section to cut out*.

- A selected object (or every body of a selected group) is cut along the slab's two faces, and
  both cuts are closed by flat faces: the slice and the rest stay solid.
- Selected faces lose only their parts in the slab, and nothing is closed: the slice is an
  open surface and the object has an opening where it was. Selected edges or vertices count
  for the faces all of whose edges or corners are selected.

The object cut becomes a group with its name, in its place, holding the rest of the object and
the slice (*Block slice*), which becomes the selection. With **Copy** on, the object stays
whole and the slice is a copy of what lies in the slab. If nothing selected reaches into the
slab, it says *Nothing selected reaches into the section*. Cut out is one step of undo.

Each tool is one step on the timeline and one step to undo. Inside a section slab, the preview
of a tool is drawn in the see-through pass, so you can see where hidden parts would go (see
[[Window and navigation]]).
