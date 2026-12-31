#!/usr/bin/env python3
"""Tests of tools/patrol.py (issue #212). Uses made-up `herdr agent list` rows; runs no herdr, gh
or ps, and changes no file.

  python3 -I tools/test_patrol.py"""
import contextlib
import importlib.util
import io
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parent.parent
spec = importlib.util.spec_from_file_location("patrol", ROOT / "tools/patrol.py")
patrol = importlib.util.module_from_spec(spec)
spec.loader.exec_module(patrol)  # main() runs only as a script

ROLES = {"coordinator": "w1A:p2", "lead": "w1A:p8", "pm": "w1A:p9", "platform": "w1A:pC", "qa": "w1A:pD"}
MAIN = "/home/u/Projects/netflix-linux-poc/netflix-linux-poc"
WT = "/home/u/Projects/netflix-linux-poc/wt"


def setUpModule():
    p = mock.patch.object(patrol.time, "sleep")  # no real wait before the second try of a remote herdr
    p.start()
    unittest.addModuleCleanup(p.stop)
    tmp = tempfile.TemporaryDirectory()  # never the real slots of tools/review_run.py
    unittest.addModuleCleanup(tmp.cleanup)
    e = mock.patch.dict(os.environ, {"NF_CRED_TEST_DIR": tmp.name})  # never the real records of tools/cred_browser.py
    e.start()
    unittest.addModuleCleanup(e.stop)
    r = mock.patch.object(patrol.review_run, "RUNS", Path(tmp.name))
    r.start()
    unittest.addModuleCleanup(r.stop)
    q = mock.patch.object(patrol.qa_run, "RUNS", Path(tmp.name) / "qa-runs")  # never the real slot of tools/qa_run.py
    q.start()
    unittest.addModuleCleanup(q.stop)
    s = mock.patch.object(patrol.swe_run, "RUNS", Path(tmp.name) / "swe-runs")  # never the real slots of tools/swe_run.py
    s.start()
    unittest.addModuleCleanup(s.stop)


def ag(pane, status="idle", name=None, cwd=MAIN, agent="claude", ws=None):
    return {"pane_id": pane, "workspace_id": ws or pane.split(":")[0], "name": name, "agent_status": status,
            "cwd": cwd, "foreground_cwd": cwd, "agent": agent}


def run(agents, pending=("A-1",), roles=ROLES):
    mine, lead, swe = patrol.classify(agents, roles)
    found, _ = patrol.evaluate(mine, lead, swe, list(pending), roles)
    return found, lead, swe


def kinds(found):
    return [f.split()[0] for f in found]


class Lead(unittest.TestCase):
    def test_nameless_idle_lead_gives_underused(self):
        found, lead, _ = run([ag("w1A:p8", "idle", agent="codex"), ag("w1A:pC", "working")])
        self.assertEqual(lead["pane_id"], "w1A:p8")
        self.assertEqual(kinds(found), ["UNDERUSED"])
        self.assertIn("swe 0/2", found[0])

    def test_nameless_done_lead_gives_stall_when_nobody_works(self):
        found, _, _ = run([ag("w1A:p8", "done"), ag("w1A:p9", "done")])
        self.assertEqual(kinds(found), ["UNDERUSED", "STALL"])

    def test_working_lead_no_report(self):
        found, _, _ = run([ag("w1A:p8", "working")])
        self.assertEqual(found, [])

    def test_rows_without_name_key(self):
        # herdr leaves the "name" key out for unnamed agents.
        rows = [ag("w1A:p8", "idle"), ag("w1A:pAM", "working", cwd=f"{WT}/P2-swe-115/netflix-linux-poc")]
        for r in rows:
            del r["name"]
        found, lead, swe = run(rows)
        self.assertEqual(lead["pane_id"], "w1A:p8")
        self.assertEqual(len(swe), 1)
        self.assertEqual(kinds(found), ["UNDERUSED"])

    def test_name_does_not_decide_the_lead(self):
        # A pane named nf-lead outside the roles.json pane is not the lead.
        found, lead, _ = run([ag("w1A:p8", "working"), ag("w1A:pX", "idle", name="nf-lead")])
        self.assertEqual(lead["pane_id"], "w1A:p8")
        self.assertEqual(found, [])

    def test_lead_missing(self):
        found, lead, _ = run([ag("w1A:pC", "working")])
        self.assertIsNone(lead)
        self.assertEqual(kinds(found), ["NO-LEAD"])
        self.assertIn("w1A:p8", found[0])

    def test_lead_pane_with_plain_shell_is_missing(self):
        found, lead, _ = run([ag("w1A:p8", "idle", agent=None)])
        self.assertIsNone(lead)
        self.assertEqual(kinds(found), ["NO-LEAD"])

    def test_lead_in_another_workspace(self):
        # Same pane id in another workspace does not count; a roles pane outside w1A is reported.
        found, lead, _ = run([ag("w7:p8", "idle", ws="w7")])
        self.assertIsNone(lead)
        found, lead, _ = run([ag("w7:p8", "idle")], roles=dict(ROLES, lead="w7:p8"))
        self.assertIsNone(lead)
        self.assertIn("not in workspace w1A", found[0])

    def test_no_pending_no_report(self):
        found, _, _ = run([ag("w1A:p8", "idle")], pending=())
        self.assertEqual(found, [])


class Swe(unittest.TestCase):
    def test_by_name_and_by_worktree(self):
        agents = [ag("w1A:p8", "idle"),
                  ag("w1A:pAP", "working", name="swe-117", cwd=f"{WT}/M5-swe-117/netflix-linux-poc"),
                  ag("w1A:pAM", "working", cwd=f"{WT}/DEF-DSN-MULTIMAP-swe-119/netflix-linux-poc")]
        found, _, swe = run(agents)
        self.assertEqual(sorted(a["pane_id"] for a in swe), ["w1A:pAM", "w1A:pAP"])
        self.assertEqual(found, [])  # 2 of 2 slots used

    def test_nf_prefix_name(self):
        _, _, swe = run([ag("w1A:p8"), ag("w1A:pQ", name="nf-swe-12")])
        self.assertEqual(len(swe), 1)

    def test_waiting_for_review_holds_a_slot(self):
        agents = [ag("w1A:p8", "idle"),
                  ag("w1A:pAP", "idle", name="swe-117"),
                  ag("w1A:pAM", "done", cwd=f"{WT}/P2-swe-115/netflix-linux-poc")]
        found, _, swe = run(agents)
        self.assertEqual(len(swe), 2)
        self.assertNotIn("UNDERUSED", kinds(found))

    def test_one_per_pane(self):
        row = ag("w1A:pAP", "working", name="swe-117", cwd=f"{WT}/M5-swe-117/netflix-linux-poc")
        found, _, swe = run([ag("w1A:p8", "idle"), row, dict(row)])
        self.assertEqual(len(swe), 1)
        self.assertIn("swe 1/2", found[0])

    def test_plain_shell_in_worktree_not_counted(self):
        found, _, swe = run([ag("w1A:p8", "idle"), ag("w1A:pS", "idle", agent=None, cwd=f"{WT}/M5-swe-117/netflix-linux-poc")])
        self.assertEqual(swe, [])
        self.assertIn("swe 0/2", found[0])

    def test_other_workspace_not_counted(self):
        found, _, swe = run([ag("w1A:p8", "idle"), ag("w7:p2D", "working", name="swe-3", ws="w7"),
                             ag("w7:p2E", "working", cwd=f"{WT}/X-swe-9/netflix-linux-poc", ws="w7")])
        self.assertEqual(swe, [])
        self.assertIn("swe 0/2", found[0])

    def test_not_swe(self):
        for a in (ag("w1A:pR", name="nf-review"), ag("w1A:pR", cwd=f"{WT}/platform-merge/netflix-linux-poc"),
                  ag("w1A:pR", name="answer-1"), ag("w1A:pR", cwd=f"{WT}/swe-notes")):
            self.assertFalse(patrol.is_swe(a), a)

    def test_lead_pane_never_counts_as_swe(self):
        _, _, swe = run([ag("w1A:p8", "idle", cwd=f"{WT}/M5-swe-117/netflix-linux-poc")])
        self.assertEqual(swe, [])


