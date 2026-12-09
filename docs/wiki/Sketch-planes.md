# Sketch planes

A **sketch plane** is the plane you draw on. Every document has the **Floor plan**, a
horizontal plane through the origin, and you can add as many named planes as you need. One
plane is **active** at a time. The **Plane** tab of the ribbon (Alt+P) shows and changes the
active plane.

## Position and angles

A plane is placed by its **origin** and turned by three **angles**.

**Position.** The **X**, **Y** and **Z** fields give the origin along the world axes as
lengths in the document's unit, for example `100 mm`; a length in another unit is converted
(`1 cm` shows as `10 mm` in a millimetre document), and `50 %` is a percent of the scale of
100 % (see below). Press Enter in any of them to apply all three. You can also type the position in the
**Measurements** box at the bottom of the window as percentages of the scale of 100 %: with
100 % = 100 mm, `0; 0; 100` puts the origin 100 mm above the world origin; `0 %, 0 %, 100 %`
and `x=0 y=0 z=100` work too. With `;` between the numbers you can use a decimal comma:
`12,5; 0; 0`.

**Angles.** The angles turn the plane about its origin, starting from the floor plan: first
about the world X axis, then about Y, then about Z. Turn the plane with the rings of the
**gizmo** (see below), or type the angles in the **Measurements** box: `angles 90; 0; 30`
(Polish: `kąty 90; 0; 30`). A value may carry its own unit: `90°` or `1,5708 rad`. The
**angle unit**, degrees (`°`) or radians (`rad`), is chosen on the **View** tab next to the
units; it applies to every angle you type or see, and SketchLinux remembers it.

| Angles X; Y; Z | Plane |
|---|---|
| `0; 0; 0` | Floor plan (horizontal) |
| `90; 0; 0` | Front (vertical, facing −Y) |
| `90; 0; 90` | Right (vertical, facing +X) |
| `0; -45; 0` | Tilted 45°, rising towards +X |
| `0; 0; 30` | Horizontal, its U axis turned 30° from X |

The
presets **Floor plan**, **Front**, **Right** and **45° slope** set the angles from the command
palette (Ctrl+K). The status bar shows the active plane as
`Plane: Roof (0 %; 0 %; 100 % · 0°; −45°; 0°)`.

Files from SketchLinux 0.3.0 and scripts may still give a plane a **plane vector** of three
percentages, e.g. `0; 0; 100` for the 45° slope. The plane then gets the angles of that
vector: it lies where it did.

## The scale of 100 %

The percentages have a **length**, the plane's scale of 100 %. A new document uses 100 of
its unit, for example 100 mm. The scale never turns the plane. It sets how far a percentage
of the position reaches, and it gives a length to percentages typed in length fields. The
Plane tab has no field for it: type lengths instead.

- In the Measurements box, add the scale as a fourth value, `0; 0; 100; 2 m` (the origin
  goes 2 m up), or type it on its own: `100 % = 2 m` or `scale 2 m`.
- Length fields accept percentages of the scale. With 100 % = 2 m, `50 %` in the slab
  height is 1 m.
- The scale must be a positive length. Otherwise SketchLinux says "The scale of 100 % must be
  a positive length, e.g. 100 mm" and nothing changes.
- Changing the document's unit does not change the scale: 2 m stays 2 m.

The inspector on the right shows the position and the angles of the plane.

Every plane has its own scale. New planes get the document's default scale, which scripts
set with `doc.pov_scale = "1 m"`.

## The size of a plane

A plane is drawn as a rectangle with a grid, centred on its origin. Type its width (along U)
and height (along W) in the **Size** field of the Plane tab and press Enter: `2 m; 1 m`,
`30 cm × 15 cm`, fractions such as `1/2 m; 3/4 m`, `1 ¼ m` or `½ m`, or percentages of the
scale of 100 %, `50 %; 50 %` (also `1/4 %`). One value makes a square.
Leave the field empty, or type `auto`, and the plane is sized to the model again, as new
planes are. Both lengths must be positive; otherwise SketchLinux says "The size of a plane
must be two positive lengths, e.g. 2 m; 1 m". The size is one step of undo and is saved with
the document. In scripts: `doc.active_plane.size = "2 m; 1 m"`, `= [2000, 1000]` (mm) or
`= nil`.

## The origin and the gizmo

