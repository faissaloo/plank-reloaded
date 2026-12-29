#!/usr/bin/python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Watch the selected Bluetooth output and pre-silence the laptop speakers."""
import json
import os
import subprocess
import sys
from pathlib import Path

import dbus
import dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

API = "org.violet.Audio"
CONFIG = Path(GLib.get_user_config_dir()) / "violet-audio.json"
DEVICE = "org.bluez.Device1"


def pulse(*args):
    return subprocess.run(["pactl", *args], check=True, capture_output=True,
                          text=True, timeout=4, env=dict(os.environ, LC_ALL="C.UTF-8")).stdout.strip()


def sinks():
    return json.loads(pulse("-f", "json", "list", "sinks"))


def speaker(sink):
    return sink["properties"].get("device.api") == "alsa" and any(
        port["type"] == "Speaker" and sink["active_port"] == port["name"]
        for port in sink.get("ports", []))


def address(sink):
    return sink["properties"].get("api.bluez5.address")


def configure():
    current = pulse("get-default-sink")
    outputs = sinks()
    headphones = next(s for s in outputs if s["name"] == current and address(s))
    speakers = next(s for s in outputs if speaker(s))
    CONFIG.parent.mkdir(parents=True, exist_ok=True)
    CONFIG.write_text(json.dumps(dict(address=address(headphones), speaker=speakers["name"],
                                     label=headphones["description"].removeprefix("LE_"))))


def volume(sink):
    return max((channel["value"] for channel in sink["volume"].values()), default=0)


def silence(sink):
    if sink and volume(sink):
        pulse("set-sink-volume", sink["name"], "0%")
        if any(s["name"] == sink["name"] and volume(s) for s in sinks()):
            raise RuntimeError("Speaker volume could not be verified")


