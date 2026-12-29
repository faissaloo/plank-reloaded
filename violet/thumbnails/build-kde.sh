#!/bin/sh
set -eu
cd "$(dirname "$0")"
qt=${QT_INCLUDE:-/usr/include/$(gcc -dumpmachine)/qt5}
kf=${KF_INCLUDE:-/usr/include/KF5}
out=../target/release
mkdir -p "$out"
set -- -std=c++17 -fPIC -I"$qt" -I"$qt/QtCore" -I"$qt/QtGui" -I"$kf" -I"$kf/KIOGui" -I"$kf/KCoreAddons" -I"$kf/KIOWidgets"
g++ "$@" kde-preview.cpp -o "$out/violet-kde-preview" -l:libKF5KIOGui.so.5 -l:libKF5CoreAddons.so.5 -l:libQt5Gui.so.5 -l:libQt5Core.so.5
tmp=$(mktemp -d)
trap 'rm -r "$tmp"' EXIT
"${MOC:-moc}" -I"$qt" -I"$qt/QtCore" -I"$kf/KCoreAddons" -I"$kf/KIOGui" kde-model.cpp -o "$tmp/kde-model.moc"
g++ "$@" -I"$tmp" -shared kde-model.cpp -o "$out/violetmodels.so" -l:libKF5KIOGui.so.5 -l:libKF5CoreAddons.so.5 -l:libQt5Gui.so.5 -l:libQt5Core.so.5
