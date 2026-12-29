# SPDX-License-Identifier: GPL-3.0-or-later
"""Read only local thread metadata. Never open transcripts or item bodies."""
import json
import os
from pathlib import Path
import shlex
import shutil
import subprocess
import sqlite3
import sys
import time
from contextlib import closing
from uuid import UUID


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


def row(thread, meta, elapsed, quiet, status):
    project = Path(meta[1] or "").name or "Codex"
    name = meta[0] or meta[2] or project
    return dict(name=" ".join(name.split())[:160], project=project, threadId=thread,
                short=thread[-6:], elapsed=elapsed, quiet=quiet, status=status)


def snapshot(home, locks, now, limit=0):
    rows = []
    more = False
    with database(home / "thread_history_1.sqlite") as history, database(home / "state_5.sqlite") as state:
        live = set(writers(home, locks))
        for thread in live:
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
            rows.append(row(thread, meta, max(0, int(now-started)), max(0, int(now-last)), "Active"))
        rows.sort(key=lambda r: (r["quiet"] >= 180, r["elapsed"], r["short"]))
        active = len(rows)
        if limit > 0:
            running = {r["threadId"] for r in rows}
            recent = state.execute("""
                SELECT id,name,cwd,agent_nickname,updated_at FROM threads
                WHERE archived=0 ORDER BY updated_at DESC,id LIMIT ?
            """, (limit + active + 1,))
            for thread, name, cwd, nickname, updated in recent:
                if thread in running:
                    continue
                if len(rows) == active + limit:
                    more = True
                    break
                status = "Idle" if thread in live else "Closed"
                rows.append(row(thread, (name, cwd, nickname), max(0, int(now-updated)), 0, status))
    return dict(rows=rows, active=active, more=more)


def terminal():
    if shutil.which("kreadconfig5"):
        configured = subprocess.check_output(
            ["kreadconfig5", "--file", "kdeglobals", "--group", "General",
             "--key", "TerminalApplication"], text=True, timeout=3).strip()
        if configured:
            return shlex.split(configured)
    return [shutil.which("konsole") or "x-terminal-emulator"]


def launch_args(app, command, thread, cwd, shell):
    if not app or str(UUID(thread)) != thread:
        raise ValueError
    args = shlex.split(command)
    if not args or not args[0]:
        raise ValueError
    args[0] = os.path.expanduser(args[0])
    args.append(thread)
    # Plasma may lack the user's interactive PATH. Keep all user data out of shell code.
    if Path(shell).name in ("bash", "zsh"):
        args = [shell, "-ic", 'exec "$@"', "violet-codex", *args]
    name = Path(app[0]).name
    if name == "ghostty":
        return [*app, "--working-directory=" + cwd, "-e", *args]
    if name == "konsole":
        return [*app, "--workdir", cwd, "-e", *args]
    if name in ("gnome-terminal", "kgx"):
        return [*app, "--working-directory=" + cwd, "--", *args]
    return [*app, "-e", *args]


def resume(home, thread, command):
    with database(home / "state_5.sqlite") as state:
        result = state.execute("SELECT cwd FROM threads WHERE id=? AND archived=0", (thread,)).fetchone()
    if not result:
        return "Thread unavailable"
    cwd = result[0] or str(Path.home())
    if not os.path.isdir(cwd):
        cwd = str(Path.home())
    # Resolve the default CLI under the user's home toolchain even for projects
    # without a Node version configured. Codex still works in the saved directory.
    if command == "codex resume":
        command = shlex.join(["codex", "resume", "--cd", cwd])
        cwd = str(Path.home())
    args = launch_args(terminal(), command, thread, cwd, os.getenv("SHELL", ""))
    subprocess.Popen(args, cwd=cwd, start_new_session=True, stdin=subprocess.DEVNULL,
                     stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    return ""


if __name__ == "__main__":
    home = Path(os.getenv("CODEX_HOME") or "~/.codex").expanduser().resolve()
    for line in sys.stdin:
        action, *args = json.loads(line)
        try:
            if action == "resume":
                result = dict(launch=resume(home, *args))
            else:
                result = snapshot(home, Path("/proc/locks").read_text(), time.time(), *args)
        except (OSError, sqlite3.Error, ValueError, subprocess.SubprocessError):
            result = dict(launch="Check command and terminal") if action == "resume" else None
        print(json.dumps(result), flush=True)
