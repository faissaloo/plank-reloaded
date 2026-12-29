#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
set -eu
cd "$(dirname "$0")"
if [ "${1:-}" != --built ]; then
    cargo build --release --locked -p violet-thumbnailer
    ./build-kde.sh
fi
bin=$HOME/.local/bin
data=${XDG_DATA_HOME:-$HOME/.local/share}
lib=$HOME/.local/lib/violet
mkdir -p "$bin" "$lib" "$data/kservices5" "$data/thumbnailers"
for program in violet-thumbnailer violet-kde-preview; do
    install -m755 "../target/release/$program" "$bin/$program"
done
install -m755 ../target/release/violetmodels.so "$lib/violetmodels.so"
cat >"$data/kservices5/violetmodels.desktop" <<DESKTOP
[Desktop Entry]
Type=Service
Name=Violet 3D Models
X-KDE-ServiceTypes=ThumbCreator
MimeType=model/gltf-binary;model/stl;model/obj;
CacheThumbnail=true
X-KDE-Library=$lib/violetmodels.so
DESKTOP
cat >"$data/thumbnailers/violet.thumbnailer" <<THUMB
[Thumbnailer Entry]
TryExec=$bin/violet-thumbnailer
Exec="$bin/violet-thumbnailer" %i %o %s
MimeType=application/vnd.microsoft.portable-executable;application/x-msdownload;application/x-dosexec;application/x-ms-ne-executable;application/x-ms-dos-executable;application/x-wine-extension-cpl;model/gltf-binary;model/stl;model/obj;audio/flac;audio/mpeg;audio/mp4;audio/ogg;audio/x-vorbis+ogg;audio/x-opus+ogg;audio/vnd.wave;audio/x-wav;audio/aac;video/mp4;video/quicktime;video/vnd.avi;video/x-msvideo;video/x-ms-wmv;video/x-matroska;video/webm;video/ogg;video/mpeg;inode/directory;

[X-Tumbler Settings]
Priority=5
THUMB
kbuildsycoca5
if ! command -v wrestool >/dev/null; then
    echo 'Install icoutils for the KDE Windows executable plugin.' >&2
fi
