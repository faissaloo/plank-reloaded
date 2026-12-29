# SPDX-License-Identifier: GPL-3.0-or-later
import fcntl
from pathlib import Path
import sqlite3
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).parent / "codex/contents/code"))
from unittest.mock import patch
from threads import snapshot, launch_args, resume


class Activity(unittest.TestCase):
    def test_live_turn(self):
        with tempfile.TemporaryDirectory() as tmp:
            home = Path(tmp)
            locks = home / "thread-writer-locks"
            locks.mkdir()
            state = sqlite3.connect(home / "state_5.sqlite")
            history = sqlite3.connect(home / "thread_history_1.sqlite")
            self.addCleanup(state.close)
            self.addCleanup(history.close)
            state.executescript("""
                CREATE TABLE threads(id,name,cwd,agent_nickname,archived,updated_at);
                INSERT INTO threads VALUES('123456',NULL,'/example/demo',NULL,0,15);
            """)
            history.executescript("""
                CREATE TABLE thread_turns(thread_id,turn_id,rollout_ordinal,status,started_at);
                CREATE TABLE thread_items(thread_id,turn_id,updated_at_ordinal,created_at_ms,
                                          started_at_ms,completed_at_ms);
                INSERT INTO thread_turns VALUES('123456','a',1,'inProgress',10);
                INSERT INTO thread_items VALUES('123456','a',2,11000,12000,18000);
            """)

            def read(limit=0):
                return snapshot(home, Path("/proc/locks").read_text(), 25, limit)["rows"]

            with (locks / "123456.lock").open("w") as lock:
                self.assertEqual(read(), [])
                self.assertEqual(read(1)[0]["status"], "Closed")
                fcntl.flock(lock, fcntl.LOCK_EX)
                self.assertEqual(read(), [dict(name="demo", project="demo",
                                               short="123456", elapsed=15, quiet=7,
                                               threadId="123456", status="Active")])
                self.assertEqual(read(1), read())
                state.executescript("UPDATE threads SET archived=1;")
                self.assertEqual(read(1), [])
                self.assertEqual(read(), [])
                state.executescript("UPDATE threads SET archived=0;")
                history.executescript("INSERT INTO thread_turns VALUES('123456','b',2,'completed',20);")
                self.assertEqual(read(), [])
                self.assertEqual(read(1)[0]["status"], "Idle")
                state.executescript("INSERT INTO threads VALUES('other','Another','/example',NULL,0,20);")
                page = snapshot(home, Path("/proc/locks").read_text(), 25, 1)
                self.assertEqual(page["active"], 0)
                self.assertTrue(page["more"])
                self.assertEqual(page["rows"][0]["name"], "Another")

    def test_default_resume(self):
        thread = "11111111-2222-3333-4444-555555555555"
        with tempfile.TemporaryDirectory(prefix="project space ") as tmp:
            home = Path(tmp)
            state = sqlite3.connect(home / "state_5.sqlite")
            state.execute("CREATE TABLE threads(id,cwd,archived)")
            state.execute("INSERT INTO threads VALUES(?,?,0)", (thread, tmp))
            state.commit()
            state.close()
            with patch("threads.terminal", return_value=["ghostty"]), patch("threads.subprocess.Popen") as run:
                self.assertEqual(resume(home, thread, "codex resume"), "")
                self.assertEqual(run.call_args.args[0][-5:], ["codex", "resume", "--cd", tmp, thread])
                self.assertEqual(run.call_args.kwargs["cwd"], str(Path.home()))
                self.assertTrue(resume(home, "missing", "codex resume"))
                run.assert_called_once()

    def test_launch(self):
        thread = "11111111-2222-3333-4444-555555555555"
        args = launch_args(["ghostty"], """codex --profile 'my settings' resume""",
                           thread, "/my project", "/bin/zsh")
        self.assertEqual(args[:3], ["ghostty", "--working-directory=/my project", "-e"])
        self.assertEqual(args[-5:], ["codex", "--profile", "my settings", "resume", thread])
        with self.assertRaises(ValueError):
            launch_args(["konsole"], "codex resume", "--last", "/", "")
        with self.assertRaises(ValueError):
            launch_args(["konsole"], "codex '", thread, "/", "")
        args = launch_args(["konsole"], "codex resume", thread, "/", "")
        self.assertEqual(args, ["konsole", "--workdir", "/", "-e", "codex", "resume", thread])


if __name__ == "__main__":
    unittest.main()
