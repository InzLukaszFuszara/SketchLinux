# SketchLinux user manual

**SketchLinux** is a free 3D sketching program for Linux, built around Bézier curves. You draw
curves on tiltable sketch planes, weave them into a 3D mesh, sculpt it, turn it into solids and
print it. It is a native GNOME application, rendered with Vulkan and scriptable in Ruby.

> **Status: early development (version 0.3).** You can:
> - look at objects from every side, open and save documents, undo every change and follow
>   your edits on a timeline;
> - select elements in many ways, also slice by slice in a section slab;
> - set up sketch planes, then move, rotate, scale, mirror and copy in a tool frame;
> - edit groups and components in place, and export to MuJoCo.
>
> There are **no drawing tools yet**: curves arrive in version 0.4. The pages below
> describe what the current version can do. A feature that is not released yet is marked with
> the version it arrives in.

![SketchLinux with a table document, the outliner and the parametric timeline](https://raw.githubusercontent.com/InzLukaszFuszara/SketchLinux/main/design/screenshots/m3-table-timeline-outliner-en.png)

## Install

SketchLinux runs on 64-bit Linux (x86_64), on Wayland or X11, and, from version 0.3, on 64-bit
Windows 10 and 11. It needs a graphics driver with Vulkan 1.2.
Download a file from the [releases page](https://github.com/InzLukaszFuszara/SketchLinux/releases).

**AppImage** (runs without installing):

```bash
chmod +x SketchLinux-0.3.5-x86_64.AppImage
./SketchLinux-0.3.5-x86_64.AppImage
```

**Windows** (from version 0.3): run `SketchLinux-<version>-x86_64-setup.exe`. It installs for
you alone or, as administrator, for everyone, adds SketchLinux to the Start menu and opens `.skl`
documents. Uninstall it in *Settings → Apps*.

The program uses the language of your desktop (English or Polish). To choose one, start it
with `LANGUAGE=en` or `LANGUAGE=pl` in front of the command (on Windows, set the `LANGUAGE`
environment variable).

## Contents

- [[Getting started]]: a ten-minute tour
- [[Window and navigation]]: the window, the 3D view, the navigation cube, units, sections
- [[Documents and files]]: opening, saving, autosave and recovering after a crash
- [[Undo and timeline]]: undo, redo and the parametric timeline
- [[Sketch planes]]: position, angles, the scale of 100 % and named planes
- [[Selection]]: clicking, the filter, operators, queries, history and sets
- [[Moving and copying]]: the tool frame, Move, Rotate, Scale, Mirror and Array
- [[Groups, components and tags]]: the outliner and organising a model
- [[Simulation in MuJoCo]]: physics properties, joints and the export to MJCF
- [[Keyboard shortcuts]]
- [[Scripting with Ruby]]
- [[Visual tests]]: mouse-driven scenarios whose screenshot sequences Claude reviews (for contributors)
- [[Troubleshooting]]
- [[Release history]]
- Po polsku: [[Pierwsze kroki]]

## About this manual

The manual describes SketchLinux as you see it: button names, menus and shortcuts are the ones
the program shows in English. It is written together with the program, milestone by milestone
([ROADMAP §5.8](https://github.com/InzLukaszFuszara/SketchLinux/blob/main/ROADMAP.md)).
Found a mistake? [Open an issue](https://github.com/InzLukaszFuszara/SketchLinux/issues).

The text of this manual is licensed under
[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) by the SketchLinux contributors.
