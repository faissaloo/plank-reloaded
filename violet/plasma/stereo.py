#!/usr/bin/python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Local GStreamer player for Violet Stereo. Activated by the widget over D-Bus."""
import json
import random
import threading
from pathlib import Path
from urllib.parse import urlsplit, unquote

import dbus
import dbus.service as service
from dbus.mainloop.glib import DBusGMainLoop
import gi
import mutagen
import recordings
import artwork
from mutagen.id3 import ID3

gi.require_version("Gst", "1.0")
from gi.repository import GLib, Gst

ROOT = "org.mpris.MediaPlayer2"
PLAYER = ROOT + ".Player"
PROPS = "org.freedesktop.DBus.Properties"
API = "org.violet.Stereo"
PATH = "/org/mpris/MediaPlayer2"
EXTENSIONS = "mp3 ogg oga opus flac wav m4a aac wma aiff alac ape wv".split()
LOOPS = ["None", "Playlist", "Track"]
PRESETS = {
    "Flat": [0]*10,
    "Bass": [5, 5, 3, 1, 0, 0, 0, 0, 0, 0],
    "Rock": [4, 3, 2, -1, -2, 0, 2, 3, 4, 3],
    "Vocal": [-3, -2, -1, 0, 2, 4, 3, 1, 0, -1],
    "Bright": [-2, -1, 0, 0, 0, 1, 2, 3, 4, 4],
}


def scan(folder, include_copies=False, compare=False):
    tracks = []
    covers = {}
    for file in sorted(folder.rglob("*")):
        if file.suffix[1:].lower() not in EXTENSIONS or not file.is_file():
            continue
        title, artist, album = file.stem, "", ""
        duration = 0
        cover = ""
        try:
            audio = mutagen.File(file, easy=True)
            duration = round(audio.info.length * 1000)
            # WAV and AIFF can return native ID3 frames even in easy mode.
            if isinstance(audio.tags, ID3) and "TIT2" in audio.tags:
                title = str(audio.tags["TIT2"]) or title
                artist = str(audio.tags.get("TPE1", ""))
                album = str(audio.tags.get("TALB", ""))
            else:
                title = str(audio.get("title", [title])[0]) or title
                artist = str(audio.get("artist", [""])[0])
                album = str(audio.get("album", [""])[0])
            key = file.parent, album
            if not covers.get(key):
                covers[key] = artwork.cover(file, audio, album)
            cover = covers[key]
        except (OSError, mutagen.MutagenError, ValueError, AttributeError, IndexError):
            pass
        tracks.append(dict(title=title, artist=artist, album=album, duration=duration,
                           format=file.suffix[1:].upper(), path=str(file), cover=cover))
    if compare:
        recordings.index(tracks)
    return tracks if include_copies else recordings.collapse_copies(tracks)


