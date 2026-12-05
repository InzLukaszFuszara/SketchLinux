#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Window smoke test (M0 exit criterion): starts SketchLinux on a virtual X display in the given
# language, checks that a window titled "SketchLinux" appears and keeps running, saves a screenshot.
# Usage: packaging/smoke-test.sh <language> <screenshot.png> <command…>
set -euo pipefail
lang=$1 shot=$2
shift 2
display=:97
Xvfb "$display" -screen 0 1400x940x24 >/dev/null 2>&1 &
xvfb=$!
trap 'kill $xvfb 2>/dev/null || true; kill ${app:-0} 2>/dev/null || true' EXIT
sleep 2
DISPLAY=$display GDK_BACKEND=x11 LANGUAGE=$lang "$@" >"${shot%.png}.log" 2>&1 &
app=$!
for _ in $(seq 1 60); do
  if DISPLAY=$display xdotool search --name '^SketchLinux$' >/dev/null 2>&1; then
    sleep 5 # let the first frame render
    kill -0 "$app" || { echo "SketchLinux exited"; cat "${shot%.png}.log"; exit 1; }
    DISPLAY=$display import -window root "$shot"
    echo "window 'SketchLinux' is open ($lang); screenshot: $shot"
    exit 0
  fi
  sleep 1
done
echo "no window titled 'SketchLinux' within 60 s"
cat "${shot%.png}.log"
exit 1