class Cap(unittest.TestCase):
    def test_cap_is_two(self):
        self.assertEqual(patrol.CAP, 2)

    def test_urgent_adds_no_slot(self):
        # evaluate() has no flags input: agent:urgent cannot change the cap.
        agents = [ag("w1A:p8", "idle"), ag("w1A:pAP", "idle", name="swe-117"), ag("w1A:pAQ", "idle", name="swe-118")]
        found, _, _ = run(agents)
        self.assertNotIn("UNDERUSED", kinds(found))

    def test_one_swe_is_underused(self):
        found, _, _ = run([ag("w1A:p8", "done"), ag("w1A:pAP", "working", name="swe-117")])
        self.assertEqual(kinds(found), ["UNDERUSED"])
        self.assertIn("swe 1/2", found[0])


class Kept(unittest.TestCase):
    def test_blocked_uses_role_name_when_name_is_null(self):
        found, _, _ = run([ag("w1A:p8", "working"), ag("w1A:p9", "blocked"),
                           ag("w1A:pAM", "blocked", cwd=f"{WT}/P2-swe-115/netflix-linux-poc")])
        self.assertEqual(found, ["BLOCKED w1A:p9 pm", "BLOCKED w1A:pAM swe"])

    def test_blocked_named(self):
        found, _, _ = run([ag("w1A:p8", "working"), ag("w1A:pD", "blocked", name="nf-qa")])
        self.assertEqual(found, ["BLOCKED w1A:pD nf-qa"])


def fresh(**env):
    """patrol.py loaded again with `env` set."""
    with mock.patch.dict(os.environ, env):
        m = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(m)
        return m


class Machine(unittest.TestCase):
    """TD-WIN-TOOLFIX: another workspace, Windows paths, a default encoding that is not UTF-8."""

    def test_workspace_from_env(self):
        with mock.patch.dict(os.environ):
            os.environ.pop("NF_WORKSPACE", None)
            self.assertEqual(fresh().WS, "w1A")
        self.assertEqual(fresh(NF_WORKSPACE="w3").WS, "w3")

    def test_windows_worktree_is_swe(self):
        for cwd in ("D:\\p\\wt\\M5-swe-117", "D:\\p\\wt\\UX-design-3\\src", "D:/p/wt/M5-swe-117"):
            self.assertTrue(patrol.is_swe(ag("w1A:pR", cwd=cwd)), cwd)
        for cwd in ("D:\\p\\wt\\platform-merge", "D:\\p\\wt\\swe-notes", "D:\\p\\M5-swe-117"):
            self.assertFalse(patrol.is_swe(ag("w1A:pR", cwd=cwd)), cwd)

    def test_roles_and_backlog_are_utf8(self):
        class Cp1252Path(type(Path())):
            def read_text(self, encoding=None, errors=None):
                return super().read_text(encoding or "cp1252", errors)
        with tempfile.TemporaryDirectory() as d:
            t = Path(d)
            (t / "roles.json").write_bytes('{"lead": "面板"}'.encode("utf-8"))
            (t / "tasks").mkdir()
            (t / "tasks/backlog.md").write_bytes("| A-1 | 中文摘要 ✓ | Pending |\n".encode("utf-8"))
            with mock.patch.object(patrol, "Path", Cp1252Path):
                self.assertEqual(patrol.load_roles(t / "roles.json"), {"lead": "面板"})
            with mock.patch.object(patrol, "ROOT", Cp1252Path(t)):
                self.assertEqual(patrol.backlog_pending(set()), ["A-1"])
            self.assertEqual(fresh(NF_ROLES_FILE=str(t / "roles.json")).load_roles(), {"lead": "面板"})


class Lease(unittest.TestCase):
    def test_both_services_both_slots(self):
        """LEASE-2WAY (#229): blocks and unreleased licenses of both slots of both services."""
        status = "\n".join([
            "holder: USER-DSN w1A:pBD since 2026-12-16 10:00:00 expires 12:00",
            "UNRELEASED: A ended",
            "disney holder: USER-DSN w1A:pBD since 2026-12-16 10:00:00 expires 12:00 (EXPIRED)",
            "disney UNRELEASED: B ended",
            "trial: on",
            "trial holder: QA-T w1A:p8 since 2026-12-16 10:00:00 expires 10:30 runs 1",
            "trial BLOCKED: E123 at 10:10:00; lead may clear after 10:20:00: x",
            "trial UNRELEASED: y",
            "disney trial: on",
            "disney trial BLOCKED: Quota at 10:10:00; lead may clear after 10:20:00: z",
            "disney trial UNRELEASED: w",
            "disney trial running: QA-D w1A:p8 pid 1 since 2026-12-16 10:00:00",
        ])
        self.assertEqual([l.split(":")[0] for l in patrol.lease_alerts(status)],
                         ["LEASE UNRELEASED", "LEASE disney holder", "LEASE disney UNRELEASED", "LEASE trial BLOCKED",
                          "LEASE trial UNRELEASED", "LEASE disney trial BLOCKED", "LEASE disney trial UNRELEASED"])


class Windows(unittest.TestCase):
    """TD-WIN-TOOLFIX2: main() runs to the end without ps, /proc and os.getuid. herdr, gh and the other
    tools are faked; nothing is sent."""

    def test_main_on_windows(self):
        calls = []

        def fake(cmd, **kw):
            calls.append(cmd)
            if cmd[:3] == ["herdr", "agent", "list"]:
                out = json.dumps({"result": {"agents": [ag("w1A:pX", "working")]}})
            elif cmd[0] == "gh":
                out = "[]"
            else:  # nflease.py status, agent_close.py --candidates: run by this interpreter
                self.assertEqual(cmd[:2], [sys.executable, "-I"], cmd)
                out = ""
            return subprocess.CompletedProcess(cmd, 0, out, "")

        out, err = io.TextIOWrapper(io.BytesIO(), "utf-8"), io.TextIOWrapper(io.BytesIO(), "utf-8")
        with mock.patch.object(patrol.sys, "platform", "win32"), mock.patch.object(patrol.subprocess, "run", fake), \
                mock.patch.object(patrol, "load_roles", lambda: ROLES), \
                mock.patch.object(patrol, "backlog_pending", lambda held: []), \
                contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            patrol.main()
            out.flush()
            err.flush()
        self.assertIn("NO-LEAD w1A:p8", out.buffer.getvalue().decode("utf-8"))
        self.assertIn("HUNG check is off on Windows", err.buffer.getvalue().decode("utf-8"))
        self.assertFalse([c for c in calls if c[0] == "ps"])


ROLES2 = dict(ROLES, **{"platform-merge": "w1A:pX3", "coordinator": "w1A:pCP"})
NOW = 1_000_000.0


def facts(**kw):
    f = {"roles": ROLES2, "merge": [], "review": [], "release_due": False, "local_ready": 0, "swe_count": 2,
         "ready_py": 0, "swe_py": 2, "remote": {}, "inprog": [], "stall": False, "login": []}
    f.update(kw)
    return f


def line(ready, win_lead):
    return {"ready": ready, "win_lead": win_lead, "status": {}}


def st(**kw):
    return {"sent": {}, "idle_since": {}, **kw}


def targets(f, state=None, status="idle", now=NOW):
    got = patrol.plan(f, now, state or st(), lambda t: status)
    return [(t, key[len(f"{t[0]}:{t[1]}:"):]) for key, t, _ in got]