class Audio(dbus.service.Object):
    def __init__(self, session, system):
        super().__init__(session, "/org/violet/Audio")
        self.system = system
        self.config = json.loads(CONFIG.read_text())
        self.timer = self.deadline = 0
        self.pending = self.error = ""
        self.device = None
        self.previous = ""
        self.had_bt = False
        self.return_to_bt = False
        self.last_json = ""
        self.process = subprocess.Popen(["pactl", "subscribe"], stdout=subprocess.PIPE,
                                        env=dict(os.environ, LC_ALL="C"), bufsize=0)
        self.channel = GLib.IOChannel.unix_new(self.process.stdout.fileno())
        self.channel.set_encoding(None)
        self.channel.set_flags(GLib.IOFlags.NONBLOCK)
        GLib.io_add_watch(self.channel, GLib.PRIORITY_DEFAULT, GLib.IO_IN | GLib.IO_HUP,
                          self.events)
        system.add_signal_receiver(self.bluez_change, signal_name="PropertiesChanged",
                                   dbus_interface="org.freedesktop.DBus.Properties",
                                   bus_name="org.bluez", path_keyword="path")
        for signal in ("InterfacesAdded", "InterfacesRemoved"):
            system.add_signal_receiver(self.schedule, signal_name=signal, bus_name="org.bluez")
        self.refresh()

    def events(self, channel, condition):
        if condition & GLib.IO_HUP:
            # Let the user service restart the subscription after a PipeWire restart.
            os._exit(1)
        while True:
            status, line, *_ = channel.read_line()
            if status != GLib.IOStatus.NORMAL:
                break
            if any(word in line for word in ("on sink #", "on server", "on card #")):
                self.schedule()
        return True

    def bluez_change(self, interface, changes, invalid, path):
        if path == self.device or interface == "org.bluez.Adapter1":
            self.schedule()

    def schedule(self, *_):
        if not self.timer:
            self.timer = GLib.timeout_add(60, self.refresh)

    def bluetooth(self):
        self.device = None
        try:
            obj = self.system.get_object("org.bluez", "/", introspect=False)
            objects = dbus.Interface(obj, "org.freedesktop.DBus.ObjectManager").GetManagedObjects()
            for path, interfaces in objects.items():
                dev = interfaces.get(DEVICE, {})
                if dev.get("Address") == self.config["address"]:
                    self.device = path
                    return bool(dev.get("Connected")), interfaces.get("org.bluez.Battery1", {}).get("Percentage")
        except dbus.DBusException:
            pass
        return False, None

    def routes(self):
        outputs = sinks()
        active = pulse("get-default-sink")
        current = next((s for s in outputs if s["name"] == active), None)
        sp = next((s for s in outputs if s["name"] == self.config["speaker"] and speaker(s)), None)
        bt = next((s for s in outputs if address(s) == self.config["address"]), None)
        return current, sp, bt

    def select(self, target, sp):
        silence(sp)
        pulse("set-default-sink", target["name"])
        self.schedule()

    def refresh(self):
        self.timer = 0
        try:
            self.reconcile()
        except (subprocess.SubprocessError, RuntimeError, ValueError, OSError) as exc:
            self.error = str(exc)
            self.Update("state", json.dumps(dict(error=self.error)))
            if not self.timer:
                self.timer = GLib.timeout_add(1500, self.refresh)
        return False

    def reconcile(self):
        current, sp, bt = self.routes()
        route = "other"
        if current and current is bt:
            route = "phones"
            self.return_to_bt = True
            silence(sp)
        elif current and current is sp:
            route = "speakers"
            if self.previous == "phones":
                silence(sp)
                self.schedule()
            if bt and self.previous == "phones":
                self.return_to_bt = False
        if bt and (self.pending == "connect" or
                   (self.return_to_bt and not self.had_bt and route == "speakers")):
            if route != "phones":
                self.select(bt, sp)
            self.finish()
        self.previous = route
        self.had_bt = bool(bt)
        connected, battery = self.bluetooth()
        if self.pending == "disconnect" and not connected and not bt:
            self.finish()
        data = dict(route=route, speakers=bool(sp), connected=connected, ready=bool(bt),
                    name=self.config["label"], battery=battery, pending=self.pending,
                    error=self.error, codec=bt["properties"].get("api.bluez5.codec", "") if bt else "",
                    current=current["description"] if current else "No output",
                    volume=round(volume(current)*100/65536) if current else 0,
                    muted=bool(current and current["mute"]), sink=current["name"] if current else "")
        encoded = json.dumps(data)
        if encoded != self.last_json:
            self.Update("state", encoded)
            self.last_json = encoded

    def finish(self, error=""):
        if self.deadline:
            GLib.source_remove(self.deadline)
        self.deadline = 0
        self.pending = ""
        self.error = str(error)
        self.schedule()

    def timeout(self):
        self.deadline = 0
        self.finish("Bluetooth timed out · check headphone power")
        return False

    def link(self, connect):
        if not self.device:
            raise RuntimeError("Check Bluetooth power and pairing")
        self.pending = "connect" if connect else "disconnect"
        self.deadline = GLib.timeout_add_seconds(20, self.timeout)
        obj = self.system.get_object("org.bluez", self.device, introspect=False)
        action = dbus.Interface(obj, DEVICE).Connect if connect else dbus.Interface(obj, DEVICE).Disconnect
        action(reply_handler=self.schedule, error_handler=lambda e: self.finish(e.get_dbus_message()))

    @dbus.service.signal(API, signature="ss")
    def Update(self, kind, data):
        pass

    @dbus.service.method(API, in_signature="ss")
    def Command(self, action, value):
        self.error = ""
        try:
            current, sp, bt = self.routes()
            if action == "sync":
                self.last_json = ""
            elif not self.pending:
                if action == "phones":
                    if bt:
                        self.select(bt, sp)
                    else:
                        self.link(True)
                elif action in ("speakers", "disconnect"):
                    if not sp:
                        raise RuntimeError("Built-in speakers unavailable")
                    if current is not sp and (current is bt or action == "speakers"):
                        self.select(sp, sp)
                    self.return_to_bt = False
                    if action == "disconnect":
                        self.link(False)
                elif action in ("volume", "mute") and current:
                    # Ignore input from a slider belonging to the old output.
                    target, level = value.split("|", 1)
                    if target == current["name"]:
                        if action == "volume":
                            pulse("set-sink-volume", target, str(max(0, min(100, int(level))))+"%")
                        else:
                            pulse("set-sink-mute", target, "toggle")
        except (RuntimeError, subprocess.SubprocessError, ValueError, OSError, dbus.DBusException) as exc:
            self.finish(str(exc))
        self.schedule()


if __name__ == "__main__":
    if "--configure" in sys.argv:
        configure()
    else:
        DBusGMainLoop(set_as_default=True)
        bus = dbus.SessionBus()
        name = dbus.service.BusName(API, bus, do_not_queue=True)
        service = Audio(bus, dbus.SystemBus())
        GLib.MainLoop().run()
