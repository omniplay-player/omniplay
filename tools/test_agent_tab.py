#!/usr/bin/env python3
"""Tests of tools/agent_tab.py with a fake herdr (no tab is opened).

  python3 -I tools/test_agent_tab.py
"""
import contextlib
import importlib.util
import io
import sys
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


def proc(*pids, pgid=SH):
    return {"result": {"process_info": {"shell_pid": SH, "foreground_process_group_id": pgid,
                                        "foreground_processes": [{"pid": p, "name": "fish"} for p in pids]}}}


class FakeHerdr:
    def __init__(self, starts, procs=None):
        self.starts = list(starts)
        self.procs = list(procs or [])
        self.calls = []

    def __call__(self, *a, check=True):
        self.calls.append(a)
        if a[:2] == ("tab", "create"):
            out = CREATED
        elif a[:2] == ("pane", "process-info"):
            out = self.procs.pop(0) if self.procs else proc(SH)
        elif a[:2] == ("agent", "start"):
            out = self.starts.pop(0)
        else:
            out = {"result": {"type": "ok"}}
        if check and "error" in out:
            raise at.Fail(f"herdr {' '.join(a[:2])}: {out['error']}")
        return out

    def count(self, *prefix):
        return sum(1 for c in self.calls if c[:len(prefix)] == prefix)


def run(fake, *args):
    at.herdr = fake
    at.time.sleep = lambda s: None
    sys.argv = ["agent_tab.py", *args]
    out, code = io.StringIO(), 0
    with contextlib.redirect_stdout(out):
        try:
            at.main()
        except SystemExit as e:
            code = e.code
    return out.getvalue(), code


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

    def test_shell_available_rules(self):
        at.herdr = FakeHerdr([], [proc(SH), proc(SH, 300), proc(SH, pgid=400), {"error": {"code": "x"}}])
        self.assertTrue(at.shell_available(PANE))
        self.assertFalse(at.shell_available(PANE))
        self.assertFalse(at.shell_available(PANE))
        self.assertFalse(at.shell_available(PANE))

    def test_busy_until_limit_closes_own_tab(self):
        f = FakeHerdr([BUSY] * at.START_TRIES)
        out, code = run(f, "swe-9", "swe-9", "/tmp", "issue:7")
        self.assertEqual(out, "")
        self.assertTrue(str(code).startswith("AGENT_TAB FAIL agent not ready in"), code)
        self.assertIn(f"closed tab {TAB}", code)
        self.assertEqual(f.count("agent", "start"), at.START_TRIES)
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


if __name__ == "__main__":
    unittest.main(verbosity=2)
