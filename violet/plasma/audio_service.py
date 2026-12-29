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


def ports(sink):
    return sink.get("ports") or [dict(name="", description=sink["description"], type="")]


def endpoint(sink, port=None):
    if not sink:
        return ""
    return json.dumps([sink["name"], (sink.get("active_port") or "") if port is None else port], separators=(",", ":"))


def outputs(devices):
    for sink in devices:
        for port in ports(sink):
            title = port["description"] if len(ports(sink)) > 1 else sink["description"]
            yield dict(id=endpoint(sink, port["name"]), name=sink["name"], port=port["name"],
                       label=title.removeprefix("LE_"), kind=port["type"],
                       available=port.get("availability") != "not available",
                       bluetooth=bool(address(sink)))


def inputs():
    return [dict(id=s["name"], label=s["description"]) for s in
            json.loads(pulse("-f", "json", "list", "sources"))
            if s["properties"].get("device.class") != "monitor" and not s["name"].endswith(".monitor")]


def configure():
    current = pulse("get-default-sink")
    devices = sinks()
    phones = next((s for s in devices if s["name"] == current and address(s)), {})
    fallback = next((o for o in outputs(devices) if o["kind"] == "Speaker"), {})
    CONFIG.parent.mkdir(parents=True, exist_ok=True)
    CONFIG.write_text(json.dumps(dict(address=address(phones) if phones else "",
                                     speaker=fallback.get("name", ""),
                                     label=phones.get("description", "Bluetooth").removeprefix("LE_"))))


