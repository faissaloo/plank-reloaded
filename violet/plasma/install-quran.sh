#!/bin/sh
set -eu
cd "$(dirname "$0")"
out=${XDG_DATA_HOME:-"$HOME/.local/share"}
pkg="$out/plasma/plasmoids/org.violet.quran"
tmp=$(mktemp -d)
trap 'rm -r "$tmp"' EXIT
inc=${QT_INCLUDE:-/usr/include/$(gcc -dumpmachine)/qt5}
"${MOC:-moc}" -DVIOLET_QURAN -I"$inc" -I"$inc/QtQml" monitorbridge.cpp -o "$tmp/monitorbridge.moc"
g++ -std=c++17 -shared -fPIC -DVIOLET_QURAN -I"$tmp" -I"$inc" -I"$inc/QtCore" -I"$inc/QtQml" \
    monitorbridge.cpp -o "$tmp/libvioletquran.so" -l:libQt5Qml.so.5 -l:libQt5Core.so.5
/usr/bin/python3 quran-data.py "$tmp/data"
mkdir -p "$pkg"
cp -R quran/. "$pkg/"
cp "$tmp/data/"* "$pkg/contents/code/"
install -m 755 "$tmp/libvioletquran.so" "$pkg/contents/ui/QuranBridge/"
