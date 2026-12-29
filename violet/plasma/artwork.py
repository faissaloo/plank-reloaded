# SPDX-License-Identifier: GPL-3.0-or-later
"""Resolve local jacket images. Only embedded pictures need a cache file."""
from pathlib import Path
import hashlib
import os
import mutagen
from gi.repository import GLib

NAMES = ("cover", "folder", "front", "albumart", "albumartsmall")


def cover(file, audio, album):
    folder = file.parent
    try:
        found = {p.stem.casefold(): p for p in folder.iterdir()
                 if p.suffix.lower() in (".jpg", ".jpeg", ".png", ".webp") and p.is_file()}
        for name in (*NAMES[:4], album.casefold(), NAMES[-1]):
            if name in found:
                return found[name].as_uri()
        if file.suffix.lower() in (".mp3", ".m4a", ".mp4", ".aiff"):
            audio = mutagen.File(file)
        pictures = getattr(audio, "pictures", [])
        tags = audio.tags
        if not pictures and hasattr(tags, "getall"):
            pictures = tags.getall("APIC")
        if pictures:
            data = next((p for p in pictures if p.type == 3), pictures[0]).data
        elif tags and tags.get("covr"):
            data = bytes(tags["covr"][0])
        elif tags and tags.get("metadata_block_picture"):
            from base64 import b64decode
            from mutagen.flac import Picture
            data = Picture(b64decode(tags["metadata_block_picture"][0])).data
        else:
            return ""
        if not data or len(data) > 16 * 1024 * 1024:
            return ""
        cache = Path(GLib.get_user_cache_dir()) / "violet-stereo" / "covers"
        cache.mkdir(parents=True, exist_ok=True, mode=0o700)
        path = cache / hashlib.sha256(data).hexdigest()
        if not path.is_file():
            tmp = path.with_suffix(f".{os.getpid()}.tmp")
            tmp.write_bytes(data)
            tmp.replace(path)
        return path.as_uri()
    except (OSError, mutagen.MutagenError, AttributeError, IndexError, ValueError, TypeError):
        return ""