class Act(unittest.TestCase):
    def setUp(self):
        # never read the real watchdog state dir (a real paused-home would change the results)
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        p = mock.patch.object(patrol, "STATE_DIR", Path(tmp.name))
        p.start()
        self.addCleanup(p.stop)

    def test_real_paused_home_does_not_leak(self):
        with tempfile.TemporaryDirectory() as d:
            (Path(d) / "paused-home").write_text("", encoding="utf-8")
            with mock.patch.object(patrol, "STATE_DIR", Path(d)):
                self.assertEqual(targets(facts(merge=[(5, "abc")])), [(("", "w1A:pX3"), "merge")])

    def test_refill_counts_cargo_and_py_apart(self):
        pm = (("", "w1A:p9"), "refill-local")
        cp = (("", "w1A:pCP"), "dispatch-local")
        # cargo full, py has 1 free slot and 0 ready: remind pm
        self.assertEqual(targets(facts(local_ready=0, swe_count=2, swe_py=1, ready_py=0)), [pm])
        # cargo full, py 1 free and 1 ready: dispatch, no refill
        self.assertEqual(targets(facts(local_ready=0, swe_count=2, swe_py=1, ready_py=1)), [cp])
        # cargo and py ready both cover the free slots: no refill
        self.assertEqual(targets(facts(local_ready=2, swe_count=0, swe_py=0, ready_py=2)), [cp])
        self.assertEqual(targets(facts(local_ready=0, swe_count=2, swe_py=2, ready_py=0)), [])
        # cargo has 1 free slot and 0 ready, py full: remind pm
        self.assertEqual(targets(facts(local_ready=0, swe_count=1, swe_py=2)), [pm])

    def test_py_swe_counted_by_queue_role(self):
        with tempfile.TemporaryDirectory() as d:
            q = Path(d) / "q.md"
            rows = [("A-PY", "py"), ("B-CARGO", "swe"), ("D-DOC", "designer（只有文件）"), ("E-PYDOC", "py（文件）"),
                    ("F-PYSLOT", "py（名額）"), ("G-DDOC", "design（只有文件）"), ("H-DLEAD", "design（加 swe，lead 定）")]
            q.write_text("| 順序 | TaskID | 角色 | 主要檔案 | 狀態 | issue | 前提 |\n|---|---|---|---|---|---|---|\n"
                         + "".join(f"| {i} | {t} | {r} | x | ready | #{i} | — |\n" for i, (t, r) in enumerate(rows, 1)), encoding="utf-8")
            wt = lambda t: {"cwd": f"/h/wt/{t}-swe-1/netflix-linux-poc"}
            swe = [wt("A-PY"), wt("B-CARGO"), wt("D-DOC"), wt("E-PYDOC"), wt("NOT-IN-QUEUE")]
            self.assertEqual(patrol.count_py_swe(swe, q), (2, 1))
            self.assertEqual(patrol.queue_ready_py(q), 3)       # py, py（文件）, py（名額）
            self.assertEqual(patrol.queue_ready(q), 5)          # docs-only rows excluded
            self.assertEqual([patrol.slot_kind(r) for _, r in rows], ["py", "cargo", "none", "py", "py", "none", "cargo"])

    def test_each_row_prompts_its_role(self):
        self.assertEqual(targets(facts(merge=[(5, "abc")])), [(("", "w1A:pX3"), "merge")])
        self.assertEqual(targets(facts(review=[6])), [(("", "w1A:pC"), "review")])
        self.assertEqual(targets(facts(release_due=True)), [(("", "w1A:pX3"), "release")])
        self.assertEqual(targets(facts(local_ready=1, swe_count=1)), [(("", "w1A:pCP"), "dispatch-local")])
        self.assertEqual(targets(facts(local_ready=1, swe_count=2)), [])
        self.assertEqual(targets(facts(remote={"home": line(1, "w9:p1")})), [(("home", "w9:p1"), "dispatch-home")])
        self.assertEqual(targets(facts(stall=True)), [(("", "w1A:p8"), "stall")])
        self.assertEqual(targets(facts(login=["w1A:p3"])), [(("", "w1A:p8"), "login-w1A:p3")])

    def test_refill_local_prompts_pm(self):
        pm = (("", "w1A:p9"), "refill-local")
        self.assertEqual(targets(facts(local_ready=0, swe_count=1)), [pm])
        self.assertEqual(targets(facts(local_ready=1, swe_count=0)), [(("", "w1A:pCP"), "dispatch-local"), pm])
        self.assertEqual(targets(facts(local_ready=1, swe_count=1)), [(("", "w1A:pCP"), "dispatch-local")])
        self.assertEqual(targets(facts(local_ready=0, swe_count=2)), [])
        f = facts(local_ready=0, swe_count=1)
        self.assertEqual(targets(f, st(sent={":w1A:p9:refill-local": NOW - 14 * 60})), [])
        self.assertEqual(targets(f, st(sent={":w1A:p9:refill-local": NOW - 16 * 60})), [pm])
        self.assertEqual(targets(f, status="working"), [])

    def test_text_names_the_prs(self):
        got = patrol.plan(facts(merge=[(5, "abc123def")]), NOW, st(), lambda t: "idle")
        self.assertIn("#5", got[0][2])
        self.assertIn("abc123def", got[0][2])

    def test_swe_idle_10_min(self):
        f = facts(inprog=[(7, "w1A:pS")])
        self.assertEqual(targets(f), [])
        self.assertEqual(targets(f, st(idle_since={"w1A:pS": NOW - 599})), [])
        self.assertEqual(targets(f, st(idle_since={"w1A:pS": NOW - 601})), [(("", "w1A:pS"), "resume-7")])
        got = patrol.plan(f, NOW, st(idle_since={"w1A:pS": NOW - 601}), lambda t: "idle")
        self.assertIn("issue #7", got[0][2])

    def test_working_or_blocked_pane_gets_nothing(self):
        for status in ("working", "blocked", None):
            self.assertEqual(targets(facts(merge=[(5, "abc")], review=[6]), status=status), [])
        self.assertEqual(len(targets(facts(merge=[(5, "abc")]), status="done")), 1)

    def test_cooldown_15_min(self):
        f = facts(merge=[(5, "abc")])
        state = st(sent={":w1A:pX3:merge": NOW - 14 * 60})
        self.assertEqual(targets(f, state), [])
        state = st(sent={":w1A:pX3:merge": NOW - 16 * 60})
        self.assertEqual(len(targets(f, state)), 1)

    def test_queue_ready_counts_ready_rows(self):
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "q.md"
            p.write_text(encoding="utf-8", data="| 順序 | TaskID | 角色 | 主要檔案 | 狀態 | issue | 前提 |\n|---|---|---|---|---|---|---|\n"
                         "| 1 | A | swe | x | Merged（abc） | #1 | — |\n| 2 | B | swe | x | ready（急） | #2 | — |\n"
                         "| 3 | C | py | x | ready | #3 | — |\n")
            self.assertEqual(patrol.queue_ready(p), 2)
            self.assertEqual(patrol.queue_ready(Path(d) / "none.md"), 0)

    def test_paused_home_stops_home_rows_only(self):
        f = facts(remote={"home": line(1, "w9:p1")}, merge=[(5, "abc")])
        with tempfile.TemporaryDirectory() as d, mock.patch.object(patrol, "STATE_DIR", Path(d)):
            self.assertEqual(len(targets(f)), 2)
            (Path(d) / "paused-home").write_text("", encoding="utf-8")
            self.assertEqual(targets(f), [(("", "w1A:pX3"), "merge")])

    def test_paused_home_skips_home_reads(self):
        calls = []

        def fake(cmd, timeout=60):
            calls.append(cmd)
            if cmd[0] == "herdr" and "prompt" in cmd:
                return ""
            if cmd[0] == "herdr" and "read" in cmd:
                return ""
            raise RuntimeError("down")

        with tempfile.TemporaryDirectory() as d, mock.patch.object(patrol, "sh", fake), \
                mock.patch.object(patrol, "STATE_DIR", Path(d)), mock.patch.object(patrol, "queue_ready", lambda p: 1), \
                mock.patch.object(patrol, "REMOTE_LINES", patrol.REMOTE_LINES[:1]), \
                contextlib.redirect_stderr(io.StringIO()) as err:
            (Path(d) / "paused-home").write_text("", encoding="utf-8")
            patrol.run_act(ROLES2, [ag("w1A:pCP", "idle")], [], now=NOW)
        self.assertFalse([c for c in calls if "--machine" in c])
        self.assertNotIn("home", err.getvalue())

    def _pane_read_fails(self, listed):
        def fake(cmd, timeout=60):
            if cmd[:3] == ["herdr", "pane", "read"]:
                raise RuntimeError("herdr pane read exit 1")
            if cmd[:3] == ["herdr", "pane", "list"]:
                return json.dumps({"result": {"panes": [{"pane_id": p} for p in listed]}})
            if cmd[0] == "herdr" or "pr_queue.py" in " ".join(cmd):
                return ""
            if "ready-to-merge" in cmd:
                return ""
            raise RuntimeError("down")

        agents = [ag("w1A:p14T", "done")]
        with tempfile.TemporaryDirectory() as d, mock.patch.object(patrol, "sh", fake), \
                mock.patch.object(patrol, "STATE_DIR", Path(d)), mock.patch.object(patrol, "queue_ready", lambda p: 0), \
                contextlib.redirect_stderr(io.StringIO()) as err, contextlib.redirect_stdout(io.StringIO()) as out:
            patrol.run_act(ROLES2, agents, [], now=NOW)
        return err.getvalue(), out.getvalue()

    def test_pane_closed_during_read_is_not_an_error(self):
        err, out = self._pane_read_fails([])
        self.assertNotIn("pane read", err)
        self.assertIn("pane gone w1A:p14T", out)

    def test_pane_still_listed_read_failure_is_an_error(self):
        err, _ = self._pane_read_fails(["w1A:p14T"])
        self.assertIn("pane read w1A:p14T", err)

    def test_heartbeat_stale(self):
        with tempfile.TemporaryDirectory() as d:
            self.assertIn("WATCHDOG-STALE", patrol.heartbeat_stale(d=d))
            hb = Path(d) / "heartbeat"
            hb.write_text("x", encoding="utf-8")
            t = hb.stat().st_mtime
            self.assertIsNone(patrol.heartbeat_stale(now=t + 14 * 60, d=d))
            self.assertIn("WATCHDOG-STALE 16 min", patrol.heartbeat_stale(now=t + 16 * 60, d=d))

    def test_run_act_with_fake_gh_and_herdr(self):
        """End to end with fake gh and herdr: a ready PR prompts platform-merge, the second run is in cooldown."""
        sent = []

        def fake(cmd, timeout=60):
            if cmd[0] == "herdr" and "prompt" in cmd:
                sent.append((cmd[:-1], cmd[-1]))
                return ""
            if cmd[0] == "herdr" and "read" in cmd:
                return "all good"
            if cmd[0] == "herdr" and "agent" in cmd:
                raise RuntimeError("no home")
            if "ready-to-merge" in cmd:
                return "5 abc123def\n"
            if cmd[-1] == "list" and "pr_queue.py" in cmd[-2]:
                return ""
            raise RuntimeError("gh down")

        agents = [ag("w1A:pX3", "idle"), ag("w1A:pC", "working")]
        with tempfile.TemporaryDirectory() as d, mock.patch.object(patrol, "sh", fake), \
                mock.patch.object(patrol, "STATE_DIR", Path(d)), contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(patrol.run_act(ROLES2, agents, [], now=NOW), 1)   # gh failed: exit 1, others still ran
            self.assertEqual([c for c, _ in sent], [["herdr", "agent", "prompt", "w1A:pX3"]])
            self.assertTrue((Path(d) / "heartbeat").exists())
            patrol.run_act(ROLES2, agents, [], now=NOW + 60)
            self.assertEqual(len(sent), 1)


