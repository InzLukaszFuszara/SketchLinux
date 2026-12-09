#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Builds SketchLinux-x86_64.AppImage with linuxdeploy and its GTK plugin.
# The Vulkan loader and GPU drivers come from the host system (ROADMAP §4).
set -euo pipefail
cd "$(dirname "$0")/../.."

APP_ID=io.github.inzlukaszfuszara.SketchLinux
TOOLS=${TOOLS_DIR:-$PWD/target/appimage-tools}
mkdir -p "$TOOLS"
fetch() { [ -x "$TOOLS/$1" ] || { curl -fsSL -o "$TOOLS/$1" "$2"; chmod +x "$TOOLS/$1"; }; }
fetch linuxdeploy https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage
fetch linuxdeploy-plugin-gtk.sh https://raw.githubusercontent.com/linuxdeploy/linuxdeploy-plugin-gtk/master/linuxdeploy-plugin-gtk.sh

cargo build --release -p sketch-app
rm -rf AppDir
install -Dm755 target/release/sketchlinux AppDir/usr/bin/sketchlinux
install -Dm644 data/$APP_ID.desktop AppDir/usr/share/applications/$APP_ID.desktop
install -Dm644 data/$APP_ID.metainfo.xml AppDir/usr/share/metainfo/$APP_ID.metainfo.xml
install -Dm644 data/icons/$APP_ID.svg AppDir/usr/share/icons/hicolor/scalable/apps/$APP_ID.svg
install -Dm644 data/$APP_ID.mime.xml AppDir/usr/share/mime/packages/$APP_ID.xml

export DEPLOY_GTK_VERSION=4 OUTPUT=SketchLinux-x86_64.AppImage
export PATH="$TOOLS:$PATH" APPIMAGE_EXTRACT_AND_RUN=1
linuxdeploy --appdir AppDir --plugin gtk \
  --desktop-file AppDir/usr/share/applications/$APP_ID.desktop \
  --icon-file AppDir/usr/share/icons/hicolor/scalable/apps/$APP_ID.svg \
  --exclude-library 'libvulkan.so*'
# GTK's media modules play video and sound, which SketchLinux does not use. The GStreamer one
# loads the host's GStreamer, which can need a newer GLib than the bundled one ("undefined
# symbol: g_sort_array" on newer distributions), so they are left out.
rm -rf AppDir/usr/lib/gtk-4.0/*/media
linuxdeploy --appdir AppDir --output appimage --exclude-library 'libvulkan.so*'
echo "Built $OUTPUT"
