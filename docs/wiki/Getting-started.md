# Getting started

This tour takes about ten minutes. It shows the window, how to look at an object, how to
select parts of it and how to save your work.

## 1. Start the program

Start SketchLinux (see [[Home]] for installing it). On the first start a short
**Welcome Tour** explains the window. You can open it again later from the main menu (☰ in the
top-right corner) → **Welcome Tour**.

A new window holds an empty document. The empty view offers the **Component library**: it
opens the **Library** page of the side panel, from which you drag ready-made parts into the 3D
view (the same page opens with **Library** on the **View** tab). **Start on the empty floor
plan** hides the empty view.

![The empty document with the component library](https://raw.githubusercontent.com/InzLukaszFuszara/SketchLinux/main/design/screenshots/m3-empty-state-en.png)

## 2. The parts of the window

- The **header bar** at the top has the undo and redo buttons, the document name and the main
  menu (☰).
- The **ribbon** below it has the tabs **View**, **Plane**, **Section**, **Select** and
  **Modify**. Each
  button shows a symbol and a caption; hover over it to see what it does and its shortcut.
- The **Measurements** box in the bar at the bottom is where you type values.
- The **3D view** fills the middle. The **navigation cube** sits in its top-right corner.
- The **side panel** on the right has four pages: **Properties** (the inspector),
  **Outliner**, **History** and **Library**. Show or hide it with F9.
- The **status bar** beside it summarises the selection, the plane and the tool frame.

More in [[Window and navigation]].

## 3. Look around

- **Orbit**: drag with the left mouse button. The point you grab stays under the pointer.
- **Pan**: drag with the right mouse button, or Shift + drag.
- **Zoom**: turn the mouse wheel. The view zooms towards the pointer.
- **Show everything**: press Home.
- **Standard views**: press 1 (Front), 3 (Right), 7 (Top) or 0 (isometric), or click a face,
  edge or corner of the navigation cube.

## 4. Select something

- **Click** a face, an edge or a vertex to select it. Esc clears the selection.
- **Shift + click** adds to the selection, **Ctrl + click** toggles an element.
- On the **Select** tab, the filter buttons **Vertices**, **Edges**, **Faces** and
  **Objects** choose what clicks can pick.
- **All** (Ctrl+A) selects everything the filter allows, **Invert** (Ctrl+I) everything that
  is not selected.

The **Properties** page of the side panel shows what you selected: lengths, areas and normals.
More in [[Selection]].

## 5. Undo, save and reopen

- Press **Ctrl+Z** to undo and **Ctrl+Shift+Z** to redo. A short message names the step.
- Press **Ctrl+S** to save. The first time, the program asks for a file name. Documents are
  `.skl` files.
- Press **Ctrl+O** to open a document. Recent documents are in ☰ → **Open recent**.

SketchLinux saves a copy of your work in the background. If the program or the computer
crashes, the next start offers to recover it. More in [[Documents and files]].

## 6. Find any command

Press **Ctrl+K** to open the **command palette** and type what you want to do, for example
*top view* or *save*. Press **Ctrl+?** to see every keyboard shortcut
([[Keyboard shortcuts]]).

## What next

Drawing tools are not part of version 0.3 yet. Bézier curves arrive in 0.4. Until then you can
insert parts from the component library, move, rotate, scale, mirror and copy them on the
**Modify** tab ([[Moving and copying]]), and build simple models (boxes, groups, components)
with [[Scripting with Ruby]].
