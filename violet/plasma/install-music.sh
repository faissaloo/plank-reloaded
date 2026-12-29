#!/bin/sh
set -eu
cd "$(dirname "$0")"
out=${XDG_DATA_HOME:-"$HOME/.local/share"}
pkg="$out/plasma/plasmoids/org.violet.music"
tmp=$(mktemp -d)
trap 'rm -r "$tmp"' EXIT
inc=${QT_INCLUDE:-/usr/include/$(gcc -dumpmachine)/qt5}
"${MOC:-moc}" -I"$inc" -I"$inc/QtQml" bridge.cpp -o "$tmp/bridge.moc"
g++ -std=c++17 -shared -fPIC -I"$tmp" -I"$inc" -I"$inc/QtCore" -I"$inc/QtDBus" -I"$inc/QtQml" \
    bridge.cpp -o "$tmp/libvioletbridge.so" -l:libQt5Qml.so.5 -l:libQt5DBus.so.5 -l:libQt5Core.so.5
mkdir -p "$pkg" "$out/dbus-1/services"
cp -R music/. "$pkg/"
install -m 755 "$tmp/libvioletbridge.so" "$pkg/contents/ui/Bridge/"
install -m 644 recordings.py artwork.py "$pkg/"
install -m 755 stereo.py "$pkg/"
cat >"$out/dbus-1/services/org.mpris.MediaPlayer2.VioletStereo.service" <<SERVICE
[D-BUS Service]
Name=org.mpris.MediaPlayer2.VioletStereo
Exec=/usr/bin/python3 "$pkg/stereo.py"
SERVICE
