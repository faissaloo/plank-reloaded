# SPDX-License-Identifier: GPL-3.0-or-later
"""Local sampler. Read one request per line, exit when the widget closes."""
import json
import os
from pathlib import Path
import re
import socket
import subprocess
import sys
import time

PROC = Path('/proc')
SYS = Path('/sys/class')
TICKS = os.sysconf('SC_CLK_TCK')
PAGE = os.sysconf('SC_PAGE_SIZE')


def read(path):
    try:
        return path.read_text(errors='replace').strip()
    except OSError:
        return ''


def number(path):
    value = read(path)
    return int(value) if value.isdecimal() else None


def cpu_load(old, current):
    if old is None:
        return None
    elapsed = current[0] - old[0]
    idle = current[1] - old[1]
    if elapsed <= 0 or idle < 0:
        return None
    return max(0, round(100 * (elapsed - idle) / elapsed))


def network():
    counters = {}
    for line in read(PROC/'net/dev').splitlines()[2:]:
        name, _, values = line.rpartition(':')
        name = name.strip()
        fields = values.split()
        if len(fields) >= 9 and name != 'lo':
            counters[name] = (int(fields[0]), int(fields[8]))
    routes = {}
    for line in read(PROC/'net/route').splitlines()[1:]:
        f = line.split()
        if len(f) >= 8 and f[1] == f[7] == '00000000' and int(f[3], 16) & 1:
            gateway = socket.inet_ntoa(int(f[2], 16).to_bytes(4, sys.byteorder))
            routes[f[0]] = min(routes.get(f[0], (float('inf'), '')), (int(f[6]), gateway))
    ordered = sorted(counters, key=lambda n: (routes.get(n, (float('inf'),))[0],
                     read(SYS/'net'/n/'operstate') != 'up', n))
    return counters, routes, ordered


def rate(old, current, seconds):
    if old is None or seconds <= 0 or current < old:
        return None
    return round((current - old) / seconds)


def vpn_active():
    """Check active NetworkManager profiles, including arbitrarily named tunnels."""
    try:
        import dbus
        bus = dbus.SystemBus()
        service = 'org.freedesktop.NetworkManager'
        def get(path, interface, key):
            obj = bus.get_object(service, path, introspect=False)
            return dbus.Interface(obj, dbus.PROPERTIES_IFACE).Get(interface, key, timeout=0.4)
        paths = get('/org/freedesktop/NetworkManager', service, 'ActiveConnections')
        active = service + '.Connection.Active'
        return any(get(path, active, 'Type') in ('vpn', 'wireguard') and
                   get(path, active, 'State') == 2 for path in paths)
    except ImportError:
        return None
    except dbus.DBusException:
        return None


def latency(gateway):
    if not gateway or gateway == '0.0.0.0':
        return None
    try:
        reply = subprocess.run(['/usr/bin/ping', '-n', '-c', '1', '-W', '0.5', gateway],
                               stdout=subprocess.PIPE, timeout=1, env={'LC_ALL':'C'})
        result = re.search(rb'time[=<]([0-9.]+)', reply.stdout)
        if result:
            return float(result[1])
    except (OSError, subprocess.TimeoutExpired):
        pass
    return None


def hardware():
    temps, fans = [], []
    for dev in (SYS/'hwmon').glob('hwmon*'):
        name = read(dev/'name')
        if name in ('coretemp', 'k10temp', 'zenpower', 'cpu_thermal'):
            temp = number(dev/'temp1_input')
            if temp is not None:
                temps.append(round(temp / 1000))
        for path in sorted(dev.glob('fan*_input')):
            speed = number(path)
            if speed is not None:
                fans.append(speed)
    return max(temps, default=None), sorted(fans, reverse=True)[:2]


def graphics(previous, dt):
    for card in sorted((SYS/'drm').glob('card[0-9]*')):
        if '-' in card.name:
            continue
        load = number(card/'device/gpu_busy_percent')
        if load is not None:
            return 'GPU', load, None, None
        gt = card/'gt/gt0'
        idle = number(gt/'rc6_residency_ms')
        mhz = number(card/'gt_act_freq_mhz')
        if idle is not None and number(gt/'rc6_enable'):
            busy = None
            if previous is not None and idle >= previous and dt > 0:
                busy = max(0, round(100 - (idle - previous) / (10 * dt)))
            return 'GPU awake', busy, idle, mhz
        if mhz is not None:
            return 'GPU', None, None, mhz
    return 'GPU', None, None, None


