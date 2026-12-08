<!--
SPDX-FileCopyrightText: 2026 SketchLinux contributors
SPDX-License-Identifier: CC-BY-SA-4.0
-->
# Windows installer

`build.sh` builds `SketchLinux-x86_64-setup.exe` in an [MSYS2](https://www.msys2.org) **UCRT64**
shell. It needs these packages (`pacman -S --needed …`):

```text
mingw-w64-ucrt-x86_64-rust mingw-w64-ucrt-x86_64-pkgconf mingw-w64-ucrt-x86_64-gcc
mingw-w64-ucrt-x86_64-gtk4 mingw-w64-ucrt-x86_64-libadwaita mingw-w64-ucrt-x86_64-gettext
mingw-w64-ucrt-x86_64-librsvg mingw-w64-ucrt-x86_64-imagemagick
```

and [Inno Setup 6](https://jrsoftware.org/isinfo.php) with `iscc` on the `PATH`.

- `dist/SketchLinux` holds the program as it is installed: `bin/` (the program and every DLL
  it needs), `lib/gdk-pixbuf-2.0` (image loaders) and `share/` (GTK's settings schemas and
  icons). It can also be run from there without installing.
- The installer asks whether to install for all users or only the current one, adds a Start
  menu entry, opens `.skl` documents with SketchLinux and has an uninstaller.
- The Vulkan loader and the GPU driver come from the system (they come with the graphics
  driver), as on Linux.
- `smoke-test.sh` checks a build without a GPU through the JSON-RPC host; `window-test.ps1`
  checks that the window opens.
