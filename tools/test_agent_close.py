#!/usr/bin/env python3
"""Tests of tools/agent_close.py (TD-WIN-TOOLFIX). A fake subprocess.run stands in for herdr and gh, so
no tab is closed and nothing is sent; the tool is a copy in a temporary tree, so its log goes there.
All names are made up.

  python3 -I tools/test_agent_close.py"""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

TOOL = Path(__file__).resolve().parent / "agent_close.py"

# Runs the tool with a default encoding that is not UTF-8 (as on Windows) and a fake herdr and gh.
RUNNER = """import json, locale, os, runpy, subprocess, sys
here = os.path.dirname(os.path.abspath(__file__))
locale.getencoding = locale.getpreferredencoding = lambda *a: "cp1252"
sys.stdout.reconfigure(encoding="cp1252")
with open(os.path.join(here, "data.json"), encoding="utf-8") as f:
    data = json.load(f)

def run(cmd, *a, **kw):
    words = " ".join(cmd[1:3])
    out = {"agent list": json.dumps({"result": {"agents": data["agents"]}}, ensure_ascii=False),
           "pr list": json.dumps(data["prs"], ensure_ascii=False)}.get(words, "")
    raw = out.encode("utf-8")
    text = raw.decode(kw.get("encoding") or locale.getpreferredencoding(), kw.get("errors") or "strict")
    with open(os.path.join(here, "calls.jsonl"), "a", encoding="utf-8") as f:
        f.write(json.dumps(cmd[1:]) + "\\n")
    return subprocess.CompletedProcess(cmd, 0, text, "")

subprocess.run = run
sys.argv = sys.argv[1:]
runpy.run_path(sys.argv[0], run_name="__main__")
"""


class Close(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.t = Path(self.tmp.name)
        (self.t / "tools").mkdir()
        (self.t / "handoff").mkdir()
        shutil.copy2(TOOL, self.t / "tools/agent_close.py")
        (self.t / "runner.py").write_text(RUNNER, encoding="utf-8")

    def tearDown(self):
        self.tmp.cleanup()

    def close(self, *args, cwd="/p/wt/TASK-X-swe-3/sub", ws="w1A", prs=None, **env):
        agent = {"name": "swe-3", "workspace_id": ws, "agent_status": "idle", "pane_id": f"{ws}:pA", "tab_id": f"{ws}:tA",
                 "cwd": cwd, "agent_session": {"value": "sid-1"}, "terminal_title": "中文標題 ✓ 結果"}
        prs = prs or [{"number": 8, "state": "MERGED", "headRefOid": "a" * 40, "comments": [{"body": "審查：通過 ✓"}]}]
        (self.t / "data.json").write_text(json.dumps({"agents": [agent], "prs": prs}, ensure_ascii=False), encoding="utf-8")
        base = {k: v for k, v in os.environ.items() if k not in ("PYTHONUTF8", "PYTHONIOENCODING", "NF_WORKSPACE")}
        r = subprocess.run([sys.executable, "-X", "utf8=0", "-B", str(self.t / "runner.py"), str(self.t / "tools/agent_close.py"),
                            *args], env={**base, **env}, capture_output=True, encoding="utf-8", errors="replace", timeout=60)
        self.assertEqual(r.returncode, 0, r.stderr)
        return r.stdout

    def test_close_writes_utf8_log(self):
        self.assertEqual(self.close("swe-3"), "CLOSED swe-3 (w1A:tA): PR #8 merged\n")
        log = (self.t / "handoff/closed-agents.md").read_text(encoding="utf-8")
        self.assertIn("# 已關閉的 agent tab\n", log)
        self.assertIn("| swe-3 | /p/wt/TASK-X-swe-3/sub | sid-1 | PR #8 merged |\n", log)

    def test_log_path_uses_tilde(self):
        home = self.t / "home"  # Path.home() reads HOME on POSIX and USERPROFILE on Windows
        cwd = str(home / "wt" / "TASK-X-swe-3" / "sub")
        self.close("swe-3", cwd=cwd, HOME=str(home), USERPROFILE=str(home))
        log = (self.t / "handoff/closed-agents.md").read_text(encoding="utf-8")
        self.assertIn("| swe-3 | ~/wt/TASK-X-swe-3/sub | sid-1 |", log)
        self.assertNotIn(str(home), log)

    def test_windows_worktree_path(self):
        for cwd in ("D:\\p\\wt\\TASK-X-swe-3", "D:\\p\\wt\\TASK-X-swe-3\\sub"):
            with self.subTest(cwd=cwd):
                self.assertEqual(self.close("--candidates", cwd=cwd), "CLOSEABLE swe-3 w1A:pA: PR #8 merged\n")
        calls = [json.loads(x) for x in (self.t / "calls.jsonl").read_text(encoding="utf-8").splitlines()]
        heads = {c[c.index("--head") + 1] for c in calls if "--head" in c}
        self.assertEqual(heads, {"TASK-X"})

    def test_close_removes_target_keeps_source(self):
        wt = self.t / "wt/TASK-X-swe-3/repo"
        (wt / "target/debug").mkdir(parents=True)
        (wt / "src").mkdir()
        out = self.close("swe-3", cwd=str(wt))
        self.assertTrue(out.startswith("CLOSED swe-3 (w1A:tA): PR #8 merged\n  removed "), out)
        self.assertFalse((wt / "target").exists())
        self.assertTrue((wt / "src").is_dir())

    def test_workspace_from_env(self):
        self.assertEqual(self.close("swe-3", ws="w3"), "SKIP swe-3: no such agent in w1A\n")
        self.assertEqual(self.close("swe-3", ws="w3", NF_WORKSPACE="w3"), "CLOSED swe-3 (w3:tA): PR #8 merged\n")

    def review(self, body, head="b" * 40):
        prs = [{"number": 9, "state": "OPEN", "headRefOid": head, "comments": [{"body": body}]}]
        return self.close("--candidates", prs=prs)

    def test_fail_on_older_head_closes(self):
        out = self.review("**Review：** FAIL\n**Head：** " + "a" * 40)
        self.assertEqual(out, "CLOSEABLE swe-3 w1A:pA: FAIL on aaaaaaaa, PR head now bbbbbbbb\n")

    def test_fail_on_same_head_refused(self):
        self.assertNotIn("CLOSEABLE", self.review("**Review：** FAIL\n**Head：** " + "b" * 40))

    def test_fail_without_head_refused(self):
        out = self.review("**Review：** FAIL\n內容")
        self.assertNotIn("CLOSEABLE", out)
        self.assertIn("head unreadable", out)

    def test_pass_unchanged(self):
        self.assertIn("CLOSEABLE swe-3 w1A:pA: PR #9 PASS", self.review("**Review：** PASS\n**Head：** " + "b" * 40))
        self.assertNotIn("CLOSEABLE", self.review("**Review：** PASS\n**Head：** " + "a" * 40))


if __name__ == "__main__":
    unittest.main()
