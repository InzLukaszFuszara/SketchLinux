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
one or more. When none is on, every kind can be picked. The filter also limits *All*, box
select and queries.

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

## The selection follows your edits

- When an edge is split, both halves stay selected.
- When vertices are merged, the result stays selected if one of them was.
- Elements that are deleted leave the selection.

## Selection sets

A **selection set** is a named selection stored in the document:

- a **static** set keeps exactly the elements it was made from;
- a **live** set keeps a recipe or a query and computes it again each time it is used, so it
  also finds elements that were added later.

Sets are shown in the [[outliner|Groups, components and tags]]. In version 0.2 you create and
use them from scripts (`SketchLinux::SelectionSet`, see [[Scripting with Ruby]]). Buttons
for sets in the window come in a later version.

## Coming later

- **Section slabs with depth** as a way of selecting arrive in version 0.3.
- **Lasso, touch and paint** regions, **edge loops and rings**, **faces within an angle** and
  **similar elements** already work from scripts. Tools for them in the window come later.
- Faces, edges and vertices inside a component instance cannot be picked yet. A click picks
  the whole instance until components can be opened for editing (version 0.3).