def pause_media(bus):
    for player in bus.list_names():
        if player.startswith("org.mpris.MediaPlayer2."):
            obj = bus.get_object(player, "/org/mpris/MediaPlayer2", introspect=False)
            dbus.Interface(obj, "org.mpris.MediaPlayer2.Player").Pause(
                reply_handler=lambda: None, error_handler=lambda _: None)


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
        self.session = session
        self.paired = {}
        self.options = []
        self.sources = []
        self.config = json.loads(CONFIG.read_text())
        self.config.setdefault("wired", "auto")
        self.config.setdefault("policy", "quiet")
        self.config.setdefault("return", True)
        self.config.setdefault("fallback", "")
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
            if any(word in line for word in ("on sink #", "on source #", "on server", "on card #")):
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
        self.paired = {}
        status = False, None
        try:
            obj = self.system.get_object("org.bluez", "/", introspect=False)
            objects = dbus.Interface(obj, "org.freedesktop.DBus.ObjectManager").GetManagedObjects()
            for path, interfaces in objects.items():
                dev = interfaces.get(DEVICE, {})
                if dev.get("Paired") and (dev.get("Icon") in ("audio-headphones", "audio-headset", "audio-card")
                        or any(uuid.startswith("0000110b") for uuid in dev.get("UUIDs", []))):
                    self.paired[str(dev["Address"])] = str(dev.get("Alias", dev["Address"])).removeprefix("LE_")
                if dev.get("Address") and dev["Address"] == self.config["address"]:
                    self.device = path
                    status = bool(dev.get("Connected")), interfaces.get("org.bluez.Battery1", {}).get("Percentage")
        except dbus.DBusException:
            pass
        return status

    def routes(self):
        devices = sinks()
        active = pulse("get-default-sink")
        self.options = list(outputs(devices))
        current = next((s for s in devices if s["name"] == active), None)
        fallback = self.config["fallback"]
        sp = next((s for s in devices if (endpoint(s) == fallback if fallback else
                   s["name"] == self.config["speaker"] and speaker(s))), None)
        bt = next((s for s in devices if address(s) and address(s) == self.config["address"]), None)
        return current, sp, bt

    def wired(self, current):
        if not current or address(current):
            return False
        choice = self.config["wired"]
        if choice == "auto":
            return any(p["name"] == current.get("active_port") and p["type"] in ("Headphones", "Headset")
                       for p in ports(current))
        return choice == endpoint(current)

    def guard(self, sink):
        if self.config["policy"] != "system":
            silence(sink)

    def select(self, target, sp):
        self.guard(sp)
        pulse("set-default-sink", target["name"])
        self.schedule()

    def route_to(self, key):
        choice = next((o for o in self.options if o["id"] == key and o["available"]), None)
        if not choice:
            raise RuntimeError("Output is unavailable")
        sink = next(s for s in sinks() if s["name"] == choice["name"])
        if choice["port"] and endpoint(sink) != key:
            # Speaker and wired jack can share a single sound card and sink.
            if choice["kind"] == "Headphones" and speaker(sink):
                self.guard(sink)
            pulse("set-sink-port", choice["name"], choice["port"])
            sink = next(s for s in sinks() if s["name"] == choice["name"])
        if key == self.fallback_key() and not self.wired(sink):
            self.guard(sink)
        pulse("set-default-sink", choice["name"])
        self.schedule()

    def fallback_key(self):
        return self.config["fallback"] or next((o["id"] for o in self.options
                if o["name"] == self.config["speaker"] and o["kind"] == "Speaker"), "")

    def preference(self, action, value):
        if action == "address" and value in self.paired:
            self.config["label"] = self.paired[value]
            self.return_to_bt = False
        elif action == "policy" and value in ("quiet", "pause", "system"):
            pass
        elif action == "return":
            value = value == "true"
        elif action == "wired" and value in ("auto", "off"):
            pass
        elif action in ("wired", "fallback"):
            choice = next((o for o in self.options if o["id"] == value and not o["bluetooth"]), None)
            if not choice or (action == "wired" and value == self.fallback_key()) or (
                    action == "fallback" and (choice["kind"] in ("Headphones", "Headset") or value == self.config["wired"])):
                raise RuntimeError("Choose separate headphone and fallback outputs")
        else:
            raise RuntimeError("Unknown setting")
        self.config[action] = value
        tmp = CONFIG.with_suffix(".tmp")
        tmp.write_text(json.dumps(self.config))
        tmp.replace(CONFIG)
        self.previous = ""

    def refresh(self):
        self.timer = 0
        try:
            self.reconcile()
        except (subprocess.SubprocessError, RuntimeError, ValueError, OSError, StopIteration) as exc:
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
        elif self.wired(current):
            route = "wired"
        elif current and current is sp:
            route = "speakers"
        is_headset = route in ("phones", "wired")
        if is_headset:
            if sp and sp is not current:
                self.guard(sp)
        elif self.previous in ("phones", "wired") and current:
            # Covers loss of power, unplug, and output changes outside the widget.
            self.guard(current)
            if self.config["policy"] == "pause":
                pause_media(self.session)
            if self.previous == "phones" and bt:
                self.return_to_bt = False
            wired_lost = self.previous == "wired" and not any(
                o["id"] == self.previous_output and o["available"] for o in self.options)
            if sp and current is not sp and (wired_lost or (self.previous == "phones" and not bt)):
                self.select(sp, sp)
            self.schedule()
        if bt and (self.pending == "connect" or
                   (self.config["return"] and self.return_to_bt and not self.had_bt and route == "speakers")):
            if route != "phones":
                self.select(bt, sp)
            self.finish()
        if current:
            self.previous = route
            self.previous_output = endpoint(current)
        self.had_bt = bool(bt)
        connected, battery = self.bluetooth()
        if self.pending == "disconnect" and not connected and not bt:
            self.finish()
        self.sources = inputs()
        fallback = self.fallback_key()
        choices = [o for o in self.options if o["available"]]
        data = dict(route=route, speakers=any(o["id"] == fallback for o in choices),
                    outputs=self.options, sources=self.sources, source=pulse("get-default-source"),
                    output=endpoint(current), fallback=fallback, policy=self.config["policy"],
                    wired=self.config["wired"], autoReturn=self.config["return"],
                    address=self.config["address"], paired=[dict(id=k, label=v) for k,v in self.paired.items()], connected=connected, ready=bool(bt),
                    name=self.config["label"], battery=battery, pending=self.pending,
                    error=self.error, codec=bt["properties"].get("api.bluez5.codec", "") if bt else "",
                    current=current["description"] if current else "No output",
                    volume=round(volume(current)*100/65536) if current else 0,
                    muted=bool(current and current["mute"]), sink=endpoint(current))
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
                if action in ("address", "policy", "wired", "fallback", "return"):
                    self.preference(action, str(value))
                elif action == "source" and any(v["id"] == value for v in self.sources):
                    pulse("set-default-source", str(value))
                elif action == "output":
                    if current and endpoint(current) != value:
                        self.route_to(value)
                elif action == "phones":
                    if bt:
                        self.select(bt, sp)
                    else:
                        self.link(True)
                elif action in ("speakers", "disconnect"):
                    if current and current is not sp and (current is bt or action == "speakers"):
                        self.route_to(self.fallback_key())
                    self.return_to_bt = False
                    if action == "disconnect":
                        self.link(False)
                elif action in ("volume", "mute") and current:
                    # Ignore input from a slider belonging to the old output.
                    token, level = value.rsplit("|", 1)
                    if token == endpoint(current):
                        target = current["name"]
                        if action == "volume":
                            pulse("set-sink-volume", target, str(max(0, min(100, int(level))))+"%")
                        else:
                            pulse("set-sink-mute", target, "toggle")
        except (RuntimeError, subprocess.SubprocessError, ValueError, OSError, dbus.DBusException, StopIteration) as exc:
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
