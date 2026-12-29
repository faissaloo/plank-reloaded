"""Exercise the monitor against synthetic counters. No network traffic."""
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).parent/'monitor/contents/code'))
import monitor


class Sampler(unittest.TestCase):
    def test_counters(self):
        self.assertEqual(monitor.cpu_load((100, 60), (200, 80)), 80)
        self.assertIsNone(monitor.cpu_load((100, 60), (99, 40)))
        self.assertIsNone(monitor.rate(None, 4000, 2))
        self.assertIsNone(monitor.rate(4000, 0, 2))
        self.assertEqual(monitor.rate(5000, 7000, 2), 1000)

    def test_disabled_probe_and_loss(self):
        with patch.object(monitor,'network',return_value=({}, {}, [])), \
             patch.object(monitor,'latency') as ping, patch.object(monitor,'vpn_active',return_value=False):
            data = monitor.Reader().sample('absent', False, 2)
            self.assertFalse(data['online'])
            self.assertIsNone(data['down'])
            self.assertEqual(data['jobs'], [])
            ping.assert_not_called()

    def test_auto_route(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(monitor,'PROC',Path(tmp)):
            net = Path(tmp)/'net'
            net.mkdir()
            (net/'dev').write_text('header\nheader\nlo: 1 0 0 0 0 0 0 0 1\n'
                                   'wlan0: 300 0 0 0 0 0 0 0 600\neth0: 900 0 0 0 0 0 0 0 700\n')
            (net/'route').write_text('header\nwlan0 00000000 0100000A 0003 0 0 600 00000000\n'
                                     'eth0 00000000 0100000A 0003 0 0 100 00000000\n')
            counters, routes, names = monitor.network()
            self.assertEqual(names, ['eth0','wlan0'])
            self.assertEqual(counters['wlan0'], (300,600))
            self.assertEqual(routes['eth0'][1], '10.0.0.1')

    def test_gpu_sleep(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(monitor,'SYS',Path(tmp)):
            gt = Path(tmp)/'drm/card1/gt/gt0'
            gt.mkdir(parents=True)
            (gt/'rc6_residency_ms').write_text('1600')
            (gt/'rc6_enable').write_text('1')
            self.assertEqual(monitor.graphics(100, 2)[1],25)
            self.assertIsNone(monitor.graphics(2000, 2)[1])


if __name__ == '__main__':
    unittest.main()
