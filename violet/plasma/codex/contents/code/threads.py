# SPDX-License-Identifier: GPL-3.0-or-later
"""Read only local thread metadata. Never open transcripts or item bodies."""
import json
import os
from pathlib import Path
import sqlite3
import sys
import time
from contextlib import closing


def writers(home, locks):
    # Lock files survive process exit. Match the kernel lock by device and inode.
    held = set()
    for line in locks.splitlines():
        fields = line.split()
        if fields[1:4] == ["FLOCK", "ADVISORY", "WRITE"]:
            major, minor, inode = fields[5].split(":")
            held.add((os.makedev(int(major, 16), int(minor, 16)), int(inode)))
    for path in (home / "thread-writer-locks").iterdir():
        if path.suffix != ".lock":
            continue
        try:
            stat = path.stat()
        except FileNotFoundError:
            continue
        if (stat.st_dev, stat.st_ino) in held:
            yield path.stem


def database(path):
    return closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True, timeout=0.25))


def snapshot(home, locks, now):
    rows = []
    with database(home / "thread_history_1.sqlite") as history, database(home / "state_5.sqlite") as state:
        for thread in writers(home, locks):
            turn = history.execute("""
                SELECT turn_id, status, started_at FROM thread_turns
                WHERE thread_id=? ORDER BY rollout_ordinal DESC LIMIT 1
            """, (thread,)).fetchone()
            if not turn or turn[1] != "inProgress":
                continue
            meta = state.execute("""
                SELECT name, cwd, agent_nickname FROM threads WHERE id=? AND archived=0
            """, (thread,)).fetchone()
            if not meta:
                continue
            item = history.execute("""
                SELECT coalesce(completed_at_ms,started_at_ms,created_at_ms)
                FROM thread_items WHERE thread_id=? AND turn_id=?
                ORDER BY updated_at_ordinal DESC LIMIT 1
            """, (thread, turn[0])).fetchone()
            started = turn[2] or now
            last = item[0] / 1000 if item and item[0] else started
            project = Path(meta[1] or "").name or "Codex"
            name = meta[0] or meta[2] or project
            rows.append(dict(name=" ".join(name.split())[:160], project=project,
                             short=thread[-6:], elapsed=max(0, int(now-started)),
                             quiet=max(0, int(now-last))))
    return sorted(rows, key=lambda r: (r["quiet"] >= 180, r["elapsed"], r["short"]))


if __name__ == "__main__":
    home = Path(os.getenv("CODEX_HOME") or "~/.codex").expanduser().resolve()
    for _ in sys.stdin:
        try:
            result = snapshot(home, Path("/proc/locks").read_text(), time.time())
        except (OSError, sqlite3.Error, ValueError):
            result = None
        print(json.dumps(result), flush=True)
