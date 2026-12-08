#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 SketchLinux contributors
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Smoke test of a SketchLinux build without a GPU: the version, then the JSON-RPC host
# (--headless --rpc=stdio) adds a body, saves a .skl document and exports a MuJoCo model, and
# the files must exist. Runs in Git Bash or MSYS2 on Windows, and on Linux.
# Usage: packaging/windows/smoke-test.sh <program> <work folder>
set -euo pipefail
program=$1 work=$2
mkdir -p "$work"
# The program is a Windows program in CI: give it Windows paths when cygpath exists.
native() { if command -v cygpath >/dev/null; then cygpath -m "$1"; else echo "$1"; fi; }
skl=$(native "$work/smoke.skl")
xml=$(native "$work/smoke.xml")

version=$("$program" --version | tr -d '\r')
echo "$version"
[[ $version == sketchlinux\ * ]] || { echo "unexpected --version output"; exit 1; }

replies=$(printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"version"}' \
  '{"jsonrpc":"2.0","id":2,"method":"document.add_box","params":{"size":[20,20,100],"name":"Arm"}}' \
  "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"document.save\",\"params\":{\"path\":\"$skl\"}}" \
  "{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"mjcf.export\",\"params\":{\"path\":\"$xml\"}}" \
  '{"jsonrpc":"2.0","id":5,"method":"rpc.shutdown"}' |
  "$program" --headless --rpc=stdio | tr -d '\r')
echo "$replies"
if grep -q '"error"' <<<"$replies"; then
  echo "the RPC host reported an error"
  exit 1
fi
[ "$(grep -c '"result"' <<<"$replies")" -ge 4 ] || { echo "missing RPC replies"; exit 1; }
for f in "$work/smoke.skl" "$work/smoke.xml" "$work/meshes/mesh1.stl"; do
  [ -s "$f" ] || { echo "missing $f"; exit 1; }
done
echo "smoke test passed: $work"