class Reboot(unittest.TestCase):
    B = 1_000_000

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        p = mock.patch.object(patrol, "STATE_DIR", Path(tmp.name))
        p.start()
        self.addCleanup(p.stop)
        self.dir = Path(tmp.name)

    def plan(self, state, now, local, home=None, hb=None):
        return patrol.boot_plan(now, state, self.B, self.B - 600 if hb is None else hb, local, {"home": home} if home else {})

    def test_idle_panes_prompted_working_not(self):
        got = self.plan({}, self.B + 200, {"w1A:p1": "idle", "w1A:p2": "working", "w1A:p3": "done"})
        self.assertEqual([k for k, _, _ in got], [":w1A:p1", ":w1A:p3"])
        self.assertTrue(all(t == patrol.BOOT_TEXT for _, _, t in got))

    def test_second_round_same_btime_sends_nothing(self):
        st = {}
        for key, _, _ in self.plan(st, self.B + 200, {"w1A:p1": "idle"}):
            st["boot"]["done"].append(key)
        self.assertEqual(self.plan(st, self.B + 800, {"w1A:p1": "idle"}, hb=self.B + 300), [])

    def test_uptime_below_120_sends_nothing_then_next_round_sends(self):
        st = {}
        self.assertEqual(self.plan(st, self.B + 119, {"w1A:p1": "idle"}), [])
        # the heartbeat was rewritten in that round, the event must survive
        self.assertEqual(len(self.plan(st, self.B + 300, {"w1A:p1": "idle"}, hb=self.B + 119)), 1)

    def test_no_event_when_heartbeat_newer_than_boot_or_missing(self):
        idle = {"w1A:p1": "idle"}
        self.assertEqual(patrol.boot_plan(self.B + 200, {}, self.B, self.B + 50, idle, {}), [])
        self.assertEqual(patrol.boot_plan(self.B + 200, {}, self.B, None, idle, {}), [])
        self.assertEqual(patrol.boot_plan(self.B + 200, {}, None, self.B - 5, idle, {}), [])

    def test_paused_home_gets_nothing(self):
        (self.dir / "paused-home").write_text("", encoding="utf-8")
        got = self.plan({}, self.B + 200, {"w1A:p1": "idle"}, {"p9": "idle"})
        self.assertEqual([t for _, t, _ in got], [("", "w1A:p1")])
        (self.dir / "paused-home").unlink()
        got = self.plan({}, self.B + 200, {"w1A:p1": "idle"}, {"p9": "idle"})
        self.assertEqual([t for _, t, _ in got], [("", "w1A:p1"), ("home", "p9")])

    def test_same_pane_id_on_two_machines(self):
        got = patrol.boot_plan(self.B + 200, {}, self.B, self.B - 600, {}, {"home": {"p9": "idle"}, "x1": {"p9": "done"}})
        self.assertEqual([(k, t) for k, t, _ in got], [("home:p9", ("home", "p9")), ("x1:p9", ("x1", "p9"))])
        (self.dir / "paused-x1").write_text("", encoding="utf-8")
        got = patrol.boot_plan(self.B + 200, {}, self.B, self.B - 600, {}, {"home": {"p9": "idle"}, "x1": {"p9": "done"}})
        self.assertEqual([t for _, t, _ in got], [("home", "p9")])

    def test_read_btime(self):
        f = self.dir / "stat"
        f.write_text("cpu 1 2\nbtime 1234\n", encoding="utf-8")
        self.assertEqual(patrol.read_btime(f), 1234)
        self.assertIsNone(patrol.read_btime(self.dir / "none"))

    def test_run_act_prints_reboot_once(self):
        prompts = []

        def fake(cmd, timeout=60):
            if cmd[:3] == ["herdr", "agent", "prompt"]:
                prompts.append(cmd[3])
            return ""

        (self.dir / "heartbeat").write_text("x", encoding="utf-8")
        b = int((self.dir / "heartbeat").stat().st_mtime) + 100  # booted after the last heartbeat
        agents = [ag("w1A:p1", "idle"), ag("w1A:p2", "working")]
        outs = []
        with mock.patch.object(patrol, "sh", fake), mock.patch.object(patrol, "read_btime", lambda: b), \
                mock.patch.object(patrol, "queue_ready", lambda p: 0), contextlib.redirect_stderr(io.StringIO()):
            for now in (b + 300, b + 400):
                with contextlib.redirect_stdout(io.StringIO()) as out:
                    patrol.run_act(ROLES2, agents, [], now=now)
                outs.append(out.getvalue())
        self.assertIn(f"REBOOT {b} prompted=1", outs[0])
        self.assertEqual(outs[1], "")
        self.assertEqual(prompts, ["w1A:p1"])


