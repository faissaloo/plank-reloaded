"""Exercise audio policy without touching system devices."""
import unittest
from unittest.mock import Mock, patch

import audio_service as audio


class Policy(unittest.TestCase):
    def setUp(self):
        self.sp = dict(name="internal", volume={"left": {"value": 32000}},
                       description="Built-in", mute=False, properties={"device.api": "alsa"},
                       ports=[dict(name="sp", type="Speaker")], active_port="sp")
        self.bt = dict(name="wireless", volume={"left": {"value": 32510}},
                       description="Test", mute=False, properties={"api.bluez5.address": "test"})
        self.player = object.__new__(audio.Audio)
        self.player.config = dict(label="Test", wired="auto", policy="quiet", address="test",
                                  speaker="internal", fallback="", **{"return": True})
        self.player.previous = self.player.pending = self.player.error = ""
        self.player.had_bt = self.player.return_to_bt = False
        self.player.options = list(audio.outputs([self.sp, self.bt]))
        self.player.paired = {}
        self.player.last_json = ""
        for field in ("session","routes","schedule","Update","select","finish","bluetooth"):
            setattr(self.player, field, Mock())
        for name, result in [("inputs", []), ("pulse", "mic")]:
            mock = patch("audio_service."+name, return_value=result)
            mock.start()
            self.addCleanup(mock.stop)
        self.player.bluetooth.return_value = (True, 40)

    def test_guard_only_on_speaker_port(self):
        self.assertTrue(audio.speaker(self.sp))
        self.sp["active_port"] = "headphone"
        self.assertFalse(audio.speaker(self.sp))

    @patch("audio_service.silence")
    def test_fallback_and_manual_volume(self, silence):
        self.player.routes.return_value = (self.bt, self.sp, self.bt)
        audio.Audio.reconcile(self.player)
        silence.assert_called_once_with(self.sp)
        self.player.routes.return_value = (self.sp, self.sp, None)
        audio.Audio.reconcile(self.player)
        self.assertEqual(silence.call_count, 2)
        audio.Audio.reconcile(self.player)
        self.assertEqual(silence.call_count, 2)
        self.player.routes.return_value = (self.sp, self.sp, self.bt)
        audio.Audio.reconcile(self.player)
        self.player.select.assert_called_once_with(self.bt, self.sp)

    @patch("audio_service.silence")
    def test_usb_loss_uses_selected_fallback(self, silence):
        usb = dict(self.sp, name="usb", ports=[], active_port=None)
        self.player.options = list(audio.outputs([usb, self.sp]))
        self.player.config["wired"] = self.player.options[0]["id"]
        self.player.routes.return_value = (usb, self.sp, None)
        self.player.reconcile()
        self.assertEqual(self.player.previous, "wired")
        self.player.options = list(audio.outputs([self.sp]))
        self.player.routes.return_value = (dict(self.sp, name="hdmi"), self.sp, None)
        self.player.reconcile()
        self.player.select.assert_called_once_with(self.sp, self.sp)

    @patch("audio_service.pulse")
    def test_stale_slider_input(self, pulse):
        self.player.routes.return_value = (self.sp, self.sp, None)
        audio.Audio.Command(self.player, "volume", audio.endpoint(self.bt)+"|52")
        pulse.assert_not_called()
        audio.Audio.Command(self.player, "volume", audio.endpoint(self.sp)+"|12")
        pulse.assert_called_once_with("set-sink-volume", "internal", "12%")

    @patch("audio_service.pause_media")
    @patch("audio_service.silence")
    def test_wired_unplug_on_shared_sink(self, silence, pause):
        jack = dict(self.sp, active_port="jack", ports=[dict(name="jack", type="Headphones")])
        self.player.config["policy"] = "pause"
        self.player.routes.return_value = (jack, None, None)
        self.player.reconcile()
        self.assertEqual(self.player.previous, "wired")
        self.player.routes.return_value = (self.sp, self.sp, None)
        self.player.reconcile()
        self.player.reconcile()
        pause.assert_called_once_with(self.player.session)
        silence.assert_called_once_with(self.sp)
        self.assertNotEqual(audio.endpoint(jack), audio.endpoint(self.sp))

    @patch("audio_service.silence")
    def test_system_volume_and_no_return(self, silence):
        self.player.config.update(policy="system")
        self.player.config["return"] = False
        for bt in [self.bt,None,self.bt]:
            current = bt if not self.player.previous else self.sp
            self.player.routes.return_value = (current,self.sp,bt)
            self.player.reconcile()
        silence.assert_not_called()
        self.player.select.assert_not_called()

    @patch("audio_service.sinks")
    @patch("audio_service.pulse")
    def test_abort_if_volume_unchanged(self, pulse, sinks):
        sinks.return_value = [self.sp]
        with self.assertRaises(RuntimeError):
            audio.Audio.select(self.player, self.sp, self.sp)
        pulse.assert_called_once_with("set-sink-volume", "internal", "0%")


if __name__ == "__main__":
    unittest.main()
