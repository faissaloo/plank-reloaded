#!/bin/sh
set -eu
cd "$(dirname "$0")"
out=${XDG_DATA_HOME:-"$HOME/.local/share"}
cfg=${XDG_CONFIG_HOME:-"$HOME/.config"}
pkg="$out/plasma/plasmoids/org.violet.audio"
tmp=$(mktemp -d)
trap 'rm -r "$tmp"' EXIT
inc=${QT_INCLUDE:-/usr/include/$(gcc -dumpmachine)/qt5}
"${MOC:-moc}" -DVIOLET_AUDIO -I"$inc" -I"$inc/QtQml" bridge.cpp -o "$tmp/bridge.moc"
g++ -std=c++17 -DVIOLET_AUDIO -shared -fPIC -I"$tmp" -I"$inc" -I"$inc/QtCore" -I"$inc/QtDBus" -I"$inc/QtQml" \
    bridge.cpp -o "$tmp/libvioletaudio.so" -l:libQt5Qml.so.5 -l:libQt5DBus.so.5 -l:libQt5Core.so.5
mkdir -p "$pkg" "$cfg/systemd/user"
cp -R audio/. "$pkg/"
install -m 755 "$tmp/libvioletaudio.so" "$pkg/contents/ui/AudioBridge/"
install -m 755 audio_service.py "$pkg/"
if [ ! -f "$cfg/violet-audio.json" ]; then
    /usr/bin/python3 audio_service.py --configure
fi
cat >"$cfg/systemd/user/violet-audio.service" <<SERVICE
[Unit]
Description=Violet Bluetooth status and quiet speaker switching
After=pipewire-pulse.service wireplumber.service
PartOf=graphical-session.target

[Service]
Type=dbus
BusName=org.violet.Audio
ExecStart=/usr/bin/python3 "$pkg/audio_service.py"
Restart=on-failure
RestartSec=2

[Install]
WantedBy=graphical-session.target
SERVICE
systemctl --user daemon-reload
systemctl --user enable violet-audio.service
systemctl --user restart violet-audio.service