class RemoteLines(unittest.TestCase):
    """TD-PATROL-X1 (#939): run_act() with fake herdr and gh, queue files and state in a temp dir."""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.state = self.root / "state"
        self.state.mkdir()
        (self.root / "tasks").mkdir()

    def queue(self, machine, ready):
        (self.root / f"tasks/queue-{machine}.md").write_text(
            "".join(f"| {i} | T-{i} | swe | x | ready | #{i} | — |\n" for i in range(1, ready + 1)), encoding="utf-8")

    WIN_LEAD = {"pane_id": "w1:p1", "name": "win-lead", "agent_status": "idle", "cwd": "C:\\Users\\u\\Projects\\omniplay"}
    OTHER = {"pane_id": "w3:p2", "name": "du-lead", "agent_status": "idle", "cwd": "C:\\Users\\u\\Projects\\treesize"}

    def act(self, down=(), quiet=False, rows=(WIN_LEAD,), btime=None, now=NOW):
        """(remote prompts {machine: (pane, text)}, machines herdr was called for, stderr, local prompts).
        quiet: main and the open PRs have had no change for a long time."""
        prompts, machines, local = {}, set(), []

        def fake(cmd, timeout=60):
            if cmd[:2] == ["herdr", "--machine"]:
                m = cmd[2]
                machines.add(m)
                if m in down:
                    raise RuntimeError("herdr exit 1")
                if "prompt" in cmd:
                    self.assertNotIn(m, prompts)  # one prompt per machine in these tests
                    prompts[m] = (cmd[-2], cmd[-1])
                    return ""
                # the same pane id on each machine; only the machine tells them apart
                return json.dumps({"result": {"agents": list(rows)}})
            if cmd[:3] == ["herdr", "agent", "prompt"]:
                local.append(cmd[-1])
            if cmd[:2] == ["gh", "api"]:
                if not quiet:
                    raise RuntimeError("gh down")
                return json.dumps({"sha": "abc", "commit": {"committer": {"date": "1970-01-01T00:00:00Z"}}})
            if cmd[0] == "gh":
                return "[]"
            return ""

        with mock.patch.object(patrol, "sh", fake), mock.patch.object(patrol, "ROOT", self.root), \
                mock.patch.object(patrol, "STATE_DIR", self.state), mock.patch.object(patrol, "read_btime", lambda: btime), \
                contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()) as err:
            patrol.run_act(ROLES2, [ag("w1A:p8", "idle")], [], now=now)
        return prompts, machines, err.getvalue(), local

    def sent_keys(self):
        return sorted(json.loads((self.state / "state.json").read_text(encoding="utf-8"))["sent"])

    def test_home_paused_x1_ready(self):
        self.queue("home", 3)
        self.queue("x1", 2)
        (self.state / "paused-home").write_text("", encoding="utf-8")
        prompts, machines, err, _ = self.act()
        self.assertEqual(prompts, {"x1": ("w1:p1", "x1 佇列有 2 項 ready。請派工")})
        self.assertEqual(machines, {"x1"})
        self.assertEqual(self.sent_keys(), ["x1:w1:p1:dispatch-x1"])
        self.assertNotIn("home herdr", err)

    def test_both_lines(self):
        self.queue("home", 1)
        self.queue("x1", 2)
        prompts, _, _, _ = self.act()
        self.assertEqual(prompts, {"home": ("w1:p1", "home 佇列有 1 項 ready。請派工"), "x1": ("w1:p1", "x1 佇列有 2 項 ready。請派工")})
        self.assertEqual(self.sent_keys(), ["home:w1:p1:dispatch-home", "x1:w1:p1:dispatch-x1"])

    def test_no_x1_queue_file(self):
        self.queue("home", 1)
        prompts, machines, err, _ = self.act()
        self.assertEqual(prompts, {"home": ("w1:p1", "home 佇列有 1 項 ready。請派工")})
        self.assertEqual(machines, {"home"})
        self.assertNotIn("x1", err)

    def test_x1_herdr_down_home_goes_on(self):
        self.queue("home", 1)
        self.queue("x1", 2)
        prompts, _, err, _ = self.act(down=("x1",))
        self.assertEqual(list(prompts), ["home"])
        self.assertIn("x1 herdr:", err)
        self.assertNotIn("home herdr:", err)

    def test_reboot_prompts_only_this_project(self):
        self.queue("x1", 0)
        (self.state / "heartbeat").write_text("x", encoding="utf-8")
        b = int((self.state / "heartbeat").stat().st_mtime) + 100  # booted after the last heartbeat
        no_cwd = {"pane_id": "w6:p1", "agent_status": "idle"}
        prompts, _, err, local = self.act(rows=(self.OTHER, no_cwd, self.WIN_LEAD), btime=b, now=b + 300)
        self.assertEqual(prompts, {"x1": ("w1:p1", patrol.BOOT_TEXT)})
        self.assertIn(patrol.BOOT_TEXT, local)
        self.assertNotIn("no win-lead", err)

    def test_ready_without_win_lead_is_an_error(self):
        self.queue("x1", 1)
        for rows in ((), (self.OTHER,), (dict(self.OTHER, name="win-lead"),)):  # the last: win-lead of another project
            prompts, _, err, _ = self.act(rows=rows)
            self.assertEqual(prompts, {})
            self.assertIn("x1: no win-lead", err)
        self.assertNotIn("no win-lead", self.act(down=("x1",))[2])  # unreachable: only the herdr error
        self.queue("x1", 0)
        self.assertNotIn("no win-lead", self.act(rows=())[2])

    def test_in_project(self):
        for cwd in ("C:\\Users\\u\\Projects\\omniplay", "D:\\p\\Omniplay\\src", "/h/netflix-linux-poc/wt/A-swe-1"):
            self.assertTrue(patrol.in_project({"cwd": cwd}), cwd)
        for cwd in ("C:\\Users\\u", "C:\\p\\treesize", "/h/omniplay-site", "", None):
            self.assertFalse(patrol.in_project({"cwd": cwd}), cwd)

    def test_stall_counts_x1_ready(self):
        self.queue("home", 0)
        self.queue("x1", 1)
        self.assertTrue([t for t in self.act(quiet=True)[3] if t.startswith("停滯告警")])
        self.queue("x1", 0)
        (self.state / "state.json").unlink()  # no cooldown
        self.assertFalse([t for t in self.act(quiet=True)[3] if t.startswith("停滯告警")])


class RemoteFlaky(unittest.TestCase):
    """TD-PATROL-REMOTE-FLAKY (#956): herdr on x1 fails now and then; everything else works."""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        (self.root / "tasks").mkdir()
        (self.root / "tasks/queue-x1.md").write_text("| 1 | T-1 | swe | x | ready | #1 | — |\n", encoding="utf-8")

    def act(self, *tries, now=NOW):
        """One patrol. tries: the result of each `herdr --machine x1 agent list` (True: works); all must be used.
        Returns (exit code, stderr, prompts sent to x1, sleeps)."""
        tries, prompts = list(tries), []

        def fake(cmd, timeout=60):
            if cmd[:3] == ["herdr", "--machine", "x1"]:
                if "prompt" in cmd:
                    prompts.append(cmd[-1])
                elif not tries.pop(0):
                    raise RuntimeError("herdr --machine x1 exit 1: connection reset")
                return json.dumps({"result": {"agents": [RemoteLines.WIN_LEAD]}})
            if cmd[:2] == ["gh", "api"]:
                return json.dumps({"sha": "abc", "commit": {"committer": {"date": "1970-01-01T00:00:00Z"}}})
            return "[]" if cmd[0] == "gh" else ""

        with mock.patch.object(patrol, "sh", fake), mock.patch.object(patrol, "ROOT", self.root), \
                mock.patch.object(patrol, "STATE_DIR", self.root / "state"), \
                mock.patch.object(patrol, "read_btime", lambda: None), \
                mock.patch.object(patrol.time, "sleep") as sleep, \
                contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()) as err:
            code = patrol.run_act(ROLES2, [ag("w1A:p8", "idle")], [], now=now)
        self.assertEqual(tries, [])
        return code, err.getvalue(), prompts, [c.args[0] for c in sleep.call_args_list]

    def count(self):
        return json.loads((self.root / "state/state.json").read_text(encoding="utf-8"))["remote_fail"]["x1"]

    def test_second_try_works(self):
        code, err, prompts, sleeps = self.act(False, True)
        self.assertEqual((code, sleeps, self.count()), (0, [5], 0))
        self.assertNotIn("x1 herdr", err)
        self.assertEqual(prompts, ["x1 佇列有 1 項 ready。請派工"])

    def test_first_failed_patrol_only_warns(self):
        self.act(True)
        code, err, _, _ = self.act(False, False, now=NOW + 300)
        self.assertEqual((code, self.count()), (0, 1))
        self.assertEqual(err.count("warning: x1 herdr: herdr --machine x1 exit 1: connection reset"), 1)

    def test_second_failed_patrol_is_an_error(self):
        self.act(False, False)
        code, err, _, _ = self.act(False, False, now=NOW + 300)
        self.assertEqual((code, self.count()), (1, 2))
        self.assertIn("patrol --act: x1 herdr:", err)
        self.assertNotIn("warning", err)

    def test_both_tries_share_the_time_budget(self):
        for used, timeouts in ((17, [45, 23]), (45, [45])):  # 17 s: herdr gives up; 45 s: a hung call
            clock, seen = [100], []

            def fake(cmd, timeout=60):
                seen.append(timeout)
                clock[0] += used
                raise subprocess.TimeoutExpired(cmd, timeout)

            with mock.patch.object(patrol, "sh", fake), mock.patch.object(patrol.time, "monotonic", lambda: clock[0]), \
                    mock.patch.object(patrol.time, "sleep", lambda s: clock.__setitem__(0, clock[0] + s)), \
                    self.assertRaises(subprocess.TimeoutExpired):
                patrol.remote_agents("x1")
            self.assertEqual(seen, timeouts)

    def test_success_resets_the_count(self):
        self.act(False, False)
        self.assertEqual(self.act(True, now=NOW + 300)[0], 0)
        self.assertEqual(self.count(), 0)
        self.assertEqual(self.act(False, False, now=NOW + 600)[0], 0)
        self.assertEqual(self.count(), 1)


