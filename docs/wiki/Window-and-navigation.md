# Window and navigation

![The window with the ribbon, the navigation cube and the inspector](https://raw.githubusercontent.com/InzLukaszFuszara/SketchLinux/main/design/screenshots/m3-shell-en.png)

## The window

| Part | What it does |
|---|---|
| Header bar | Open, Save, Undo and Redo, the document name (• marks unsaved changes), the command palette, the inspector and the main menu ☰ |
| Ribbon | Tabs **View**, **Plane**, **Section**, **Select** and **Modify** with the buttons of each task |
| Context bar | The **Measurements** box for typed values |
| 3D view | The model, with the grid, the X, Y and Z axes, the horizon and the navigation cube |
| Side panel | **Properties** (the inspector), **Outliner**, **History** and **Library** |
| Status bar | A summary of the selection |
| Timeline | Along the bottom, when ☰ → **Parametric timeline** is on (see [[Undo and timeline]]) |

### The ribbon

- Open a tab with **Alt + its underlined letter**: Alt+V (View), Alt+P (Plane), Alt+S
  (Section), Alt+L (Select), Alt+M (Modify).
- Collapse the ribbon to its tabs with **Ctrl+F1** or by double-clicking a tab. Do the same
  again to expand it.
- The tabs and the groups of each tab are centred in the window.
- Hover over a button to see a tooltip with its shortcut.
- When a tab is wider than the window, an arrow appears at the left or right edge of the
  ribbon wherever there is more to see. Point at the arrow and the ribbon scrolls that way; a
  click moves it by most of its width. The mouse wheel over the ribbon scrolls it sideways too.

![The View tab scrolled to its end, with the arrow at the left edge](https://raw.githubusercontent.com/InzLukaszFuszara/SketchLinux/main/design/screenshots/m3-ribbon-arrows-pl.png)

### The side panel

Press **F9** to show or hide it. It has four pages:

- **Properties**: the selection (lengths, areas, normals), the object and its physics (see
  [[Simulation in MuJoCo]]), the camera and the active plane.
- **Outliner**: everything in the document (see [[Groups, components and tags]]).
- **History**: the selection history (see [[Selection]]).
- **Library**: ready parts to insert (see [[Groups, components and tags]]).

On a narrower window (below about 1000 px) the ribbon hides the captions under its buttons.
On a narrow window (below about 640 px):

- the side panel opens as a separate sheet;
- the tabs become a menu: the button ☰ under the header bar names the current tab and opens
  the list of all tabs;
- the header bar keeps only undo, redo and the main menu: **Open**, **Save**, the
  **Command palette** and the **Inspector** are in the main menu ☰.

![A window 360 px wide: the tabs in a menu, the arrow at the right edge of the ribbon](https://raw.githubusercontent.com/InzLukaszFuszara/SketchLinux/main/design/screenshots/m3-narrow-tabs-menu-en.png)

SketchLinux works down to a width of 360 px. On a low screen, a menu that does not fit scrolls up
and down (with the wheel or its scroll bar).

### Command palette

Press **Ctrl+K** and type a few letters of a command, for example *zoom* or *front view*. Every
command of the window is in the palette, together with its shortcut.

## Moving around the 3D view

| To | Mouse | Keyboard |
|---|---|---|
| Orbit | Drag with the left (or middle) button | Arrow keys turn the view by 15° |
| Pan | Drag with the right button, or Shift + drag | |
| Zoom in or out | Mouse wheel (towards the pointer) | + and − (towards the centre of the view) |
| Show the whole model | | Home, or **View → Zoom extents** |
| Front, Right, Top, isometric view | Navigation cube | 1, 3, 7, 0 |
| Perspective or parallel projection | **View → Parallel** | 5 |
| Right-click (touchpad, touch screen) | Hold the left button still for a second | |

- **Orbit about the point under the pointer.** When you start to orbit over the model, the
  point you grabbed stays where it is on the screen. Over empty space, the view orbits about
  its centre. You can turn this off in **Preferences → Navigation**.
- **Turntable.** With **View → Turntable** on, orbiting keeps the Z axis pointing up, like a
  model on a turntable. Without it, the view turns freely like a trackball.
- Views change with a short animation. If your desktop asks for reduced motion, they change at
  once.

### The navigation cube

The cube in the top-right corner of the view shows how the model is turned. Click one of its
26 parts to look from there:

- a **face** for Front, Back, Left, Right, Top or Bottom;
- an **edge** for a view between two faces, for example Top Front;
- a **corner** for an isometric view, for example Top Front Right.

Drag the cube to orbit the view.

## Units

Choose the unit on **View → Units**: millimetres, centimetres, metres, inches or feet. Since
version 0.2 the unit is stored in the document, and a new document starts in the unit you
chose last. Changing the unit does not resize the model: a 10 mm box becomes a 1 cm box, and
every length the window shows (the plane's position and size, the scale of 100 %, lengths and
areas in the inspector) is converted. You can type a length in any unit, whatever unit the
document uses, for example `25 mm`, `2,5 cm`, `3' 6"` or `1 1/2 in`: typing `1 cm` in a
millimetre document shows `10 mm`. In Polish, numbers use a decimal comma.

## Sketch planes

The **Plane** tab sets the *active plane*, the plane you will draw on (drawing arrives in
version 0.4). The default is the **Floor plan**; the presets **Floor plan**, **Front**,
**Right** and **45° slope** are in the command palette (Ctrl+K).

Type the position of the plane's origin as three lengths in the **Position** fields X, Y and
Z of the tab, for example `0 mm`, `0 mm` and `1 cm` (`50 %` in a field is half the scale of
100 %), and press Enter; or type three percentages of the scale of 100 % in the Measurements
box, for example `0; 0; 100` (100 mm up when 100 % = 100 mm). Turn the plane with the rings
of its gizmo, as on the Modify tab, or type its angles about the world X, Y and Z axes in the
Measurements box, for example `angles 90; 0; 0` (standing up, facing −Y). The **angle unit**,
degrees or radians, is chosen on the **View** tab next to the units. Width and height take
fractions too: `1/2 m; 3/4 m` or `½ m`.

More about planes and named planes: [[Sketch planes]].

## Section views

The **Section** tab cuts the model with a horizontal slab so that you can look inside:

| Mode | What you see |
|---|---|
| **Off** | The whole model |
| **Highlight** | The slab is highlighted, the rest is dimmed |
| **X-ray** | The model is see-through; the slab stays solid |
| **Cut** | Everything above the slab is removed |

**Isolate**, beside **Cut** in the **Section view** group, shows only the slab, whatever the
mode, also **Off**. It works on its own: the mode buttons do not turn it off, and it does not
change the mode, which is drawn again once **Isolate** is off.
**Ctrl+M** switches to the next mode. The slab lies on the active sketch plane, centred on
it, and is drawn as a translucent orange band around the plane. Set the **Slab depth** in the
tab or type it in the Measurements box, for example `4 mm`; a new document's slab is one of
its unit deep (1 mm, 1 cm, 1 in …); move or turn the plane on the
**Plane** tab to move the slab.
Parts that a section hides cannot be selected, and a click reaches what lies behind them:
in **Cut** mode or with **Isolate** on you can pick the inside of the model.

Where a closed model is cut, the cut face is filled with blue and hatched with diagonal
lines, so you can tell it apart without relying on colour. A model that is not closed (for
example a surface with a hole) shows only the orange outline of the cut. In **X-ray** mode
the see-through parts are blended in the right order however they overlap.

![Cut mode: the cut is filled and hatched](https://raw.githubusercontent.com/InzLukaszFuszara/SketchLinux/main/design/screenshots/m3-section-slab-en.png)

The slab turns with the plane: turn the plane on the Plane tab (see
[[sketch planes|Sketch planes]]) or click **Follow view**; the gizmo moves and turns the plane
and its slab while the Section tab is open. **Isolate** shows only
what is inside the slab, `[` and `]` step the plane and its slab through the model, and
Ctrl+wheel changes the depth. A screen reader announces the
mode and the slab whenever they change. See [[Selection]] for selecting slice by slice.

### What stays visible inside

On top of the model SketchLinux draws what you are working on, even where the outer surface
hides it. Hidden parts are drawn fainter and **dashed**, so you can tell them from the parts
you see directly:

- the **selection** (see [[Selection]]);
- the preview of a move: each point's path to where it would go;
- **selected elsewhere**: once you work with the slab, selected points outside it are marked
  with a blue **diamond** instead of a square, so the points you picked at earlier slab
  positions stay visible;
- **ghosts**: earlier slab positions you selected in are drawn as grey dashed outlines, except while the slab is isolated, when nothing outside it is drawn.

![The selection from an earlier slab position with diamonds, and the ghost of that slab](https://raw.githubusercontent.com/InzLukaszFuszara/SketchLinux/main/design/screenshots/m3-selected-elsewhere-en.png)

### Section planes

A **section plane** keeps a cut through the model so you can come back to it. On the
**Section** tab, **Add section plane** places one on the active plane, the one chosen on the
**Plane** tab, and switches it on; it keeps the section slab, centred on the plane and
reaching half the section depth to either side. While a section plane is on and the section
mode is **Off**, only what lies in its slab is shown, on both sides of the plane, and both
cuts are filled with the blue hatched section fill. With a section mode on (or **Isolate**),
the view draws the plane's own slab in that mode instead of the slab on the active plane, so
switching section planes in the outliner always shows the one switched on, with its origin,
angles and depth.

**Slice into planes** cuts the whole model into section planes in one step, like the slices of
a scan: parallel to the active plane, one section **Depth** apart and in step with the plane;
their slabs follow on from each other and cover the model from one end to the other, also
where it ends between two planes (at most 1000). None of them is switched on; switch the
one you want in the outliner. One Ctrl+Z removes the whole series.

Every section plane remembers where it was made: its origin, the turn (angles) and size of the
plane it lay on, and the section depth. Hover over its row in the outliner to see them.

Section planes are listed in the **Outliner**. The switch next to each one turns it on or off;
only one is on at a time. With its row focused, **Space** switches it and **Delete** removes it.
Each change is a step you can undo. From a script you can export the outline of a section
plane, where it cuts the model, as polylines or as an SVG drawing in millimetres (see
[[Scripting with Ruby]]).

![Two section planes in the outliner; the tilted one cuts the cylinder](https://raw.githubusercontent.com/InzLukaszFuszara/SketchLinux/main/design/screenshots/m3-section-planes-en.png)

![The section modes Off, Highlight, X-ray and Cut, and Isolate](https://raw.githubusercontent.com/InzLukaszFuszara/SketchLinux/main/design/screenshots/m3-section-modes.png)

## Appearance and preferences

Open ☰ → **Preferences** (Ctrl+,).

- **General**: the default unit, the orbit style (free trackball or turntable), orbiting about
  the point under the pointer, and whether to show the welcome tour on the next start.
- **Appearance**: the colour scheme (by default SketchLinux follows the light or dark style of
  your desktop), the horizon, silhouettes, the floor grid with the axes, and the floor grid's
  **spacing** and **size** (its whole width) in the document unit. Type a length such as
  `50 mm` or `1/2 m` and press Enter; leave a field empty to let the grid follow the unit and
  the model. The command palette opens this page with **Appearance**.
- **Diagnostics**: the graphics card, the driver and how frames reach the screen. Use **Copy
  to clipboard** and paste the result into a bug report.

Selected elements are shown with an outline **and** a tint, so you can tell them apart without
relying on colour.
