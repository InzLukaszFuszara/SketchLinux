# Selection

SketchLinux has **one selection** for the 3D view, the outliner and scripts. Whatever you
select in one place is selected everywhere. Most commands act on the selection, and most of
the selection tools are on the **Select** tab of the ribbon (Alt+L).

![The Select tab, the selection history and a query, in the dark style](https://raw.githubusercontent.com/InzLukaszFuszara/SketchLinux/main/design/screenshots/m2-dark-select-history-en.png)

## Clicking

Click an element in the 3D view to select it. The element under the pointer is highlighted
before you click. Selected elements get an outline and a tint.

| Click with | Operator | Effect |
|---|---|---|
| nothing | **Replace** | The clicked element becomes the selection |
| Shift | **Add** | The element is added |
| Ctrl | **Toggle** | Selected becomes unselected, and the other way round |
| Ctrl+Shift | **Subtract** | The element is removed from the selection |
| Alt | **Intersect** | Only what is both selected and clicked stays selected |

Esc, or **Select → None**, clears the selection.

### Sticky mode

The **Operator** list on the Select tab sets what a click *without* keys does. Choose
**Add**, for example, to add elements with plain clicks, which is easier on a tablet or with a
pen. Choose **Replace** to go back to normal.

## What a click can pick: the filter

The filter buttons on the Select tab choose which kinds of elements can be picked:
**Vertices**, **Edges**, **Faces** and **Objects** (bodies, groups and components). Turn on
one or more. When none is on, every kind can be picked. With only some kinds on, a click
picks the nearest allowed element of what is under the pointer: with only **Vertices** on, a
click on a face picks its nearest corner, and the highlight under the pointer shows the same
element. The filter also limits *All*, box select and queries.

## Selecting many elements at once

| Button | Shortcut | What it does |
|---|---|---|
| **All** | Ctrl+A | Selects everything the filter allows |
| **None** | Esc | Clears the selection |
| **Invert** | Ctrl+I | Selects everything that is not selected, and deselects the rest |
| **Grow** | Ctrl+] | Adds one ring of neighbours around the selection |
| **Shrink** | Ctrl+[ | Removes the outer ring of the selection |
| **Connected** | | Adds everything connected to the selection |
| **Query** | Ctrl+F | Selects by properties (see below) |

### Box select

Press **B** or click **Box select**, then drag a rectangle in the 3D view:

- drag from **left to right** to select what lies **entirely inside** the rectangle;
- drag from **right to left** to select everything the rectangle **touches**.

While box select is on, the left button draws rectangles instead of orbiting; you can still
orbit with the middle button. Press **B** again to turn box select off. The keys and the
sticky operator work as for clicks: Shift + drag adds, and so on. Box select
is fast even on large models, about 0.1 s for a million faces.

## Queries

A query selects elements by their properties. Press **Ctrl+F** or click **Query**, type the
query and press Enter. Examples:

| Query | Selects |
|---|---|
| `face.area < 1 mm²` | faces smaller than 1 mm² |
| `face.normal.z > 0.9` | faces that point up |
| `edge.length >= 2,5 cm and z > 10` | long edges above 10 (in the document's unit) |
| `kind == "body" and tag == "Furniture" and not locked` | unlocked bodies tagged *Furniture* |
| `face.vertices > 4` | faces with more than four corners |

- Start with `face.`, `edge.`, `vertex.`, `body.`, `group.` or `instance.` to look
  at one kind only.
- Properties: `kind`, `area`, `length`, `size`, `x`, `y`, `z`, `normal.x`,
  `normal.y`, `normal.z`, `vertices`, `faces`, `tag`, `name`, `visible`,
  `locked`.
- Combine conditions with `and`, `or`, `not` and parentheses.
- Numbers may have a unit (`mm`, `cm`, `m`, `in` or `"`, `ft` or `'`) and a power
  (`mm²`, `in^2`). A number without a unit is in the document's unit.
- Both a decimal point and a decimal comma work.

If the program cannot read a query, it says why and where, for example *A closing parenthesis
is missing*. A query only reads the model; it never changes anything. The full language is in
[docs/selection-queries.md](https://github.com/InzLukaszFuszara/SketchLinux/blob/main/docs/selection-queries.md).

## Selection history

The **History** page of the side panel lists every selection step: how it was made, with
which operator and filter, and how many elements were selected after it.

- **Turn a step off** with its check box (*Use this step*). The selection is computed again
  as if that step had never happened. Turn it on again to bring it back.
- **Undo step** (Ctrl+Alt+Z) and **Redo step** (Ctrl+Alt+Shift+Z) undo and redo selection
  steps only. They are separate from model undo (Ctrl+Z), so you can try selections without
  touching your edits, and undo an edit without losing your selection.

## Deleting what is selected

**Delete** on the Select and Modify tabs, or the Delete key in the 3D view, deletes whatever is
selected in one step you can undo:

- a **vertex** takes the faces around it, an **edge** the faces on both sides, and a **face**
  itself; vertices and edges no face uses any more go too;
- an **object**, a group or a component instance goes whole, with what is selected inside it.

Scripts call `doc.delete` (the selection) or `doc.delete([refs])`.

## The selection follows your edits

- When an edge is split, both halves stay selected.
- When vertices are merged, the result stays selected if one of them was.
- Elements that are deleted leave the selection.

## Selection sets

A **selection set** is a named selection stored in the document:

- a **static** set keeps exactly the elements it was made from;
- a **live** set keeps a recipe or a query and computes it again each time it is used, so it
  also finds elements that were added later.

Sets are shown in the [[outliner|Groups, components and tags]]. In version 0.3 you create and
use them from scripts (`SketchLinux::SelectionSet`, see [[Scripting with Ruby]]). Buttons
for sets in the window come in a later version.

## Selecting in a section slab

A **section slab** is a layer of space of a given depth (see [[Section views|Window and navigation#section-views]]).
In dense models it lets you select slice by slice:

1. Open the **Section** tab and choose a mode other than **Off**. If the mode is **Off**,
   **Slice back**, **Slice forward**, **Follow view** and **Select in slab** switch to
   **Highlight** first, so you always see the slab you work with.
2. The slab always lies on the active sketch plane, centred on it: type its **Depth**, and
   place it by moving and turning the plane on the **Plane** tab, or click **Follow view** to
   turn the plane, and the slab with it, to face you. With the **Gizmo** on, drag the arrows
   to move the plane and its slab and the rings to turn them.
3. Click **Select in slab** (Shift+S). Everything inside the slab that the filter allows is
   **added** to the selection.
4. Press `]` to move the plane and its slab through the model by the slab's depth
   (**Slice forward**), `[` to go back, and select again.

The slab reaches half its depth to each side of the plane and is drawn as an orange band
around it. Ctrl+wheel in the 3D view makes the slab deeper or thinner. Moving or turning the slab never changes the selection; the **History** page shows
each slab pick, and each step remembers where its slab was. Every slab change is a step of
undo and is saved with the document.

Scripts use `doc.view.slab`:

```ruby
slab = doc.view.slab
plane = doc.active_plane
plane.origin = [0, 0, 50]                 # the slab follows the plane
doc.view.set_slab(depth: 4)               # a 4 mm slab, 48 to 52 mm
doc.selection.filter = [:vertex]
slab.select                               # add the points inside
plane.pov = [-100, -100, 0]               # turn the plane, and the slab, to face the front
slab.select
slab.slice_through                        # the plane moves one depth further
slab.select(operator: :subtract)
```

### Picking only inside the section

The **Scope** group on the Select tab decides where clicks and the box reach:

- **Anywhere** (the default): they pick whatever they reach.
- **In section**: they pick only elements that reach into the section slab on the active
  plane (an element counts when any part of it lies inside, so a box that spans a thin slab
  counts though none of its corners do). Choosing it shows the
  section in **Highlight** mode if no mode was on, so you see what can be picked. A click on
  something outside the slab picks nothing.

In section, **All** selects everything in the slab, and **Invert** flips only what lies in the
slab: the rest of the selection stays as it is. Switching the scope keeps the selection, so
you can select all in the section, switch to **Anywhere** and press **Invert** to select
everything except the section.

In section, **Move**, **Rotate**, **Scale** and **Mirror** change only what lies in the
section: they cut it out of the selected objects first (see [[Moving and copying]]).

The scope does not change **Select in slab**, queries or the other pick methods. Scripts use
`doc.selection.scope = :in_section` (or `:free`).

## Soft selection

A **soft selection** reaches past the selected elements and fades out with the distance: it is
at full strength within the **inner radius** of its centre and has no effect beyond the
**outer radius**. Between the two the strength falls off along a **profile**: Smoothstep (the
default), Cosine, Gaussian, Linear or Constant. Tools that deform the model with it come in a
later version; for now you set it up, see it and read its weights from scripts.

![The soft selection on the cylinder: the heat map and the two radius rings](https://raw.githubusercontent.com/InzLukaszFuszara/SketchLinux/main/design/screenshots/m3-soft-heat-en.png)

The **Soft selection** group on the Select tab:

1. Click **Soft** to turn the soft selection on. It is centred on the selection; click it
   again to turn it off, and moves are rigid again. Both are steps you can undo.
2. Click **Centre** to put the centre at the middle of the selection.
3. Type the **Inner** and **Outer** radius and press Enter. Any unit works, and so do
   percentages of the plane's 100 % (`5 %`). Typing a radius also turns it on.
4. Choose the profile from the list.

While it is on, the 3D view shows the heat map and the rings.

The **heat map** colours each point of the selected bodies (of every body when nothing is
selected) by its weight, from dark blue (no effect) to yellow (full strength). The colours get
lighter as the weight grows, so they read the same with every kind of colour blindness and in
greyscale; the legend next to the profile list shows the scale. The points are seen through
the model, so you can judge the back side too.

The inner ring is drawn **solid** and the outer ring **dashed**. While a section is shown the
rings are drawn where the falloff meets the active plane, so they show the reach on the
section; a ring the plane does not cut is not drawn. Drag a ring in the 3D view to
change its radius; the inner radius never grows past the outer one. Every change, typed or
dragged, is one step of undo, appears on the timeline and is saved with the document.

Scripts use `doc.selection.soft`:

```ruby
soft = doc.selection.soft
soft.set(center: [20, 0, 50], r_in: "10 mm", r_out: "3 cm", profile: :cosine)
soft.set(center: :selection)              # the middle of the selection
doc.active_plane.pov = [0, 0, 100]       # the falloff turns with the plane
soft.set(radii: [1, 1, 3])                # an ellipsoid, three times longer along N
soft.weights                              # { vertex reference => weight }
soft.weights(all: true)                   # every body, whatever is selected
soft.clear                                # off again: soft.set? is false
```

The distance is measured along the axes of the active sketch plane, as the section slab is:
turn the plane on the Plane tab and the falloff turns with it, while its centre stays where it
is. `radii` stretch it along the plane's `U`, `W` and `N` axes: with `[1, 1, 3]` a point 3 mm
along `N` counts as 1 mm away.

## Coming later

- Moving, rotating and scaling with the soft selection, the geodesic distance and profiles
  you draw yourself (version 0.9).
- A slab will also select a band of nodes on a flat sketch once curves arrive (version 0.4).
- **Lasso, touch and paint** regions, **edge loops and rings**, **faces within an angle** and
  **similar elements** already work from scripts. Tools for them in the window come later.