class ShError(unittest.TestCase):
    def message(self, stderr, cmd=("herdr", "--machine", "x1", "agent")):
        r = subprocess.CompletedProcess(cmd, 1, stdout="", stderr=stderr)
        with mock.patch.object(patrol.subprocess, "run", return_value=r), self.assertRaises(RuntimeError) as c:
            patrol.sh(list(cmd))
        return str(c.exception)

    def test_last_stderr_line_without_home(self):
        home = str(Path.home())
        self.assertEqual(self.message(f"first\nno socket {home}/.config/h.sock\n\n"),
                         "herdr --machine x1 exit 1: no socket ~/.config/h.sock")
        self.assertEqual(self.message("open C:\\Users\\u\\h.sock"), "herdr --machine x1 exit 1: open ~\\h.sock")
        self.assertNotIn(home, self.message("x", cmd=("python3", "-I", f"{home}/p/tools/pr_queue.py")))
        self.assertEqual(self.message(""), "herdr --machine x1 exit 1")

    def test_timeout_of_a_local_command_prints_no_home(self):
        def fake(cmd, timeout=60):
            raise subprocess.TimeoutExpired([f"{Path.home()}/p/tools/pr_queue.py"], timeout)

        with tempfile.TemporaryDirectory() as d, mock.patch.object(patrol, "sh", fake), \
                mock.patch.object(patrol, "STATE_DIR", Path(d)), \
                contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()) as err:
            self.assertEqual(patrol.run_act(ROLES2, [], [], now=NOW), 1)
        self.assertIn("ready-to-merge: Command", err.getvalue())
        self.assertNotIn(str(Path.home()), err.getvalue())

    def test_tokens_removed_and_200_chars(self):
        for secret in ("ghp_" + "a1" * 10, "Q7" * 20, "eyJhbGci.eyJzdWIi.c2ln"):
            self.assertNotIn(secret, self.message(f"bad {secret} here"))
        for text in ("GH_TOKEN=hunter2", "Authorization: Bearer hunter2", "https://u:hunter2@host/x"):
            self.assertNotIn("hunter2", self.message(text))
        self.assertEqual(self.message("ab " * 200).split(": ", 1)[1], ("ab " * 200)[:200])


class ReviewRuns(unittest.TestCase):
    """TD-REVIEW-CLAUDE-P: slots of tools/review_run.py."""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.d = Path(tmp.name)
        for m, k in ((patrol.review_run, "RUNS"), (patrol, "STATE_DIR")):
            p = mock.patch.object(m, k, self.d)
            p.start()
            self.addCleanup(p.stop)

    def slot(self, n, pr, started, alive):
        (self.d / f"slot-{n}.lock").write_text(json.dumps({"pr": pr, "pid": n, "ticks": 7 if alive else 8, "started": started}),
                                               encoding="utf-8")

    def found(self):
        with mock.patch.object(patrol.review_run.cr, "start_ticks", lambda pid: 7):
            return patrol.review_runs(NOW)

    def test_slow_and_crashed(self):
        self.slot(1, 11, NOW - 49 * 60, True)
        self.slot(2, 12, NOW - 51 * 60, True)
        self.slot(3, 13, NOW - 60, False)
        (self.d / "slot-4.lock").write_text("", encoding="utf-8")
        self.assertEqual([t.split()[1] for _, t in self.found()], ["#12", "#13"])
        self.assertIn("51 分鐘", self.found()[0][1])

    def test_platform_is_told_once(self):
        sent = []

        def fake(cmd, timeout=60):
            if cmd[0] == "herdr" and "prompt" in cmd:
                sent.append((cmd[3], cmd[-1]))
                return ""
            if cmd[0] == "herdr":
                return ""
            raise RuntimeError("down")

        def act(now, status="idle"):
            with mock.patch.object(patrol, "sh", fake), mock.patch.object(patrol, "REMOTE_LINES", []), \
                    mock.patch.object(patrol, "queue_ready", lambda p: 0), \
                    mock.patch.object(patrol, "read_btime", lambda: None), contextlib.redirect_stderr(io.StringIO()):
                patrol.run_act(ROLES2, [ag("w1A:pC", status)], [], now=now)

        self.slot(1, 13, NOW - 60, False)
        act(NOW, "working")
        self.assertEqual(sent, [])  # platform is busy: the next patrol tells it
        for t in (0, 20 * 60, 30 * 3600):
            act(NOW + t)
        self.assertEqual([p for p, _ in sent], ["w1A:pC"])
        self.assertIn("PR #13", sent[0][1])
        self.slot(1, 13, NOW + 31 * 3600, False)  # another run
        act(NOW + 32 * 3600)
        self.assertEqual(len(sent), 2)
        (self.d / "slot-1.lock").write_text("", encoding="utf-8")
        act(NOW + 33 * 3600)
        self.assertEqual(patrol.load_state()["told"], {})

    def test_review_tabs_are_not_listed(self):
        def fake(cmd, **kw):
            out = ""
            if cmd[:3] == ["herdr", "agent", "list"]:
                out = json.dumps({"result": {"agents": []}})
            elif cmd[-1] == "--candidates":
                out = "CLOSEABLE nf-review-2 w1A:p1: review done\nCLOSEABLE swe-5 w1A:p2: PR #1 open\n"
            elif cmd[0] == "gh":
                out = "[]"
            return subprocess.CompletedProcess(cmd, 0, out, "")

        out = io.TextIOWrapper(io.BytesIO(), "utf-8")
        with mock.patch.object(patrol.subprocess, "run", fake), mock.patch.object(patrol, "backlog_pending", lambda held: []), \
                mock.patch.object(patrol.sys, "argv", ["patrol.py"]), contextlib.redirect_stdout(out), \
                contextlib.redirect_stderr(io.TextIOWrapper(io.BytesIO(), "utf-8")):
            patrol.main()
            out.flush()
        text = out.buffer.getvalue().decode("utf-8")
        self.assertIn("CLOSEABLE-TAB swe-5", text)
        self.assertNotIn("nf-review-2", text)


