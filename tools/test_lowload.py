#!/usr/bin/env python3
"""Tests of tools/lowload.sh. The load comes from a file (LOWLOAD_LOADAVG), so no test makes real
load. Every test has its own lock file; ~/.cache/nfperf.lock is not used.

  python3 -I tools/test_lowload.py"""
import os
import re
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

LOWLOAD = Path(__file__).resolve().parent / "lowload.sh"
LINE = re.compile(r"^lowload: load_start=(\S+) load_end=(\S+) load_max=(\S+) lowload=([01]) waited=(\d+)$", re.M)


@unittest.skipUnless(sys.platform == "linux", "lowload.sh needs flock, setsid and /proc")
class Lowload(unittest.TestCase):
    def setUp(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.dir = Path(d.name)
        self.lock = self.dir / "lock"
        self.env = {**os.environ, "LOWLOAD_LOADAVG": str(self.dir / "loadavg")}
        self.load(1)

    def load(self, value):
        """Set the load. The rename makes sure that lowload.sh never reads half a file."""
        new = self.dir / "loadavg.new"
        new.write_text(f"{value:.2f} 0.00 0.00 1/1 1\n")
        new.replace(self.dir / "loadavg")

    def start(self, *args, lock=True):
        opts = ["--lock", str(self.lock)] if lock else ["--no-lock"]
        p = subprocess.Popen(["bash", str(LOWLOAD), *opts, *args], env=self.env, text=True,
                             stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                             start_new_session=True)
        self.addCleanup(self.stop, p)
        return p

    @staticmethod
    def stop(p):
        if p.poll() is None:
            p.terminate()
            p.communicate(timeout=20)
        p.stdout.close()
        p.stderr.close()

    def run_(self, *args, lock=True):
        p = self.start(*args, lock=lock)
        out, err = p.communicate(timeout=60)
        return p.returncode, out, err

    def lock_free(self):
        return subprocess.run(["flock", "-n", str(self.lock), "true"]).returncode == 0

    def hold_lock(self):
        """Another process takes the lock. Close its stdin to release the lock."""
        p = subprocess.Popen(["flock", str(self.lock), "sh", "-c", "echo locked; read _"], text=True,
                             stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.addCleanup(lambda: (p.stdin.close(), p.wait(), p.stdout.close()))
        self.assertEqual(p.stdout.readline(), "locked\n")
        return p

    def wait_for(self, path):
        end = time.monotonic() + 20
        while not path.exists():
            self.assertLess(time.monotonic(), end, f"{path.name} was not made")
            time.sleep(0.05)

    # The protocol (REQ-FML-020)

    def test_regress_is_not_blocked_by_a_waiting_measurement(self):
        """REQ-FML-005: the counterexample of REQ-FML-017 (docs/formal/workflow.md section 6).
        qa waits for a low load (StartMeasure, high samples), then platform-merge starts the regress."""
        self.load(9)
        qa = self.start("--max", "4", "--hold", "1", "--wait", "30", "--", "echo", "measured")
        time.sleep(2)
        hold = 1
        t0 = time.monotonic()
        rc, out, err = self.run_("--max", "99", "--hold", str(hold), "--", "echo", "regress")
        took = time.monotonic() - t0
        self.assertEqual((rc, out), (0, "regress\n"), err)
        self.assertLessEqual(took, hold + 5)
        self.assertLessEqual(int(LINE.search(err)[5]), hold + 5)
        self.assertIsNone(qa.poll())  # the load is still high
        self.load(1)
        out, err = qa.communicate(timeout=20)
        self.assertEqual((qa.returncode, out), (0, "measured\n"), err)

    def test_no_lock_while_the_load_is_high(self):
        """REQ-FML-011: the shorter counterexample (HeldWaitBounded)."""
        self.load(9)
        p = self.start("--max", "4", "--hold", "0", "--wait", "30", "--", "true")
        for _ in range(6):
            time.sleep(0.4)
            self.assertTrue(self.lock_free())
        self.assertIsNone(p.poll())

    def test_high_load_after_the_lock_releases_it(self):
        """Recheck: a flock stub raises the load after the low sample, before the lock is taken."""
        stub, tried, ran = self.dir / "bin", self.dir / "tried", self.dir / "ran"
        stub.mkdir()
        real = subprocess.check_output(["sh", "-c", "command -v flock"], text=True).strip()
        (stub / "flock").write_text(f"#!/bin/sh\n[ -e '{tried}' ] || {{ echo '9.00 0 0 1/1 1' > "
                                    f"\"$LOWLOAD_LOADAVG\"; : > '{tried}'; }}\nexec '{real}' \"$@\"\n")
        (stub / "flock").chmod(0o755)
        self.env["PATH"] = f"{stub}:{self.env['PATH']}"
        p = self.start("--max", "4", "--hold", "0", "--wait", "30", "--", "touch", str(ran))
        self.wait_for(tried)
        time.sleep(1.5)
        self.assertFalse(ran.exists())
        self.assertTrue(self.lock_free())
        self.load(1)
        _, err = p.communicate(timeout=20)
        self.assertEqual(p.returncode, 0, err)
        self.assertTrue(ran.exists())

    def test_busy_lock_is_tried_again(self):
        other, ran = self.hold_lock(), self.dir / "ran"
        p = self.start("--hold", "0", "--wait", "30", "--", "touch", str(ran))
        time.sleep(2)
        self.assertFalse(ran.exists())
        other.stdin.close()
        t0 = time.monotonic()
        p.communicate(timeout=20)
        self.assertLess(time.monotonic() - t0, 5)
        self.assertEqual(p.returncode, 0)
        self.assertTrue(ran.exists())

    def test_lock_is_held_during_the_run_only(self):
        started = self.dir / "started"
        # The command leaves a background process behind; it must not keep the lock.
        p = self.start("--hold", "0", "--", "sh", "-c",
                       f"sleep 6 >/dev/null 2>&1 & touch '{started}'; sleep 2")
        self.wait_for(started)
        self.assertFalse(self.lock_free())
        p.communicate(timeout=20)
        self.assertTrue(self.lock_free())

    # Unchanged behaviour (TD-LOADGATE, issue #73)

    def test_line_and_exit_code(self):
        rc, out, err = self.run_("--hold", "1", "--", "sh", "-c", "echo out; echo err >&2; exit 3")
        self.assertEqual((rc, out), (3, "out\n"))
        self.assertRegex(err, r"\Aerr\nlowload: load_start=1\.00 load_end=1\.00 load_max=1\.00 lowload=1 waited=[12]\n\Z")

    def test_high_load_during_the_run(self):
        new = self.dir / "high"
        new.write_text("9.00 0 0 1/1 1\n")
        rc, _, err = self.run_("--hold", "0", "--", "mv", str(new), self.env["LOWLOAD_LOADAVG"])
        m = LINE.search(err)
        self.assertEqual((rc, m[1], m[2], m[3], m[4]), (0, "1.00", "9.00", "9.00", "0"))

    def test_high_sample_restarts_the_hold(self):
        p = self.start("--hold", "3", "--", "true")
        time.sleep(1.5)
        self.load(9)
        time.sleep(1.5)
        self.load(1)
        _, err = p.communicate(timeout=20)
        self.assertEqual(p.returncode, 0)
        self.assertGreaterEqual(int(LINE.search(err)[5]), 5)

    def test_timeout_high_load(self):
        self.load(9)
        for lock in (True, False):
            rc, out, err = self.run_("--hold", "0", "--wait", "2", "--", "echo", "ran", lock=lock)
            self.assertEqual((rc, out), (124, ""))
            self.assertRegex(err, r"\Atimeout waited=[23] load=9\.00\n\Z")

    def test_timeout_busy_lock(self):
        self.hold_lock()
        rc, out, err = self.run_("--hold", "0", "--wait", "2", "--", "echo", "ran")
        self.assertEqual((rc, out), (124, ""))
        self.assertRegex(err, r"\Atimeout waited=[23] load=1\.00\n\Z")

    def test_no_lock(self):
        self.hold_lock()
        rc, out, err = self.run_("--hold", "0", "--", "echo", "ran", lock=False)
        self.assertEqual((rc, out), (0, "ran\n"))
        self.assertRegex(err, LINE)

    def test_lock_file_error(self):
        self.lock.mkdir()
        rc, out, err = self.run_("--hold", "0", "--", "echo", "ran")
        self.assertEqual((rc, out), (2, ""))
        self.assertIn(f"lowload: lock error rc=open lock={self.lock}\n", err)

    def test_flock_error(self):
        stub = self.dir / "bin"
        stub.mkdir()
        (stub / "flock").write_text("#!/bin/sh\nexit 65\n")
        (stub / "flock").chmod(0o755)
        self.env["PATH"] = f"{stub}:{self.env['PATH']}"
        rc, out, err = self.run_("--hold", "0", "--", "echo", "ran")
        self.assertEqual((rc, out, err), (2, "", f"lowload: lock error rc=65 lock={self.lock}\n"))

    def test_term_while_waiting(self):
        self.load(9)
        p = self.start("--", "echo", "ran")
        time.sleep(1.5)
        t0 = time.monotonic()
        p.send_signal(signal.SIGTERM)
        out, _ = p.communicate(timeout=20)
        self.assertEqual((p.returncode, out), (143, ""))
        self.assertLess(time.monotonic() - t0, 1)

    def test_signal_during_the_run(self):
        for sig in (signal.SIGTERM, signal.SIGINT):
            started = self.dir / f"started{sig}"
            p = self.start("--hold", "0", "--", "sh", "-c", f"touch '{started}'; exec sleep 30")
            self.wait_for(started)
            p.send_signal(sig)
            _, err = p.communicate(timeout=20)
            self.assertEqual(p.returncode, 128 + sig)
            self.assertRegex(err, LINE)
            self.assertTrue(self.lock_free())


if __name__ == "__main__":
    unittest.main()
