#!/usr/bin/python3
"""Index matching local recordings for Violet Stereo without touching the music."""
import json
import subprocess
from collections import defaultdict

from pathlib import Path
from gi.repository import GLib

DUPLICATES = Path(GLib.get_user_config_dir()) / "violet-stereo-duplicates.json"


def signature(path):
    stat = Path(path).stat()
    return [stat.st_size, stat.st_mtime_ns]


def pcm(path):
    import numpy as np
    # Compare both channels over the full track at a common sample rate.
    result = subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-xerror",
                             "-i", path, "-map", "0:a:0", "-ar", "12000", "-ac", "2",
                             "-f", "s16le", "-"], stdout=subprocess.PIPE,
                            check=True, timeout=120)
    return np.frombuffer(result.stdout, dtype="<i2").astype(np.float32)


def same_audio(a, b):
    import numpy as np
    if not len(a) or a.shape != b.shape:
        return False
    power = np.mean(a*a)
    return power > 1 and np.mean((a-b)**2) < 0.00001 * power


def index(tracks):
    candidates = defaultdict(list)
    for t in tracks:
        key = tuple(t[k].casefold().strip() for k in ("artist", "album", "title"))
        if all(key) and 0 < t["duration"] <= 1800000:
            candidates[key + (t["duration"],)].append(t)
    copies = {}
    for group in candidates.values():
        if len(group) < 2:
            continue
        # Prefer a tagged FLAC to a WAV conversion. Otherwise keep library order.
        group.sort(key=lambda t: t["format"] != "FLAC")
        primary = group[0]["path"]
        try:
            before = signature(primary)
            reference = pcm(primary)
            for track in group[1:]:
                path = track["path"]
                stamp = signature(path)
                if same_audio(reference, pcm(path)) and stamp == signature(path) and before == signature(primary):
                    copies[path] = [stamp, primary, before]

        except (OSError, subprocess.SubprocessError) as exc:
            print("Skipped comparison", exc)

    try:
        prior = json.loads(DUPLICATES.read_text())
    except (OSError, ValueError):
        prior = {}
    if isinstance(prior, dict):
        for track in tracks:
            prior.pop(track["path"], None)
        copies = {**prior, **copies}
    DUPLICATES.parent.mkdir(parents=True, exist_ok=True)
    tmp = DUPLICATES.with_suffix(".tmp")
    tmp.write_text(json.dumps(copies, ensure_ascii=False, indent=2))
    tmp.replace(DUPLICATES)


def collapse_copies(tracks):
    try:
        copies = json.loads(DUPLICATES.read_text())
    except (OSError, ValueError):
        return tracks
    if not isinstance(copies, dict):
        return tracks
    by_path = {t["path"]: t for t in tracks}
    for path in by_path.keys() & copies.keys():
        try:
            stamp, primary, original = copies[path]
            if (primary in by_path and primary not in copies and
                    signature(primary) == original and signature(path) == stamp):
                by_path[primary].setdefault("copies", []).append(path)
        except (ValueError, TypeError, OSError):
            continue
    hidden = {path for t in tracks for path in t.get("copies", [])}
    return [t for t in tracks if t["path"] not in hidden]
