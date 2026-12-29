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
        self.player = Mock(config=dict(label="Test"), previous="", return_to_bt=False,
                           had_bt=False, pending="", error="", last_json="")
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

    @patch("audio_service.pulse")
    def test_stale_slider_input(self, pulse):
        self.player.routes.return_value = (self.sp, self.sp, None)
        audio.Audio.Command(self.player, "volume", "wireless|52")
        pulse.assert_not_called()
        audio.Audio.Command(self.player, "volume", "internal|12")
        pulse.assert_called_once_with("set-sink-volume", "internal", "12%")

    @patch("audio_service.sinks")
    @patch("audio_service.pulse")
    def test_abort_if_volume_unchanged(self, pulse, sinks):
        sinks.return_value = [self.sp]
        with self.assertRaises(RuntimeError):
            audio.Audio.select(self.player, self.sp, self.sp)
        pulse.assert_called_once_with("set-sink-volume", "internal", "0%")


if __name__ == "__main__":
    unittest.main()