![The Plane tab with the gizmo, the plane list and the outliner](https://raw.githubusercontent.com/InzLukaszFuszara/SketchLinux/main/design/screenshots/m3-plane-gizmo-en.png)

Every plane passes through its **origin**. To move it:

- type it in the **Position** fields **X**, **Y** and **Z** of the Plane tab and press Enter,
  or type `origin 0; 0; 3 m` in the Measurements box;
- run *Pick the origin of the plane* from the command palette (Ctrl+K) and click a point in
  the 3D view. A corner of the model snaps to the vertex, a face gives the point on the face,
  and empty space gives the point on the plane;
- drag the **gizmo**. While the Plane tab is open, the gizmo shows the plane's axes at the
  origin: red U, green W and blue N, drawn over the model. It works as the gizmo of the Modify
  tab: the axis under the pointer lights up amber; drag an arrow to move the origin along it,
  and drag a ring to turn the plane about that axis (the rings about U and W tilt it, the ring
  about N turns it in its own plane); the angles change as you drag. Right-click an arrow or a
  ring (or hold the left button on it for a second) to type a length or an angle. Each drag is
  one step of undo;
- use the keyboard: in the 3D view, `Shift+←/→` and `Shift+↑/↓` move the origin along U and W,
  and `Shift+Page Up/Page Down` along N, by 10 % of the scale of 100 %. A screen reader
  announces where the plane is.

The grid of the active plane is drawn at its origin. **Plane grid** on the Plane tab hides it.
**Look at plane** (`Shift+V`, also in the command palette) turns the camera straight onto
the plane and centres the origin. W points up. The camera stays on the side of the plane it is
on. From the front (the side the normal N points to), U points right. From behind, you see the
plane from behind, so U points left.

## Named planes

**Save plane** on the Plane tab keeps the active plane under the name typed next to it. The
drop-down on the Plane tab lists every plane; choosing one makes it active. The outliner lists
the planes too: press Enter on a plane, or double-click it, to make it active. To delete a
plane, make it active and click **Delete plane** on the Plane tab (also in the command palette,
Ctrl+K), or focus its row in the outliner and press **Delete**. Scripts can add, rename,
move, activate and delete planes. Every change is one step of undo and is saved with the
document. The floor plan cannot be deleted, so **Delete plane** is greyed out while it is
active. When you delete the active plane, the floor plan becomes active.

```ruby
doc = SketchLinux.active_document
roof = doc.planes.add(name: "Roof", origin: [0, 0, 3000], angles: [0, -45, 0])
roof.activate
roof.name = "Main roof"
roof.pov_scale = "2,5 m"
doc.planes.map(&:name)                  # => ["Floor plan", "Main roof"]
doc.active_plane.tilt.angle_deg.round(6) # => 45.0
roof.angles = "0; -30; 15"              # or [0, -30, 15]
roof.origin_percent = [0, 0, 120]       # 120 % of 2,5 m up: 3 m
roof.angles                             # => [0.0, -30.0, 15.0]
roof.delete                             # the floor plan is active again
```

`planes.add` also takes `pov:` instead of `angles:` (the plane gets the angles of that
vector), and `plane.pov = [0, 0, 100]` turns a plane the same way. `plane.pov` reads the
vector of the plane's normal.

`SketchLinux::Pov` is a plain value: `Pov.new(0, 0, 100, scale: 2000).vector` is
`[-2000, 0, 2000]` (mm), `#length(50)` is half the scale, and `#normal`, `#frame` and `#tilt`
describe the plane. `Pov.parse("0; 0; 100; 2 m")` reads typed text with the program's own
rules.

Scripts place, view and save planes like this:

```ruby
plane = doc.active_plane
plane.origin_text = "0; 0; 3 m"
plane.nudge(:u)                       # 10 % of the scale along U
doc.camera.look_at_plane              # from the camera's side, W up
plane.save_as("Roof")                 # a named copy, now active
```

## Construction planes

A construction plane is built from parts of the model and follows them: when the model
changes, the plane moves with it. Scripts build them with `doc.planes.construct`:

| Construction | Arguments | The plane |
|---|---|---|
| `:three_points` | `points: [p, q, r]` | through three points or vertices |
| `:tangent` | `face:`, `point:` | touches a face at a point |
| `:angle_to_edge` | `edge:`, `angle:` | turned about an edge by an angle from the edge's face |
| `:mid_plane` | `a:`, `b:` | halfway between two points or two parallel faces |
| `:offset` | `base:`, `distance:` | parallel to a plane or face, `distance` in mm, `"2 m"` or `"50 %"` |

```ruby
box = doc.add_box(size: [1000, 1000, 1000])
top = SketchLinux::Ref.face(box.id, 1)
shelf = doc.planes.construct(:offset, name: "Shelf", base: top, distance: "50 %")
shelf.construction["kind"]             # => "offset"
box.move([0, 0, 500])                  # the shelf moves up with the box
```

Each construction plane is a step on the timeline. If one of its inputs is deleted, the plane
stays where it was and its timeline step is marked "An input of the construction plane is
missing". Moving or tilting a construction plane by hand turns it into an ordinary plane.

## Files

Documents saved by SketchLinux 0.3 use file format version 1, which stores the scales. Files
from version 0.2 open as before: they get a scale of 100 of their unit. Format version 3 also
stores the size of each plane; planes from older files are sized to the model.
