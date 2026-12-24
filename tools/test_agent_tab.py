#!/usr/bin/env python3
"""Tests of tools/agent_tab.py with a fake herdr (no tab is opened).

  python3 -I tools/test_agent_tab.py
"""
import contextlib
import importlib.util
import io
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

TOOL = Path(__file__).resolve().parent / "agent_tab.py"
spec = importlib.util.spec_from_file_location("agent_tab", TOOL)
at = importlib.util.module_from_spec(spec)
spec.loader.exec_module(at)

TAB, PANE, SH = "w1A:tT1", "w1A:pP1", 100
CREATED = {"result": {"root_pane": {"pane_id": PANE, "tab_id": TAB}, "tab": {"tab_id": TAB, "label": "x"}, "type": "tab_created"}}
BUSY = {"error": {"code": "agent_pane_busy", "message": f"agent target pane {PANE} is not an available shell"}}
TAKEN = {"error": {"code": "agent_name_taken", "message": "agent name swe-9 is already used; candidates: "}}
OK = {"result": {"type": "agent_started"}}


def proc(*pids, pgid=SH, names=None):
    names = names or {}
    return {"result": {"process_info": {"shell_pid": SH, "foreground_process_group_id": pgid,
                                        "foreground_processes": [{"pid": p, "name": names.get(p, "fish")} for p in pids]}}}


class Clock:
    """Fake time: sleep() advances it, and every herdr call costs CALL s."""
    CALL = 0.05

    def __init__(self):
        self.t = 0.0

    def __call__(self):
        return self.t

    def sleep(self, s):
        self.t += s


class FakeHerdr:
    """starts / procs: a list (popped in order) or a function of the fake time."""

    def __init__(self, starts, procs=None):
        self.starts = starts if callable(starts) else list(starts)
        self.procs = procs if callable(procs) else list(procs or [])
        self.calls = []
        self.times = []
        self.clock = Clock()

    def __call__(self, *a, check=True):
        self.clock.t += Clock.CALL
        self.calls.append(a)
        self.times.append(self.clock.t)
        if a[:2] == ("tab", "create"):
            out = CREATED
        elif a[:2] == ("pane", "process-info"):
            if callable(self.procs):
                out = self.procs(self.clock.t)
            else:
                out = self.procs.pop(0) if self.procs else proc(SH)
        elif a[:2] == ("agent", "start"):
            out = self.starts(self.clock.t) if callable(self.starts) else self.starts.pop(0)
        else:
            out = {"result": {"type": "ok"}}
        if check and "error" in out:
            raise at.Fail(f"herdr {' '.join(a[:2])}: {out['error']}")
        return out

    def count(self, *prefix):
        return sum(1 for c in self.calls if c[:len(prefix)] == prefix)

    def first(self, *prefix):
        return next(t for c, t in zip(self.calls, self.times) if c[:len(prefix)] == prefix)


def run(fake, *args):
    at.herdr = fake
    clock = getattr(fake, "clock", None) or Clock()
    at.clock, at.sleep = clock, clock.sleep
    sys.argv = ["agent_tab.py", *args]
    out, code = io.StringIO(), 0
    with contextlib.redirect_stdout(out):
        try:
            at.main()
        except SystemExit as e:
            code = e.code
    return out.getvalue(), code


# Stands in for the herdr executable: raw UTF-8 bytes out. argv[1] picks the case.
FAKE_HERDR = """import json, sys
case, cmd = sys.argv[1], sys.argv[2:4]
def out(o, stream=sys.stdout):
    stream.buffer.write(json.dumps(o, ensure_ascii=False).encode("utf-8"))
if cmd == ["tab", "create"]:
    if case.startswith("error"):
        out({"error": {"message": "無法建立分頁 ✓ 简"}}, sys.stderr if case == "error-stderr" else sys.stdout)
    else:
        out({"result": {"root_pane": {"pane_id": "w1A:pP1", "tab_id": "w1A:tT1"}}})
elif cmd == ["pane", "process-info"]:
    out({"result": {"process_info": {"shell_pid": 100, "foreground_process_group_id": 100,
                                     "foreground_processes": [{"pid": 100, "name": "fish"}]}}})
elif cmd == ["agent", "start"] and case == "trust":
    out({"error": {"code": "agent_not_ready", "message": "逾時 ✓"}})
elif cmd == ["pane", "read"]:
    out({"result": {"text": "是否信任此資料夾？ ✓ Do you trust the files in this folder?"}})
else:
    if cmd == ["pane", "send-keys"]:
        print("SENT", sys.argv[-1], file=open(__file__ + ".keys", "a"))
    out({"result": {"type": "ok"}})
"""

