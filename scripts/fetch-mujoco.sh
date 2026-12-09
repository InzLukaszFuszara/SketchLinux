#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Downloads the official MuJoCo release (Apache-2.0, google-deepmind/mujoco) that the physics
# tests load exported models into, checks its SHA-256 and unpacks it to target/mujoco. Cargo
# finds the library there through .cargo/config.toml. Run it once before `cargo test`.
set -euo pipefail

VERSION=3.17.0
SHA256=b3246fc698ca27e05ce36047fe2b6866fe23c9e95a26b3a84dd48f011b85e3e4
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DEST="$ROOT/target/mujoco"
LIB="$DEST/mujoco-$VERSION/lib/libmujoco.so"

if [ -f "$LIB" ]; then
  echo "MuJoCo $VERSION is in $DEST"
  exit 0
fi
case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) ARCHIVE="mujoco-$VERSION-linux-x86_64.tar.gz" ;;
  Linux-aarch64) ARCHIVE="mujoco-$VERSION-linux-aarch64.tar.gz"; SHA256="" ;;
  *) echo "no MuJoCo $VERSION download for $(uname -s) $(uname -m)" >&2; exit 1 ;;
esac
URL="https://github.com/google-deepmind/mujoco/releases/download/$VERSION/$ARCHIVE"
mkdir -p "$DEST"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
curl -fsSL --retry 4 -o "$TMP/$ARCHIVE" "$URL"
if [ -z "$SHA256" ]; then
  # Only the x86-64 checksum is pinned here; others are checked against the published one.
  SHA256="$(curl -fsSL --retry 4 "$URL.sha256" | cut -d' ' -f1)"
fi
echo "$SHA256  $TMP/$ARCHIVE" | sha256sum -c --quiet
tar -xzf "$TMP/$ARCHIVE" -C "$DEST"
echo "MuJoCo $VERSION unpacked to $DEST"