def tasks(previous, dt, by_memory):
    result, snapshot = [], {}
    with os.scandir(PROC) as entries:
        for entry in entries:
            if not entry.name.isdecimal():
                continue
            try:
                with open(entry.path+'/stat', errors='replace') as file:
                    data = file.read()
                name, _, tail = data.rpartition(')')
                f = tail.split()
                ticks = int(f[11]) + int(f[12])
                key = entry.name, f[19]
                snapshot[key] = ticks
                cpu = rate(previous.get(key), ticks, dt * TICKS / 100)
                result.append(dict(name=name.partition('(')[2], pid=int(entry.name),
                                   cpu=cpu, rss=int(f[21])*PAGE))
            except (OSError, ValueError, IndexError):
                continue
    result.sort(key=lambda t: (0 if by_memory else t['cpu'] or 0, t['rss']), reverse=True)
    for item in result[:4]:
        try:
            item['name'] = (PROC/str(item['pid'])/'exe').readlink().name
        except OSError:
            pass
    return result[:4], snapshot


class Reader:
    def __init__(self):
        self.when = self.probed = self.checked = 0
        self.vpn = None
        self.gateway = self.rtt = self.idle = None
        self.net, self.jobs, self.cpu = {}, {}, {}

    def sample(self, adapter='', probe=False, detail=0):
        now = time.monotonic()
        dt = now - self.when
        self.when = now
        cpu = {}
        for line in read(PROC/'stat').splitlines():
            if not line.startswith('cpu'):
                break
            key, *fields = line.split()
            c = list(map(int, fields[:8]))
            cpu[key] = (sum(c), c[3]+c[4])
        loads = [cpu_load(self.cpu.get(k), v) for k,v in cpu.items()]
        self.cpu = cpu
        mem = {line.split(':')[0]:int(line.split()[1])*1024
               for line in read(PROC/'meminfo').splitlines() if ':' in line}
        gpu, load, self.idle, mhz = graphics(self.idle, dt)
        temp, fans = hardware()
        net, routes, options = network()
        name = adapter or next(iter(options), '')
        old = self.net.get(name, [None, None])
        rx, tx = net.get(name, (0, 0))
        self.net = net
        gateway = routes.get(name, (0, ''))[1]
        signal = None
        for line in read(PROC/'net/wireless').splitlines()[2:]:
            if line.split(':')[0].strip() == name:
                signal = int(float(line.split()[3]))
        vpn = [n for n in options if read(SYS/'net'/n/'operstate') != 'down' and
               (n.startswith(('tun', 'wg', 'tailscale', 'tap')) or (SYS/'net'/n/'tun_flags').exists())]
        if now - self.checked >= 5:
            self.vpn = vpn_active()
            self.checked = now
        peers = [f[0] for f in map(str.split, read(PROC/'net/arp').splitlines()[1:])
                 if len(f) >= 6 and f[5] == name and int(f[2],16) & 2]
        jobs = []
        if detail != 2:
            jobs, self.jobs = tasks(self.jobs, dt, detail == 1)
        else:
            self.jobs = {}
        if not probe or gateway != self.gateway:
            self.rtt = None
            self.probed = 0
        if probe and gateway and now-self.probed >= 5:
            self.rtt = latency(gateway)
            self.probed = now
        self.gateway = gateway
        return dict(cpu=loads[0], cores=loads[1:], total=mem['MemTotal'],
                    used=mem['MemTotal']-mem['MemAvailable'], swap=mem['SwapTotal']-mem['SwapFree'],
                    temp=temp, fans=fans, gpu=gpu, gpuLoad=load, mhz=mhz, jobs=jobs,
                    name=name, options=options, signal=signal, peers=peers, vpn=vpn, vpnActive=self.vpn,
                    gateway=gateway, rtt=self.rtt, online=name in net and
                    read(SYS/'net'/name/'operstate') in ('up', 'unknown'),
                    downloaded=rx, uploaded=tx, down=rate(old[0],rx,dt), up=rate(old[1],tx,dt))


if __name__ == '__main__':
    reader = Reader()
    for request in sys.stdin:
        try:
            print(json.dumps(reader.sample(*json.loads(request))), flush=True)
        except (ValueError, KeyError, OSError, IndexError):
            print('{}', flush=True)