# Runs agent_tab.py with herdr replaced by FAKE_HERDR. The default encoding is forced to cp950, so the
# test fails on Linux too when an encoding is left out.
RUNNER = """import importlib.util, locale, subprocess, sys
script, fake, case, argv = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4:]
locale.getencoding = locale.getpreferredencoding = lambda *a: "cp950"
sys.stdout.reconfigure(encoding="cp950")
sys.stderr.reconfigure(encoding="cp950")
spec = importlib.util.spec_from_file_location("agent_tab", script)
tool = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tool)
real = subprocess.run
def run(cmd, *a, **kw):
    assert cmd[0] == "herdr", cmd
    return real([sys.executable, fake, case, *cmd[1:]], *a, **kw)
subprocess.run = run
sys.argv = [script, *argv]
tool.main()
"""


class Utf8(unittest.TestCase):
    """TD-AGENTTAB-CP950: Chinese text is read and written right with PYTHONUTF8 and PYTHONIOENCODING unset."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = Path(self.tmp.name)
        (self.dir / "herdr.py").write_text(FAKE_HERDR, encoding="utf-8")
        (self.dir / "runner.py").write_text(RUNNER, encoding="utf-8")

    def tearDown(self):
        self.tmp.cleanup()

    def agent_tab(self, case, *argv):
        env = {k: v for k, v in os.environ.items() if k not in ("PYTHONUTF8", "PYTHONIOENCODING")}
        r = subprocess.run([sys.executable, "-X", "utf8=0", str(self.dir / "runner.py"), str(TOOL),
                            str(self.dir / "herdr.py"), case, *argv], capture_output=True, env=env, timeout=60)
        return r.returncode, r.stdout.decode("utf-8", "replace"), r.stderr.decode("utf-8", "replace")

    def test_prints_cjk(self):
        code, out, err = self.agent_tab("ok", "審查 ✓ 简", "nf-review", str(self.dir))
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(out.rstrip("\r\n"), "AGENT_TAB OK 審查 ✓ 简 nf-review w1A:pP1")

    def test_reads_herdr_error(self):
        for case in ("error", "error-stderr"):
            with self.subTest(case):
                code, out, err = self.agent_tab(case, "x", "nf-x", str(self.dir))
                self.assertEqual(code, 1, out + err)
                self.assertIn("AGENT_TAB FAIL herdr tab create: {'message': '無法建立分頁 ✓ 简'}", err)
                self.assertNotIn("UnicodeDecodeError", err)

    def test_reads_trust_screen(self):
        code, out, err = self.agent_tab("trust", "x", "nf-x", str(self.dir))
        self.assertEqual((code, err), (0, ""))
        self.assertEqual((self.dir / "herdr.py.keys").read_text().split(), ["SENT", "down", "SENT", "enter"])


class AgentTab(unittest.TestCase):
    def test_busy_then_ok(self):
        f = FakeHerdr([BUSY, OK])
        out, code = run(f, "swe-9", "swe-9", "/tmp", "issue:7")
        self.assertEqual(code, 0)
        self.assertEqual(out, f"AGENT_TAB OK swe-9 swe-9 {PANE} <- issue #7\n")
        self.assertEqual(f.count("agent", "start"), 2)
        self.assertEqual(f.count("tab", "create"), 1)
        self.assertEqual(f.count("tab", "close"), 0)
        prompt = [c for c in f.calls if c[:2] == ("agent", "prompt")]
        self.assertEqual(len(prompt), 1)
        self.assertTrue(prompt[0][3].startswith("請執行 issue #7（先執行 "))
        self.assertTrue(prompt[0][3].endswith("/issue.py view 7）"))

    def test_waits_for_shell(self):
        # startup jobs, a short gap, async prompt job, then shell alone: start after STABLE clean samples
        f = FakeHerdr([OK], [proc(SH, 200), proc(SH), proc(SH, 201), proc(SH), proc(SH), proc(SH)])
        out, code = run(f, "swe-9", "swe-9", "/tmp")
        self.assertEqual(code, 0)
        self.assertEqual(out, f"AGENT_TAB OK swe-9 swe-9 {PANE}\n")
        first_start = next(i for i, c in enumerate(f.calls) if c[:2] == ("agent", "start"))
        self.assertEqual(at.STABLE, 3)
        self.assertEqual(f.count("pane", "process-info"), 6)
        self.assertTrue(all(c[:2] == ("pane", "process-info") for c in f.calls[1:first_start]))

    def test_shell_late_15s(self):
        # shell busy for 15 s (longer than any old single wait): success, tab kept
        f = FakeHerdr([OK], lambda t: proc(SH, 200) if t < 15 else proc(SH))
        out, code = run(f, "swe-9", "swe-9", "/tmp", "issue:7")
        self.assertEqual(code, 0)
        self.assertEqual(out, f"AGENT_TAB OK swe-9 swe-9 {PANE} <- issue #7\n")
        self.assertGreaterEqual(f.first("agent", "start"), 15)
        self.assertEqual(f.count("agent", "start"), 1)
        self.assertEqual(f.count("tab", "close"), 0)

    def test_busy_12s_then_ok(self):
        # agent start busy for 12 s (more than the old 10 tries): success
        f = FakeHerdr(lambda t: BUSY if t < 12 else OK)
        out, code = run(f, "swe-9", "swe-9", "/tmp", "issue:7")
        self.assertEqual(code, 0)
        self.assertEqual(out, f"AGENT_TAB OK swe-9 swe-9 {PANE} <- issue #7\n")
        self.assertGreater(f.count("agent", "start"), 1)
        self.assertEqual(f.count("tab", "close"), 0)
        self.assertEqual(f.count("agent", "prompt"), 1)

    def test_shell_never_available_no_start(self):
        # wait_shell false until the time limit: no agent start, own tab closed, diag has names only
        git = "git --no-optional-locks status --porcelain"
        f = FakeHerdr([], lambda t: proc(SH, 200, names={SH: "fish", 200: git}))
        out, code = run(f, "swe-9", "swe-9", "/tmp", "issue:7")
        self.assertEqual(out, "")
        self.assertTrue(str(code).startswith(f"AGENT_TAB FAIL agent not ready in {PANE}: shell not available after 90 s"), code)
        self.assertIn(f"shell_pid={SH} foreground_process_group_id={SH} foreground=fish,git;", code)
        self.assertNotIn("status", code)
        self.assertNotIn("porcelain", code)
        self.assertEqual(f.count("agent", "start"), 0)
        self.assertEqual([c for c in f.calls if c[:2] == ("tab", "close")], [("tab", "close", TAB)])
        self.assertGreaterEqual(f.clock.t, at.READY_WAIT)
        self.assertLess(f.clock.t, at.READY_WAIT + 2)

    def test_no_start_before_stable(self):
        # agent start only after STABLE available samples in a row, also on the retries after busy
        f = FakeHerdr([BUSY, OK], [proc(SH), proc(SH), proc(SH), proc(SH, 200), proc(SH), proc(SH), proc(SH)])
        out, code = run(f, "swe-9", "swe-9", "/tmp")
        self.assertEqual(code, 0)
        kinds = [c[:2] for c in f.calls]
        starts = [i for i, k in enumerate(kinds) if k == ("agent", "start")]
        self.assertEqual(len(starts), 2)
        for i in starts:
            self.assertEqual(kinds[i - at.STABLE:i], [("pane", "process-info")] * at.STABLE)
        self.assertEqual(f.count("pane", "process-info"), 7)

    def test_shell_available_rules(self):
        at.herdr = FakeHerdr([], [proc(SH), proc(SH, 300), proc(SH, pgid=400), {"error": {"code": "x"}}])
        self.assertTrue(at.shell_available(PANE))
        self.assertFalse(at.shell_available(PANE))
        self.assertFalse(at.shell_available(PANE))
        self.assertFalse(at.shell_available(PANE))

    def test_busy_until_limit_closes_own_tab(self):
        f = FakeHerdr(lambda t: BUSY)
        out, code = run(f, "swe-9", "swe-9", "/tmp", "issue:7")
        self.assertEqual(out, "")
        self.assertTrue(str(code).startswith(f"AGENT_TAB FAIL agent not ready in {PANE}: {BUSY['error']}"), code)
        self.assertIn(" tries in 90 s); shell_pid=100 foreground_process_group_id=100 foreground=fish;", code)
        self.assertTrue(code.endswith(f"; closed tab {TAB}"), code)
        self.assertGreater(f.count("agent", "start"), 10)
        self.assertGreaterEqual(f.clock.t, at.READY_WAIT)
        self.assertLess(f.clock.t, at.READY_WAIT + 3)
        closes = [c for c in f.calls if c[:2] == ("tab", "close")]
        self.assertEqual(closes, [("tab", "close", TAB)])
        self.assertEqual(f.count("agent", "prompt"), 0)

    def test_name_taken_closes_own_tab(self):
        f = FakeHerdr([TAKEN])
        out, code = run(f, "swe-9", "swe-9", "/tmp")
        self.assertTrue(str(code).startswith("AGENT_TAB FAIL agent name swe-9 taken"), code)
        self.assertEqual([c for c in f.calls if c[:2] == ("tab", "close")], [("tab", "close", TAB)])
        self.assertEqual(f.count("agent", "start"), 1)

    def test_tab_create_fails_closes_nothing(self):
        f = FakeHerdr([])
        f_call = f.__call__

        def fake(*a, check=True):
            if a[:2] == ("tab", "create"):
                f.calls.append(a)
                raise at.Fail("herdr tab create: {'code': 'bad'}")
            return f_call(*a, check=check)
        out, code = run(fake, "swe-9", "swe-9", "/tmp")
        self.assertTrue(str(code).startswith("AGENT_TAB FAIL herdr tab create"), code)
        self.assertEqual(f.count("tab", "close"), 0)

    def test_handoff_output_unchanged(self):
        f = FakeHerdr([OK])
        out, code = run(f, "review", "nf-review", "/tmp", str(TOOL), "--", "--disallowedTools", "Edit")
        self.assertEqual(code, 0)
        self.assertEqual(out, f"AGENT_TAB OK review nf-review {PANE} <- {TOOL}\n")
        start = next(c for c in f.calls if c[:2] == ("agent", "start"))
        self.assertEqual(start[-3:], ("--", "--disallowedTools", "Edit"))
        self.assertIn(("agent", "prompt", PANE, f"請執行 {TOOL}"), f.calls)

    def test_trust_dialog(self):
        # agent start times out on the trust dialog: keys sent, agent wait succeeds, prompt sent
        class Trust(FakeHerdr):
            def __call__(self, *a, check=True):
                if a[:2] == ("pane", "read"):
                    self.calls.append(a)
                    return {"result": {"text": "Do you trust the files in this folder?"}}
                return super().__call__(*a, check=check)
        f = Trust([{"error": {"code": "agent_not_ready", "message": "timeout"}}])
        out, code = run(f, "swe-9", "swe-9", "/tmp", "issue:7")
        self.assertEqual(code, 0)
        self.assertIn(("pane", "send-keys", PANE, "down"), f.calls)
        self.assertIn(("pane", "send-keys", PANE, "enter"), f.calls)
        self.assertEqual(f.count("tab", "close"), 0)


class ResumeGuard(unittest.TestCase):
    """--resume of a session that already runs in another pane is refused before a tab opens."""

    def setUp(self):
        self.orig = at.herdr
        listing = {"result": {"agents": [{"pane_id": "w1A:pX", "agent_session": {"value": "sid-1"}}]}}
        at.herdr = lambda *a, check=True: listing if a[:2] == ("agent", "list") else self.fail(f"unexpected herdr {a}")

    def tearDown(self):
        at.herdr = self.orig

    def test_running_session_found(self):
        self.assertEqual(at.resumed_elsewhere(["--resume", "sid-1"]), "w1A:pX")

    def test_other_session_or_no_resume(self):
        self.assertIsNone(at.resumed_elsewhere(["--resume", "sid-2"]))
        self.assertIsNone(at.resumed_elsewhere([]))


if __name__ == "__main__":
    unittest.main(verbosity=2)