class QaRuns(unittest.TestCase):
    """TD-PATROL-QAP: the slot of tools/qa_run.py. No herdr, pgrep or display runs here."""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.d = Path(tmp.name)
        self.sent, self.stopped, self.display_on, self.stop_rc = [], [], False, 0
        for p in (mock.patch.object(patrol.qa_run, "RUNS", self.d), mock.patch.object(patrol, "STATE_DIR", self.d),
                  mock.patch.object(patrol.review_run.cr, "start_ticks", lambda pid: 7),
                  mock.patch.object(patrol.qa_run.subprocess, "run", self.run_cmd)):
            p.start()
            self.addCleanup(p.stop)

    def run_cmd(self, cmd, env=None, **kw):
        """Only qa_run.display() gets here: act() replaces patrol.sh. Without NF_HEADLESS headless.sh stops the shared nftest."""
        self.stopped.append((Path(cmd[0]).name, *cmd[1:], env.get("NF_HEADLESS")))
        return subprocess.CompletedProcess(cmd, self.stop_rc)

    def slot(self, started, alive=True):
        (self.d / "slot-1.lock").write_text(json.dumps({"id": "T-1", "issue": 13, "pid": 5, "ticks": 7 if alive else 8,
                                                        "started": started}), encoding="utf-8")

    def act(self, now=NOW, status="idle"):
        def fake(cmd, timeout=60):
            if cmd[0] == "herdr" and "prompt" in cmd:
                self.sent.append((cmd[3], cmd[-1]))
                return ""
            if cmd[0] == "herdr":
                return ""
            if cmd[0] == "pgrep" and self.display_on:
                return "99\n"
            raise RuntimeError("down")

        self.err = io.StringIO()
        with mock.patch.object(patrol, "sh", fake), mock.patch.object(patrol, "REMOTE_LINES", []), \
                mock.patch.object(patrol, "queue_ready", lambda p: 0), mock.patch.object(patrol, "PY_SLOTS", 0), \
                mock.patch.object(patrol, "LOCAL_SLOTS", 0), mock.patch.object(patrol, "read_btime", lambda: None), \
                contextlib.redirect_stderr(self.err), contextlib.redirect_stdout(io.StringIO()):
            patrol.run_act(ROLES2, [ag("w1A:p9", status)], [], now=now)

    def test_slow_and_crashed(self):
        self.assertEqual(patrol.qa_runs(NOW), [])  # no lock file
        self.slot(NOW - 64 * 60)
        self.assertEqual(patrol.qa_runs(NOW), [])
        self.slot(NOW - 66 * 60)
        self.assertEqual(patrol.qa_runs(NOW), [(f"qa-run-T-1-{int(NOW) - 66 * 60}-slow", "T-1 #13 已跑 66 分鐘（pid 5）")])
        self.slot(NOW - 60, alive=False)
        self.assertEqual(patrol.qa_runs(NOW), [(f"qa-run-T-1-{int(NOW) - 60}-crashed", "T-1 #13 程序不在了，沒有送出結果")])
        (self.d / "slot-1.lock").write_text("", encoding="utf-8")
        self.assertEqual(patrol.qa_runs(NOW), [])

    def test_pm_is_told_once(self):
        self.slot(NOW - 60, alive=False)
        self.act(status="working")
        self.assertEqual(self.sent, [])  # pm is busy: the next patrol tells it
        for t in (0, 20 * 60, 30 * 3600):
            self.act(NOW + t)
        self.assertEqual([p for p, _ in self.sent], ["w1A:p9"])
        self.assertIn("T-1 #13", self.sent[0][1])
        self.assertIn("qa_run.py status", self.sent[0][1])
        self.slot(NOW + 31 * 3600, alive=False)  # another run
        self.act(NOW + 32 * 3600)
        self.assertEqual(len(self.sent), 2)
        (self.d / "slot-1.lock").write_text("", encoding="utf-8")
        self.act(NOW + 33 * 3600)
        self.assertEqual((len(self.sent), patrol.load_state()["told"]), (2, {}))

    def test_slow_then_crashed_are_two_prompts(self):
        self.slot(NOW - 64 * 60)
        self.act()
        self.assertEqual(self.sent, [])  # a normal run
        for t in (2, 7):
            self.act(NOW + t * 60)
        self.slot(NOW - 64 * 60, alive=False)
        for t in (8, 30):
            self.act(NOW + t * 60)
        self.assertEqual(["已跑" in t for _, t in self.sent], [True, False])

    def test_display_without_a_live_run_is_stopped(self):
        self.act()
        self.assertEqual(self.stopped, [])  # no display
        self.display_on = True
        self.slot(NOW - 66 * 60)
        self.act()
        self.assertEqual(self.stopped, [])  # a live run, also a slow one, keeps it
        self.slot(NOW - 60, alive=False)
        with mock.patch.dict(os.environ, {"NF_HEADLESS": "nftest"}):
            self.act()
        self.assertEqual(self.stopped, [("headless.sh", "--stop", "nftest-qa")])
        (self.d / "slot-1.lock").unlink()
        self.act()
        self.assertEqual(len(self.stopped), 2)
        (self.d / "paused-local").touch()
        self.act()
        self.assertEqual(len(self.stopped), 2)

    def test_unclear_slot_stops_nothing(self):
        """qa_run.py may be writing the slot: the next patrol looks again."""
        self.display_on = True
        for text in ("", '{"id": "T-1", "iss', '{"id": "T-1"}'):
            (self.d / "slot-1.lock").write_text(text, encoding="utf-8")
            self.act()
        (self.d / "slot-1.lock").unlink()
        (self.d / "slot-1.lock").mkdir()  # it exists and cannot be read
        self.act()
        self.assertEqual((self.stopped, self.sent), ([], []))

    def test_failed_stop_is_an_error(self):
        self.display_on, self.stop_rc = True, 1
        self.act()
        self.assertIn("stop nftest-qa: 1", self.err.getvalue())


class SweRuns(unittest.TestCase):
    """TD-SWE-CLAUDE-P: the slots of tools/swe_run.py."""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.d = Path(tmp.name)
        self.sent = []
        for p in (mock.patch.object(patrol.swe_run, "RUNS", self.d), mock.patch.object(patrol, "STATE_DIR", self.d),
                  mock.patch.object(patrol.swe_run.cr, "start_ticks", lambda pid: 7)):
            p.start()
            self.addCleanup(p.stop)

    def slot(self, n, started, alive=True):
        (self.d / f"slot-{n}.lock").write_text(json.dumps({"id": f"T-{n}", "issue": n, "pid": n, "ticks": 7 if alive else 8,
                                                           "started": started}), encoding="utf-8")

    def act(self, now, status="idle", ready_py=0):
        def fake(cmd, timeout=60):
            if cmd[0] == "herdr":
                if "prompt" in cmd:
                    self.sent.append((cmd[3], cmd[-1]))
                return ""
            raise RuntimeError("down")

        with mock.patch.object(patrol, "sh", fake), mock.patch.object(patrol, "REMOTE_LINES", []), \
                mock.patch.object(patrol, "queue_ready", lambda p: ready_py), mock.patch.object(patrol, "queue_ready_py", lambda p: ready_py), \
                mock.patch.object(patrol, "read_btime", lambda: None), \
                contextlib.redirect_stderr(io.StringIO()), contextlib.redirect_stdout(io.StringIO()):
            patrol.run_act(ROLES2, [ag(ROLES2["coordinator"], status)], [], now=now)

    def test_slow_and_crashed(self):
        self.assertEqual(patrol.swe_runs(NOW), [])  # no lock file
        self.slot(1, NOW - 64 * 60)
        self.slot(2, NOW - 66 * 60)
        self.assertEqual(patrol.swe_runs(NOW), [(f"swe-run-T-2-{int(NOW) - 66 * 60}-slow", "T-2 #2 slot-2 已跑 66 分鐘（pid 2）")])
        self.slot(1, NOW - 60, alive=False)
        self.assertEqual([k for k, _ in patrol.swe_runs(NOW)], [f"swe-run-T-1-{int(NOW) - 60}-crashed", f"swe-run-T-2-{int(NOW) - 66 * 60}-slow"])
        (self.d / "slot-1.lock").write_text("", encoding="utf-8")
        self.assertEqual(len(patrol.swe_runs(NOW)), 1)

    def test_coordinator_is_told_once(self):
        self.slot(1, NOW - 60, alive=False)
        self.act(NOW, "working")
        self.assertEqual(self.sent, [])
        for t in (0, 20 * 60, 30 * 3600):
            self.act(NOW + t)
        self.assertEqual([p for p, _ in self.sent], [ROLES2["coordinator"]])
        self.assertIn("T-1 #1", self.sent[0][1])
        self.assertIn("swe_run.py status", self.sent[0][1])
        (self.d / "slot-1.lock").write_text("", encoding="utf-8")
        self.act(NOW + 33 * 3600)
        self.assertEqual((len(self.sent), patrol.load_state()["told"]), (1, {}))

    def test_live_runs_use_py_slots(self):
        self.slot(1, NOW - 60)
        self.act(NOW, ready_py=1)
        self.assertEqual(len(self.sent), 1)  # 1 of 2 slots is free
        self.assertIn("py 1/2", self.sent[0][1])
        self.slot(2, NOW - 60)
        self.act(NOW + 3600, ready_py=1)
        self.assertEqual(len(self.sent), 1)
        self.slot(2, NOW - 60, alive=False)  # a crashed run holds no slot
        self.act(NOW + 7200, ready_py=1)
        self.assertEqual(len([t for _, t in self.sent if "請派工" in t]), 2)


