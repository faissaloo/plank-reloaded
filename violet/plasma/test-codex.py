# SPDX-License-Identifier: GPL-3.0-or-later
import fcntl
from pathlib import Path
import sqlite3
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).parent / "codex/contents/code"))
from threads import snapshot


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
                CREATE TABLE threads(id,name,cwd,agent_nickname,archived);
                INSERT INTO threads VALUES('123456',NULL,'/example/demo',NULL,0);
            """)
            history.executescript("""
                CREATE TABLE thread_turns(thread_id,turn_id,rollout_ordinal,status,started_at);
                CREATE TABLE thread_items(thread_id,turn_id,updated_at_ordinal,created_at_ms,
                                          started_at_ms,completed_at_ms);
                INSERT INTO thread_turns VALUES('123456','a',1,'inProgress',10);
                INSERT INTO thread_items VALUES('123456','a',2,11000,12000,18000);
            """)

            def read():
                return snapshot(home, Path("/proc/locks").read_text(), 25)

            with (locks / "123456.lock").open("w") as lock:
                self.assertEqual(read(), [])
                fcntl.flock(lock, fcntl.LOCK_EX)
                self.assertEqual(read(), [dict(name="demo", project="demo",
                                               short="123456", elapsed=15, quiet=7)])
                state.executescript("UPDATE threads SET archived=1;")
                self.assertEqual(read(), [])
                state.executescript("UPDATE threads SET archived=0;")
                history.executescript("INSERT INTO thread_turns VALUES('123456','b',2,'completed',20);")
                self.assertEqual(read(), [])


if __name__ == "__main__":
    unittest.main()
