# Run with dbus-run-session -- /usr/bin/python3 test-stereo.py
import os
import tempfile
import time
import wave
from pathlib import Path

with tempfile.TemporaryDirectory() as temp:
    os.environ["XDG_CONFIG_HOME"] = temp
    from stereo import Stereo, Gst, GLib, dbus, DBusGMainLoop, PLAYER, PRESETS
    import json
    DBusGMainLoop(set_as_default=True)
    Gst.init(None)
    for name in ["one", "two", "three"]:
        with wave.open(str(Path(temp)/(name+".wav")), "wb") as audio:
            audio.setparams((2, 2, 44100, 0, "NONE", ""))
            audio.writeframes(bytes(44100*4*6))
    from mutagen.wave import WAVE
    from mutagen.id3 import TIT2, TPE1, TALB
    tagged = WAVE(Path(temp, "one.wav"))
    tagged.add_tags()
    tagged.tags.add(TIT2(encoding=3, text="First track"))
    tagged.tags.add(TPE1(encoding=3, text="Test artist"))
    tagged.tags.add(TALB(encoding=3, text="Test album"))
    tagged.save()
    Path(temp, "violet-stereo.json").write_text(json.dumps(dict(folder=temp)))
    sink = Gst.ElementFactory.make("fakesink")
    sink.set_property("sync", True)
    player = Stereo(dbus.SessionBus(), sink)
    updates = {}
    player.emit = lambda kind, obj: updates.update({kind: obj})

    def wait(check):
        start = time.monotonic()
        while not check():
            GLib.MainContext.default().iteration(False)
            time.sleep(.002)
            assert time.monotonic()-start < 5, (player.status, player.notice, player.pos)

    wait(lambda: not player.scanning)
    assert len(player.tracks) == 3 and player.status == "Stopped"
    assert player.current and player.tracks[0]["title"] == "First track"
    assert player.tracks[0]["artist"] == "Test artist"
    assert player.tracks[0]["album"] == "Test album"
    assert player.tracks[1]["title"] == "three"
    player.Command("track", "0")
    wait(lambda: player.pos > 300 and "bands" in updates)
    assert len(updates["bands"]) == 32
    player.Pause()
    assert player.status == "Paused"
    player.Command("preset", "Rock")
    assert player.equalizer.get_property("band0") == PRESETS["Rock"][0]
    player.Command("gain", "4,-6")
    assert player.equalizer.get_property("band4") == -6
    player.Command("balance", "50")
    assert player.pan.get_property("panorama") == .5
    player.Set(PLAYER, "Volume", .37)
    assert player.Get(PLAYER,"Volume") == .37
    player.PlayPause()
    player.Seek(1000000)
    wait(lambda: player.pos > 1200)
    player.Command("loop", "")
    wait(lambda: player.pos > player.a+450)
    player.Command("loop", "")
    assert player.b > player.a and player.pos == player.a
    player.Command("queue", "2")
    player.Next()
    assert player.index == 2 and not player.queue
    player.Previous()
    assert player.index == 0
    player.Set(PLAYER, "Shuffle", False)
    player.Next()
    assert player.index == 1
    player.Set(PLAYER, "LoopStatus", "Track")
    player.advance(True)
    assert player.index == 1
    player.Stop()
    assert player.status == "Stopped"
    print("Silent playback, spectrum, EQ, transport, loop, queue and MPRIS passed")
    player.Set(PLAYER, "Shuffle", True)
    player.Set(PLAYER, "LoopStatus", "None")
    player.Play()
    seen = {player.index}
    for _ in range(len(player.tracks)-1):
        player.advance(True)
        seen.add(player.index)
    assert len(seen) == len(player.tracks)
    player.advance(True)
    assert player.status == "Stopped"
    print("Shuffle exhausts the library with repeat disabled")