class CredBrowser(unittest.TestCase):
    """TD-CRED-BROWSER (#1049): browsers of tools/cred_browser.py past their time. No browser runs here."""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        d = Path(tmp.name).resolve()
        for p in (mock.patch.object(patrol, "STATE_DIR", d / "watchdog"), mock.patch.dict(os.environ, {"NF_CRED_TEST_DIR": str(d)})):
            p.start()
            self.addCleanup(p.stop)
        (d / "watchdog").mkdir()
        self.records, self.cache = d / ".local/state/omniplay/cred-browser", d / ".cache/omniplay"
        self.records.mkdir(parents=True)
        self.sent, self.closed, self.refuse = [], [], None

    def record(self, expires, port=9337, holder="w1A:pD"):
        e = {"name": "youtube", "port": port, "pid": 99, "profile": str(self.cache / "yt-test/chrome"), "holder": holder,
             "task": "T-1", "start": int(NOW) - 7200, "expires": int(expires)}
        (self.records / f"{port}.json").write_text(json.dumps(e), encoding="utf-8")

    def act(self, now, qa="idle", lead="idle"):
        def fake(cmd, timeout=60):
            if cmd[0] == "herdr" and "prompt" in cmd:
                self.sent.append((cmd[3], cmd[-1]))
                return ""
            if cmd[0] == "herdr":
                return ""
            raise RuntimeError("down")

        def close(port, when):
            if self.refuse:
                raise patrol.cred_browser.Refused(self.refuse)
            self.closed.append((port, when))
            (self.records / f"{port}.json").unlink()

        with mock.patch.object(patrol, "sh", fake), mock.patch.object(patrol, "REMOTE_LINES", []), \
                mock.patch.object(patrol, "queue_ready", lambda p: 0), mock.patch.object(patrol, "PY_SLOTS", 0), \
                mock.patch.object(patrol, "LOCAL_SLOTS", 0), mock.patch.object(patrol, "read_btime", lambda: None), \
                mock.patch.object(patrol.cred_browser, "close_expired", close), \
                contextlib.redirect_stderr(io.StringIO()), contextlib.redirect_stdout(io.StringIO()):
            patrol.run_act(ROLES, [ag("w1A:pD", qa), ag("w1A:p8", lead)], [], now=now)

    def test_holder_and_lead_are_told_once(self):
        self.record(NOW)
        self.act(NOW - 60)
        self.assertEqual(self.sent, [])
        self.act(NOW + 60, qa="working")  # the holder works in the browser: told all the same
        self.act(NOW + 20 * 60)
        self.assertEqual([p for p, _ in self.sent], ["w1A:pD", "w1A:p8"])
        self.assertIn("youtube 9337 T-1", self.sent[0][1])
        self.assertEqual(self.closed, [])
        self.record(NOW + 3600)  # extended
        self.act(NOW + 40 * 60)
        self.assertEqual((len(self.sent), self.closed, patrol.load_state()["told"]), (2, [], {}))
        self.act(NOW + 3660)
        self.assertEqual(len(self.sent), 4)

    def test_blocked_pane_waits(self):
        self.record(NOW)
        self.act(NOW + 60, qa="blocked")
        self.assertEqual([p for p, _ in self.sent], ["w1A:p8"])
        self.act(NOW + 120)
        self.assertEqual([p for p, _ in self.sent], ["w1A:p8", "w1A:pD"])

    def test_lead_as_holder_gets_one_prompt(self):
        self.record(NOW, holder="w1A:p8")
        self.act(NOW + 60)
        self.assertEqual(len(self.sent), 1)

    def test_closed_after_30_min(self):
        self.record(NOW)
        self.act(NOW + 30 * 60 - 1)
        self.assertEqual(self.closed, [])
        self.act(NOW + 30 * 60)
        self.assertEqual(self.closed, [(9337, NOW + 30 * 60)])

    def test_paused_closes_nothing(self):
        self.record(NOW)
        (patrol.STATE_DIR / "paused-local").touch()
        self.act(NOW + 3600)
        self.assertEqual((self.sent, self.closed), ([], []))

    def test_refused_close_tells_lead_once(self):
        self.record(NOW)
        self.refuse = "pid 99 的 cmdline 不符"
        for t in (1800, 2400, 9000):
            self.act(NOW + t)
        failed = [(p, t) for p, t in self.sent if "關閉失敗" in t]
        self.assertEqual([p for p, _ in failed], ["w1A:p8"])
        self.assertIn("pid 99", failed[0][1])

    def test_bad_record_is_not_used(self):
        self.record(NOW, port=9336)  # name and port do not fit
        self.act(NOW + 3600)
        self.assertEqual((self.sent, self.closed), ([], []))
        self.assertEqual(len(patrol.cred_browser.entries()[1]), 1)


class GhLimit(unittest.TestCase):
    """DEF-GH-RATELIMIT: the release check is cached, and a GitHub rate limit warns once before it is an error."""
    LIMIT = "gh api repos/x exit 1: gh: API rate limit exceeded for user (HTTP 403)"

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.d = Path(tmp.name)
        self.sha, self.run_status, self.calls = "aaa", "completed", []

    def act(self, fail=None, now=NOW):
        """One patrol. fail: {source: error text}, source one of ready, list, main, prs, issues, compare."""
        fail, self.calls = fail or {}, []

        def fake(cmd, timeout=60):
            what = None
            if cmd[0] == "git":
                return "v1.0.0\n"
            if cmd[:2] == ["gh", "api"]:
                what = "compare" if "/compare/" in cmd[2] else "runs" if cmd[2].endswith("check-runs") else "main"
            elif cmd[:2] == ["gh", "pr"]:
                what = "prs"
            elif cmd[:2] == ["gh", "issue"]:
                what = "issues"
            elif "ready-to-merge" in cmd:
                what = "ready"
            elif cmd[-1] == "list":
                what = "list"
            self.calls.append(what)
            if what in fail:
                raise RuntimeError(fail[what])
            if what == "main":
                return json.dumps({"sha": self.sha, "commit": {"committer": {"date": "1970-01-01T00:00:00Z"}}})
            if what == "compare":
                return json.dumps({"ahead_by": 2})
            if what == "runs":
                return json.dumps({"check_runs": [{"status": self.run_status, "conclusion": "success"}]})
            return "[]" if cmd[0] == "gh" else ""

        with mock.patch.object(patrol, "sh", fake), mock.patch.object(patrol, "STATE_DIR", self.d), \
                mock.patch.object(patrol, "REMOTE_LINES", []), mock.patch.object(patrol, "read_btime", lambda: None), \
                contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()) as err:
            code = patrol.run_act(ROLES2, [], [], now=now)
        return code, err.getvalue()

    def state(self):
        return json.loads((self.d / "state.json").read_text(encoding="utf-8"))

    def release_calls(self):
        return (self.calls.count("compare"), self.calls.count("runs"))

    def test_same_sha_and_tag_are_not_asked_again(self):
        self.act()
        self.assertEqual(self.release_calls(), (1, 1))
        self.act(now=NOW + 300)
        self.assertEqual(self.release_calls(), (0, 0))
        self.assertEqual(self.state()["release"], {"sha": "aaa", "tag": "v1.0.0", "due": True})
        self.sha = "bbb"
        self.act(now=NOW + 600)
        self.assertEqual(self.release_calls(), (1, 1))

    def test_running_ci_or_failed_call_is_not_cached(self):
        self.run_status = "in_progress"
        self.act()
        self.assertEqual(self.state()["release"], {})
        self.act(now=NOW + 300)
        self.assertEqual(self.release_calls(), (1, 1))
        self.run_status = "completed"
        self.act(now=NOW + 600)
        saved, self.sha = self.state()["release"], "bbb"
        self.act({"compare": self.LIMIT}, now=NOW + 900)
        self.assertEqual(self.state()["release"], saved)

    def test_second_rate_limit_in_a_row_is_an_error(self):
        code, err = self.act({"main": self.LIMIT})
        self.assertEqual(code, 0)
        self.assertIn("warning: main: ", err)
        self.assertIn("(rate limit, 1/2)", err)
        code, err = self.act({"main": "gh: HTTP 429"}, now=NOW + 300)
        self.assertEqual(code, 1)
        self.assertIn("(rate limit, 2 patrols in a row)", err)
        self.assertEqual(self.act({"prs": self.LIMIT}, now=NOW + 600)[0], 1)

    def test_a_good_patrol_resets_the_count(self):
        codes = [self.act(f, now=NOW + 300 * i)[0] for i, f in enumerate(({"list": self.LIMIT}, None, {"ready": self.LIMIT}))]
        self.assertEqual(codes, [0, 0, 0])

    def test_two_sources_count_once(self):
        self.assertEqual(self.act({"ready": self.LIMIT, "issues": self.LIMIT})[0], 0)
        self.assertEqual(self.state()["gh_limited"], 1)

    def test_another_403_is_an_error_at_once(self):
        code, err = self.act({"main": "gh: Resource not accessible by integration (HTTP 403)"})
        self.assertEqual(code, 1)
        self.assertNotIn("warning", err)

    def test_old_state_file_is_read(self):
        (self.d / "state.json").write_text('{"sent": {"k": 1}}', encoding="utf-8")
        with mock.patch.object(patrol, "STATE_DIR", self.d):
            st = patrol.load_state()
        self.assertEqual((st["sent"], st["release"], st["gh_limited"]), ({"k": 1}, {}, 0))


class LoginRe(unittest.TestCase):
    def test_paths_and_urls_are_not_login(self):
        for t in ("wt/lead-build/login-profile.md", "~/.config/omniplay/login", "https://example.com/login"):
            self.assertIsNone(patrol.LOGIN_RE.search(f"see {t} now"), t)
            self.assertIsNone(patrol.LOGIN_RE.search(t), t)

    def test_login_prompts(self):
        for t in ("Please run /login", "OAuth token revoked", "run `/login`.", "/login"):
            self.assertTrue(patrol.LOGIN_RE.search(t), t)


if __name__ == "__main__":
    unittest.main()