class Stereo(service.Object):
    def __init__(self, bus, sink=None):
        super().__init__(bus, PATH)
        self.config = Path(GLib.get_user_config_dir()) / "violet-stereo.json"
        location = GLib.get_user_special_dir(GLib.UserDirectory.DIRECTORY_MUSIC)
        self.default_folder = location or str(Path.home()/"Music")
        self.prefs = dict(folder=self.default_folder, showCopies=False, shuffle=True,
                          layout="Classic", art=True, spectrum=True, dense=False, remaining=False,
                          repeat="None", volume=65, mute=False, balance=0, eq=True,
                          preset="Flat", gains=PRESETS["Flat"][:])
        try:
            self.prefs.update(json.loads(self.config.read_text()))
        except (OSError, ValueError):
            pass
        self.pipe = Gst.ElementFactory.make("playbin")
        self.pipe.set_property("flags", 2 | 16)  # audio and software volume only
        if sink:
            self.pipe.set_property("audio-sink", sink)
        chain = Gst.parse_bin_from_description(
            "audioconvert ! equalizer-10bands name=eq ! audioconvert ! "
            "audiopanorama method=simple name=pan ! audioconvert ! "
            "spectrum bands=32 threshold=-72 interval=80000000 ! audioconvert", True)
        self.pipe.set_property("audio-filter", chain)
        self.equalizer = chain.get_by_name("eq")
        self.pan = chain.get_by_name("pan")
        self.apply_audio()
        bus = self.pipe.get_bus()
        bus.add_signal_watch()
        bus.connect("message", self.message)
        self.tracks, self.queue, self.history = [], [], []
        self.bag = None
        self.index = -1
        self.status = "Stopped"
        self.pos = self.duration = 0
        self.a = self.b = -1
        self.notice = ""
        self.scanning = False
        self.last_props = {}
        self.rescan(Path(self.prefs["folder"]))
        GLib.timeout_add(250, self.tick)

    def apply_audio(self):
        p = self.prefs
        self.pipe.set_property("volume", p["volume"]/100)
        self.pipe.set_property("mute", p["mute"])
        self.pan.set_property("panorama", p["balance"]/100)
        for i, gain in enumerate(p["gains"]):
            self.equalizer.set_property("band%d" % i, gain if p["eq"] else 0)

    def rescan(self, folder, compare=False):
        if self.scanning:
            return
        self.scanning = True
        show_copies = self.prefs["showCopies"]

        def work():
            try:
                tracks = scan(folder, show_copies, compare)
            except (OSError, ImportError, ValueError):
                tracks = []
            GLib.idle_add(self.loaded, folder, tracks)
        threading.Thread(target=work, daemon=True).start()

    def loaded(self, folder, tracks):
        self.scanning = False
        if not tracks:
            self.notice = "No audio found · choose another folder"
        else:
            old = self.current.get("path")
            ids = {path: i for i, t in enumerate(tracks)
                   for path in [t["path"], *t.get("copies", [])]}
            self.queue = [ids[self.tracks[i]["path"]] for i in self.queue
                          if self.tracks[i]["path"] in ids]
            self.history.clear()
            self.bag = None
            self.tracks = tracks
            self.prefs["folder"] = str(folder)
            if old in ids:
                self.index = ids[old]
            else:
                self.select(random.randrange(len(tracks)) if self.prefs["shuffle"] else 0, False)
            self.notice = ""
            self.save()
        self.emit("library", self.tracks)
        self.publish()

    def save(self):
        self.config.parent.mkdir(exist_ok=True, parents=True)
        tmp = self.config.with_suffix(".tmp")
        tmp.write_text(json.dumps(self.prefs))
        tmp.replace(self.config)

    @property
    def current(self):
        return self.tracks[self.index] if self.index >= 0 else {}

    def select(self, index, play=True):
        self.stop()
        self.index = index
        if self.bag and index in self.bag:
            self.bag.remove(index)
        self.duration = self.current["duration"]
        self.pipe.set_property("uri", Path(self.current["path"]).as_uri())
        if play:
            self.play()

    def play(self):
        if self.current:
            self.notice = ""
            self.status = "Playing"
            self.pipe.set_state(Gst.State.PLAYING)

    def stop(self):
        self.pipe.set_state(Gst.State.NULL)
        self.status = "Stopped"
        self.pos = 0
        self.a = self.b = -1

    def advance(self, automatic=False):
        if not self.current:
            return
        if automatic and self.prefs["repeat"] == "Track":
            return self.select(self.index)
        if self.queue:
            target = self.queue.pop(0)
        elif self.prefs["shuffle"]:
            if self.bag == [] and automatic and self.prefs["repeat"] == "None":
                self.bag = None
                return self.stop()
            if not self.bag:
                if len(self.tracks) == 1 and automatic and self.prefs["repeat"] == "None":
                    return self.stop()
                self.bag = [i for i in range(len(self.tracks)) if i != self.index]
                random.shuffle(self.bag)
            target = self.bag.pop() if self.bag else self.index
        else:
            target = (self.index+1) % len(self.tracks)
            if automatic and not target and self.prefs["repeat"] == "None":
                return self.stop()
        self.history = self.history[-199:] + [self.index]
        self.select(target)

    def seek(self, ms):
        if self.status == "Stopped":
            return
        ms = int(max(0, min(self.duration, ms)))
        if self.pipe.seek_simple(Gst.Format.TIME, Gst.SeekFlags.FLUSH | Gst.SeekFlags.ACCURATE,
                                 ms * Gst.MSECOND):
            self.pos = ms
            self.Seeked(ms*1000)

    def tick(self):
        if self.status == "Playing":
            ok, value = self.pipe.query_position(Gst.Format.TIME)
            if ok:
                self.pos = value // Gst.MSECOND
            if self.b > self.a >= 0 and self.pos >= self.b:
                self.seek(self.a)
            self.emit("position", self.pos)
        return True

    def message(self, bus, msg):
        if msg.type == Gst.MessageType.ELEMENT:
            s = msg.get_structure()
            if s and s.get_name() == "spectrum" and self.status == "Playing":
                try:
                    values = list(s.get_value("magnitude"))
                except TypeError:  # GI without python3-gst-1.0
                    values = map(float, s.to_string().split("{")[1].split("}")[0].split(","))
                self.emit("bands", [round(v+72) for v in values])
            return
        if msg.type == Gst.MessageType.EOS:
            self.advance(True)
        elif msg.type == Gst.MessageType.ERROR:
            self.notice = msg.parse_error()[0].message
            self.stop()
        elif msg.type in (Gst.MessageType.ASYNC_DONE, Gst.MessageType.DURATION_CHANGED):
            ok, value = self.pipe.query_duration(Gst.Format.TIME)
            if not ok or self.duration == value // Gst.MSECOND:
                return
            self.duration = value // Gst.MSECOND
        else:
            return
        self.publish()

    def emit(self, kind, obj):
        self.Update(kind, json.dumps(obj))

    @service.signal(API, signature="ss")
    def Update(self, kind, data):
        pass

    def publish(self):
        self.emit("state", dict(self.prefs, index=self.index, status=self.status, pos=self.pos,
                                duration=self.duration, queue=self.queue, a=self.a, b=self.b,
                                presets=list(PRESETS), notice=self.notice, scanning=self.scanning,
                                hiddenCopies=sum(len(t.get("copies", [])) for t in self.tracks),
                                defaultFolder=self.default_folder))
        props = self.properties(PLAYER)
        changes = {k: v for k, v in props.items() if k != "Position" and self.last_props.get(k) != v}
        if changes:
            self.PropertiesChanged(PLAYER, changes, [])
        self.last_props = props

    @service.method(API, in_signature="ss")
    def Command(self, action, value):
        p = self.prefs
        if action == "sync":
            self.emit("library", self.tracks)
        elif action == "layout" and value in ("Classic", "Compact", "Album"):
            p["layout"] = str(value)
            self.save()
        elif action in ("art", "spectrum", "dense", "remaining"):
            p[action] = not p[action]
            self.save()
        elif action == "folder":
            url = urlsplit(value)
            if url.scheme == "file" and not url.netloc:
                self.rescan(Path(unquote(url.path)))
        elif action == "defaultFolder":
            self.rescan(Path(self.default_folder))
        elif action in ("refresh", "showCopies", "compare") and not self.scanning:
            if action == "showCopies":
                p["showCopies"] = not p["showCopies"]
            self.rescan(Path(p["folder"]), action == "compare")
        elif action in ("mute", "shuffle", "eq"):
            p[action] = not p[action]
            if action == "shuffle":
                self.bag = None
        elif action == "repeat":
            p[action] = value if value in LOOPS else LOOPS[(LOOPS.index(p[action])+1)%3]
        elif action in ("volume", "balance"):
            p[action] = max(0 if action == "volume" else -100, min(100, int(value)))
            if action == "volume":
                p["mute"] = False
        elif action == "preset" and value in PRESETS:
            p.update(preset=str(value), gains=PRESETS[value][:], eq=True)
        elif action == "gain":
            i, gain = map(int, value.split(","))
            if 0 <= i < 10:
                p["gains"][i] = max(-12, min(12, gain))
                p.update(preset="Custom", eq=True)
        elif action == "clear":
            self.queue.clear()
        elif action == "dequeue" and 0 <= int(value) < len(self.queue):
            self.queue.pop(int(value))
        elif self.current:
            if action in ("track", "queue") and 0 <= int(value) < len(self.tracks):
                if action == "queue":
                    self.queue.append(int(value))
                else:
                    self.history = self.history[-199:] + [self.index]
                    self.bag = None
                    self.select(int(value))
            elif action == "next":
                self.advance()
            elif action == "previous":
                self.select(self.history.pop() if self.history else (self.index-1)%len(self.tracks))
            elif action == "stop":
                self.stop()
            elif action in ("toggle", "pause") and self.status == "Playing":
                self.pipe.set_state(Gst.State.PAUSED)
                self.status = "Paused"
            elif action in ("toggle", "play"):
                self.play()
            elif action == "seek":
                self.seek(int(value))
            elif action == "skip":
                self.seek(self.pos+int(value))
            elif action == "loop" and self.status != "Stopped":
                if self.a < 0:
                    self.a = self.pos
                elif self.b >= 0:
                    self.a = self.b = -1
                elif self.pos > self.a+300:
                    self.b = self.pos
                    self.seek(self.a)
                else:
                    self.a = self.pos
        if action in ("mute", "volume", "balance", "eq", "gain", "preset", "repeat", "shuffle"):
            self.apply_audio()
            self.save()
        self.publish()

    def properties(self, interface):
        if interface == ROOT:
            return dict(Identity="Violet Stereo", CanQuit=False, CanRaise=False,
                        HasTrackList=False, SupportedUriSchemes=dbus.Array([], signature="s"),
                        SupportedMimeTypes=dbus.Array([], signature="s"))
        if interface != PLAYER:
            raise dbus.exceptions.DBusException("Unknown interface")
        track = self.current
        metadata = dbus.Dictionary(signature="sv")
        if track:
            metadata.update({"mpris:trackid": dbus.ObjectPath("/violet/track/%d" % self.index),
                             "mpris:length": dbus.Int64(self.duration*1000),
                             "xesam:title": track["title"], "xesam:album": track["album"],
                             "xesam:artist": dbus.Array([track["artist"]], signature="s")})
        return dict(PlaybackStatus=self.status, LoopStatus=self.prefs["repeat"], Rate=1.0,
                    Shuffle=self.prefs["shuffle"], Metadata=metadata,
                    Volume=0.0 if self.prefs["mute"] else self.prefs["volume"]/100,
                    Position=dbus.Int64(self.pos*1000), MinimumRate=1.0, MaximumRate=1.0,
                    CanGoNext=bool(track), CanGoPrevious=bool(track), CanPlay=bool(track),
                    CanPause=bool(track), CanSeek=self.status != "Stopped", CanControl=True)

    @service.method(PROPS, in_signature="s", out_signature="a{sv}")
    def GetAll(self, interface):
        return self.properties(interface)

    @service.method(PROPS, in_signature="ss", out_signature="v")
    def Get(self, interface, prop):
        return self.properties(interface)[prop]

    @service.method(PROPS, in_signature="ssv")
    def Set(self, interface, prop, value):
        if interface != PLAYER:
            raise dbus.exceptions.DBusException("Read-only property")
        if prop == "Volume":
            self.Command("volume", str(round(value*100)))
        elif prop == "LoopStatus" and value in LOOPS:
            self.Command("repeat", value)
        elif prop == "Shuffle":
            if bool(value) != self.prefs["shuffle"]:
                self.Command("shuffle", "")
        else:
            raise dbus.exceptions.DBusException("Unsupported property")

    @service.signal(PROPS, signature="sa{sv}as")
    def PropertiesChanged(self, interface, properties, invalidated):
        pass

    @service.signal(PLAYER, signature="x")
    def Seeked(self, position):
        pass

    @service.method(PLAYER)
    def PlayPause(self):
        self.Command("toggle", "")

    @service.method(PLAYER)
    def Pause(self):
        self.Command("pause", "")

    @service.method(PLAYER)
    def Play(self):
        self.Command("play", "")

    @service.method(PLAYER)
    def Stop(self):
        self.Command("stop", "")

    @service.method(PLAYER)
    def Next(self):
        self.Command("next", "")

    @service.method(PLAYER)
    def Previous(self):
        self.Command("previous", "")

    @service.method(PLAYER, in_signature="x")
    def Seek(self, delta):
        self.Command("seek", str(self.pos + delta//1000))

    @service.method(PLAYER, in_signature="ox")
    def SetPosition(self, track, position):
        if track == self.properties(PLAYER)["Metadata"].get("mpris:trackid"):
            self.Command("seek", str(position//1000))


if __name__ == "__main__":
    DBusGMainLoop(set_as_default=True)
    Gst.init(None)
    bus = dbus.SessionBus()
    name = service.BusName(ROOT+".VioletStereo", bus, do_not_queue=True)
    player = Stereo(bus)
    GLib.MainLoop().run()
