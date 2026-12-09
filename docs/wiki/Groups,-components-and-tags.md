# Groups, components and tags

*Since version 0.2.*

## The outliner

The **Outliner** page of the side panel (F9) shows everything in the document as a tree:
groups, components, bodies, planes, tags and selection sets.

![The outliner in the dark style, in Polish](https://raw.githubusercontent.com/InzLukaszFuszara/SketchLinux/main/design/screenshots/m2-dark-outliner-pl.png)

- **Groups are folded**: click the arrow on the left of a group, or press **Right** and
  **Left** on its row, to show or hide what is inside. A group opens by itself when you select
  something in it in the 3D view, and every group is open while you search.
- **Search**: type in the field at the top to show only the rows whose names match.
- **Selection** works both ways: select rows to select those objects in the 3D view, and
  objects you select in the view are highlighted in the outliner. A click selects a row, so
  you can click from row to row; **Enter** or a double click opens a group or component. A
  click on a plane makes it the active plane, and a click on a selection set selects it.
- **F2** renames the chosen row.
- **Space** shows or hides a tag.
- **Delete** deletes the chosen objects. Like every edit, this can be undone with Ctrl+Z.

Each row says what it is, for example whether a tag is *hidden* or *locked*, or whether a
selection set is static or live.

## Groups

A **group** holds bodies and other groups so that you can move and select them together. With
the **Objects** filter on, select the group in the 3D view or in the outliner.

## Components

A **component** is a definition that can be placed many times. Each placement is an
**instance**. All instances share the definition: change the definition and every instance
changes. In a file, the definition is stored only once, so a model with many identical parts
stays small.

**Make unique** splits one instance off into its own definition, so that you can change it
without changing the others.

## Editing a group or component in place

*Since version 0.3.*

To change what is inside a group or a component, **open** it:

- double-click it in the 3D view,
- press **Enter** on it (or double-click it) in the outliner, or
- select it and run **Open the selected group or component** from the command palette.

Everything outside is dimmed and cannot be picked, and the context bar shows where you are, e.g.
**Table › Leg**. Inside, you pick and change faces, edges and vertices as usual. Inside a
component instance, every change goes to the definition, so **every instance changes**; moves
are measured in the placement of the instance you opened, even when it is turned. To change only
one instance, use *Make unique* first.

Press **Esc** or click outside to close one level; *Close every open group and component* in the
palette closes them all. When you close a group or instance, it is selected.

Screen readers announce what is open and how to close it. From Ruby:

```ruby
leg = doc.find(202)      # an instance of "Leg" in the group "Table"
leg.open                 # opens "Table" and then "Leg"
doc.breadcrumbs          # => "Table › Leg"
doc.editing.map(&:name)  # => ["Table", "Leg"]
doc.close_editing        # closes "Leg" and returns it
doc.close_editing(all: true)
```

## Component library

*Since version 0.3.*

The **Library** page of the side panel holds ready parts: 100 parts in seven categories
(Furniture, Kitchen, Food, Household, Garden and nature, Vehicles, Buildings and street) that
come with SketchLinux, and the parts in your own folders.

![The Library page of the side panel](https://raw.githubusercontent.com/InzLukaszFuszara/SketchLinux/main/design/screenshots/m2-library-en-light.png)

- **Find a part**: type in the field at the top. Names and categories are found in English and
  in the language of the interface. The drop-down shows one category, or only your folders.
- **Insert**: drag a part into the 3D view. It stands on the active sketch plane where you drop
  it (on a vertex or face under the pointer, otherwise on the plane). Or choose a part and press
  **Enter** or **Insert** to place it at the origin of the active plane.
- An inserted part is a **component**. Insert the same part again and the new instance shares
  the definition with the first one. The inserted instance is selected, and the insert can be
  undone like any edit.
- **Your own parts**: **Add folder…** adds a folder of `.skl` files. Files in a sub-folder get
  the sub-folder's name as their category. The folder button lists the folders and removes the
  ones you added. SketchLinux also reads `~/.local/share/sketchlinux/library` and the folders
  in the `SKETCHLINUX_LIBRARY` variable (separated by `:`).
- The bundled parts are licensed under **CC BY-SA 4.0**. They are miniatures (a chair is about
  46 mm tall); scale them when you need real sizes.

From a script: `doc.library.insert("furniture/chair", at: [100, 0, 0])` (see
[[Scripting with Ruby]]).

## Tags

A **tag** is a label you give to objects, for example *Furniture* or *Construction lines*.
Objects also get the tags of the groups they are in.

- A **hidden** tag hides everything that carries it. Press **Space** on the tag in the
  outliner to show or hide it.
- A **locked** tag keeps everything that carries it from being selected or changed.
- Queries can use tags: `tag == "Furniture"` (see [[Selection]]).

## What the window can do in version 0.3

In version 0.3 you **see, select, rename, show, hide and delete** groups, components and tags
in the window, **open** groups and components to edit them in place, and **insert** parts from
the library. You **create** them, place instances and use *Make unique* from scripts
(`Document#group`, `Document#make_component`, `Document#create_tag`; see
[[Scripting with Ruby]]). Commands for them in the window come with the modelling tools.

Materials come in a later version.
