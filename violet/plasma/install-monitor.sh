#!/bin/sh
set -eu
cd "$(dirname "$0")"
out=${XDG_DATA_HOME:-"$HOME/.local/share"}
pkg="$out/plasma/plasmoids/org.violet.monitor"
tmp=$(mktemp -d)
trap 'rm -r "$tmp"' EXIT
inc=${QT_INCLUDE:-/usr/include/$(gcc -dumpmachine)/qt5}
"${MOC:-moc}" -I"$inc" -I"$inc/QtQml" monitorbridge.cpp -o "$tmp/monitorbridge.moc"
g++ -std=c++17 -shared -fPIC -I"$tmp" -I"$inc" -I"$inc/QtCore" -I"$inc/QtQml" \
    monitorbridge.cpp -o "$tmp/libvioletmonitor.so" -l:libQt5Qml.so.5 -l:libQt5Core.so.5
mkdir -p "$pkg"
cp -R monitor/. "$pkg/"
install -m 755 "$tmp/libvioletmonitor.so" "$pkg/contents/ui/MonitorBridge/"
