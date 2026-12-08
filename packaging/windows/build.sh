#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Builds the Windows installer SketchLinux-x86_64-setup.exe. Runs in an MSYS2 UCRT64 shell with
# the packages listed in packaging/windows/README.md: the program is built with MSYS2's Rust
# and GTK, then copied with every DLL it needs, GTK's data and the image loaders into
# dist/SketchLinux (bin/, lib/, share/, the layout GTK expects), and Inno Setup packs that
# folder. The Vulkan loader and the GPU drivers come from the system, as on Linux.
set -euo pipefail
cd "$(dirname "$0")/../.."

APP_ID=io.github.inzlukaszfuszara.SketchLinux
PREFIX=$(cygpath -u "${MINGW_PREFIX:-/ucrt64}")
OUT=dist/SketchLinux
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)

cargo build --release -p sketch-app
rm -rf "$OUT"
mkdir -p "$OUT/bin" "$OUT/lib" "$OUT/share/glib-2.0/schemas" "$OUT/share/icons"
cp target/release/sketchlinux.exe "$OUT/bin/"

# GdkPixbuf image loaders (SVG icons), with a cache whose paths are relative to the folder.
loaders=lib/gdk-pixbuf-2.0/2.10.0
mkdir -p "$OUT/lib/gdk-pixbuf-2.0"
cp -r "$PREFIX/$loaders" "$OUT/lib/gdk-pixbuf-2.0/"
# Run from the folder, so that the cache names the loaders by relative paths, which
# GdkPixbuf resolves against the installation folder on Windows.
(cd "$OUT" && GDK_PIXBUF_MODULEDIR=$loaders/loaders gdk-pixbuf-query-loaders >$loaders/loaders.cache)

# Every DLL from the MSYS2 prefix that the program or a loader needs (ldd lists them all).
for f in "$OUT/bin/sketchlinux.exe" "$OUT/$loaders"/loaders/*.dll; do
  ldd "$f" | awk -v p="$PREFIX/" 'index($3, p) == 1 { print $3 }'
done | sort -u | while read -r dll; do cp -n "$dll" "$OUT/bin/"; done
# GLib's helper for spawning processes on Windows.
cp "$PREFIX"/bin/gspawn-win64-*.exe "$OUT/bin/" 2>/dev/null || true

# GSettings schemas of GTK, icons (Adwaita symbolic and the application's own), licences.
cp "$PREFIX"/share/glib-2.0/schemas/org.gtk.*.xml "$OUT/share/glib-2.0/schemas/"
glib-compile-schemas "$OUT/share/glib-2.0/schemas"
cp -r "$PREFIX/share/icons/Adwaita" "$PREFIX/share/icons/hicolor" "$OUT/share/icons/"
install -Dm644 "data/icons/$APP_ID.svg" "$OUT/share/icons/hicolor/scalable/apps/$APP_ID.svg"
gtk4-update-icon-cache -q -t -f "$OUT/share/icons/hicolor" || true
cp -r LICENSE LICENSES "$OUT/"

# The icon of the installer and the shortcuts.
rsvg-convert -w 256 -h 256 "data/icons/$APP_ID.svg" -o dist/icon-256.png
magick dist/icon-256.png -define icon:auto-resize=256,64,48,32,16 dist/sketchlinux.ico

iscc //Q "//DVersion=$VERSION" "//DSource=$(cygpath -w "$PWD/$OUT")" \
  "//DIcon=$(cygpath -w "$PWD/dist/sketchlinux.ico")" "//O$(cygpath -w "$PWD")" \
  packaging/windows/sketchlinux.iss
echo "Built SketchLinux-x86_64-setup.exe ($VERSION)"
