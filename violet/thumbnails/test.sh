#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Exercise the release binaries using only temporary, local test files.
set -eu
cd "$(dirname "$0")"
tmp=$(mktemp -d)
trap 'rm -r "$tmp"' EXIT
bin=../target/release/violet-thumbnailer
render() {
    "$bin" "$1" "$tmp/out.png" 128
    test "$(identify -format '%wx%h' "$tmp/out.png")" = 128x128
    test "$(identify -format '%k' "$tmp/out.png")" -gt 1
}
render "$PWD/../live-icons/examples/case.glb"
cat >"$tmp/test.obj" <<'OBJ'
v 0 0 0
v 1 0 0
v 1 1 0
v 0 1 0
f -4 -3 -2 -1
OBJ
render "$tmp/test.obj"
printf 'f 0 1 9\n' >>"$tmp/test.obj"
if "$bin" "$tmp/test.obj" "$tmp/bad.png" 128 2>/dev/null; then exit 1; fi
cat >"$tmp/triangle.stl" <<'STL'
solid example
facet normal 0 0 1
outer loop
vertex 0 0 0
vertex 1 0 0
vertex 0 1 0
endloop
endfacet
endsolid
STL
render "$tmp/triangle.stl"
cp "$tmp/out.png" "$tmp/ascii.png"
# Binary STL headers can also begin with the word solid.
/usr/bin/python3 - "$tmp/triangle.STL" <<'PYTHON'
import struct, sys
with open(sys.argv[1], 'wb') as out:
    out.write(struct.pack('<80sI12fH', b'solid binary', 1, 0,0,1, 0,0,0, 1,0,0, 0,1,0, 0))
PYTHON
render "$tmp/triangle.STL"
cmp "$tmp/ascii.png" "$tmp/out.png"
mkdir "$tmp/Photos"
convert -size 320x320 gradient:purple-orange "$tmp/Photos/cover.png"
render "$tmp/Photos"
ffmpeg -loglevel error -f lavfi -i anullsrc -i "$tmp/Photos/cover.png" -map 0:a -map 1:v \
    -t 1 -c:v png -disposition:v attached_pic -metadata:s:v comment="Cover (front)" "$tmp/Album.flac"
render "$tmp/Album.flac"
ffmpeg -loglevel error -f lavfi -i anullsrc -t 1 "$tmp/No art.wav"
render "$tmp/No art.wav"
ffmpeg -loglevel error -f lavfi -i testsrc2=size=640x360:rate=5 -t 3 -threads 2 "$tmp/Clip.mp4"
render "$tmp/Clip.mp4"
if [ -n "${1:-}" ]; then
    cp "$1" "$tmp/Example ' &.EXE"
    render "$tmp/Example ' &.EXE"
    ../target/release/violet-kde-preview "$tmp/Example ' &.EXE" 128 windowsexethumbnail >"$tmp/native.png"
    compare -metric AE "$tmp/native.png" "$tmp/out.png" null: 2>"$tmp/diff" || { cat "$tmp/diff"; exit 1; }
fi
printf 'No icon\n' >"$tmp/empty.exe"
if "$bin" "$tmp/empty.exe" "$tmp/bad.png" 128 2>/dev/null; then exit 1; fi
echo 'Thumbnail tests passed'
