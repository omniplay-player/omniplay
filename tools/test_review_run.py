#!/usr/bin/env python3
"""Tests of tools/review_run.py (issue #1034). The tool runs from a copy in a temporary git repo with a
temporary home, a made-up key file and fake claude, gh and herdr commands. No network, no real claude.

  python3 -I tools/test_review_run.py"""
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
KEY = "fake-key-for-tests"
SID = "11111111-2222-3333-4444-555555555555"
HEAD = "a" * 40

# Each fake reads its orders from $FAKE_DIR.
FAKE_CLAUDE = r'''#!/usr/bin/env python3
import json, os, sys, time
from pathlib import Path
d = Path(os.environ["FAKE_DIR"])
mode = (d / "mode").read_text()
(d / "claude.json").write_text(json.dumps({"argv": sys.argv[1:], "cwd": os.getcwd(), "sid": os.getsid(0),
    "key_ok": os.environ.get("ANTHROPIC_API_KEY") == "fake-key-for-tests", "oauth": "CLAUDE_CODE_OAUTH_TOKEN" in os.environ,
    "other": os.environ.get("OTHER_VAR")}))
if mode == "wait":
    while not (d / "go").exists():
        time.sleep(0.05)
if mode == "sleep":
    time.sleep(60)
def verdict(v):
    c = json.loads((d / "comments").read_text())
    c.append({"id": f"new{len(c)}", "viewerDidAuthor": True, "body": f"**Review：** {v}\n**Head：** " + "a" * 40})
    (d / "comments").write_text(json.dumps(c))
if mode in ("PASS", "FAIL"):
    verdict(mode)
if mode == "late-error":
    verdict("PASS")
if mode == "leak":
    print("stderr", os.environ["ANTHROPIC_API_KEY"], file=sys.stderr)
if mode == "text":
    print("not json"); sys.exit(0)
out = {"session_id": "11111111-2222-3333-4444-555555555555", "is_error": mode == "is_error", "num_turns": 3, "total_cost_usd": 0.25,
       "permission_denials": [{"tool_name": "Bash", "tool_input": {}}, {"tool_name": "Bash"}] if mode == "denied" else [],
       "result": os.environ["ANTHROPIC_API_KEY"] if mode == "leak" else "ok"}
print(json.dumps(out))
sys.exit(1 if mode in ("exit1", "late-error") else 0)
'''
FAKE_GH = r'''#!/usr/bin/env python3
import json, os, sys
from pathlib import Path
d = Path(os.environ["FAKE_DIR"])
assert sys.argv[1:3] == ["pr", "view"], sys.argv
print(json.dumps({"state": (d / "state").read_text(), "body": "text\n\nCloses #77", "headRefOid": "a" * 40, "comments": json.loads((d / "comments").read_text())}))
'''
FAKE_HERDR = r'''#!/usr/bin/env python3
import json, os, sys
from pathlib import Path
with open(Path(os.environ["FAKE_DIR"]) / "herdr", "a") as f:
    f.write(json.dumps(sys.argv[1:]) + "\n")
'''


def comment(i, verdict, mine=True):
    return {"id": i, "viewerDidAuthor": mine, "body": f"【review】\n\n**Review：** {verdict}\n**Head：** {HEAD}\n\nx"}


@unittest.skipUnless(sys.platform.startswith("linux"), "review_run.py is for Linux (flock, /proc)")
class ReviewRun(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.addCleanup(tmp.cleanup)
        self.d = Path(tmp.name).resolve()
        self.tree, self.home, self.fake = self.d / "main", self.d / "home", self.d / "fake"
        for p in (self.tree / "tools/hooks", self.home, self.fake / "bin"):
            p.mkdir(parents=True)
        shutil.copy(TOOLS / "review_run.py", self.tree / "tools")
        for f in ("notify_roles.py", "roles.json", "review_guard.py"):
            shutil.copy(TOOLS / "hooks" / f, self.tree / "tools/hooks")
        subprocess.run(["git", "init", "-q", str(self.tree)], check=True)
        for name, text in (("claude", FAKE_CLAUDE), ("gh", FAKE_GH), ("herdr", FAKE_HERDR)):
            f = self.fake / "bin" / name
            f.write_text(text, encoding="utf-8")
            f.chmod(0o755)
        self.key = self.d / "key"
        self.key.write_text(KEY + "\n", encoding="utf-8")
        self.put(mode="PASS", state="OPEN", comments="[]")
        self.runs = self.home / ".cache/omniplay/review-runs"
        self.log = self.tree / "handoff/closed-agents.md"
        env = {k: v for k, v in os.environ.items() if k not in ("NF_ROLES_FILE", "HERDR_BIN_PATH", "ANTHROPIC_API_KEY", "XDG_CONFIG_HOME")
               and not k.startswith(("GIT_", "REVIEW_RUN_"))}
        self.env = dict(env, HOME=str(self.home), PATH=f"{self.fake / 'bin'}:{env['PATH']}", FAKE_DIR=str(self.fake),
                        REVIEW_RUN_CLAUDE=str(self.fake / "bin/claude"), REVIEW_RUN_KEY_FILE=str(self.key),
                        CLAUDE_CODE_OAUTH_TOKEN="fake-oauth", OTHER_VAR="kept")

    def put(self, **files):
        for k, v in files.items():
            (self.fake / k).write_text(v, encoding="utf-8")

    def tool(self, *a, tree=None, **env):
        return subprocess.run([sys.executable, "-I", str((tree or self.tree) / "tools/review_run.py"), *a], env=dict(self.env, **env),
                              cwd=self.d, capture_output=True, encoding="utf-8", timeout=60)

    def start(self, pr=5, *a, code=0, **kw):
        r = self.tool("start", str(pr), *a, **kw)
        self.assertEqual(r.returncode, code, r.stdout + r.stderr)
        if code == 0:
            self.addCleanup(self.stop, int(re.search(r"pid=(\d+)", r.stdout).group(1)))
        return r

    def stop(self, pid):
        try:
            os.killpg(pid, signal.SIGKILL)
        except ProcessLookupError:
            pass

    def until(self, fn):
        end = time.monotonic() + 30
        while time.monotonic() < end:
            if fn():
                return
            time.sleep(0.05)
        self.fail("timeout; logs: " + "".join(p.read_text(encoding="utf-8") for p in self.runs.glob("*.log")))

    def slots(self):
        return [p for p in self.runs.glob("slot-*.lock") if p.read_text(encoding="utf-8")]

    def finish(self):
        """Wait for the end of all runs; the newest JSON and the prompts sent by herdr."""
        self.until(lambda: list(self.runs.glob("slot-*.lock")) and not self.slots())
        newest = max(self.runs.glob("[0-9]*.json"), key=lambda p: p.stat().st_mtime_ns)
        return json.loads(newest.read_text(encoding="utf-8")), self.prompts()

    def prompts(self):
        f = self.fake / "herdr"
        return [json.loads(l) for l in f.read_text(encoding="utf-8").splitlines()] if f.exists() else []

    def claude(self):
        return json.loads((self.fake / "claude.json").read_text(encoding="utf-8"))

    def result(self, mode, **env):
        self.put(mode=mode)
        self.start(**env)
        rec, prompts = self.finish()
        self.assertEqual(len(prompts), 1)
        return rec["review_run"]["result"], prompts[0][-1]

    # ---- results ----

    def test_pass(self):
        res, text = self.result("PASS")
        self.assertEqual(res, "PASS")
        self.assertRegex(text, r"^review PR #5 PASS，見 ~/\.cache/omniplay/review-runs/5-\d{8}-\d{6}\.json$")
        pane = json.loads((TOOLS / "hooks/roles.json").read_text(encoding="utf-8"))["platform"]
        self.assertEqual(self.prompts()[0][:3], ["agent", "prompt", pane])
        self.assertRegex(self.log.read_text(encoding="utf-8"),
                         rf"\| \d{{4}}-\d\d-\d\d \d\d:\d\d \| review-pr5 \| \S+ \| {SID} \| review PASS \|\n$")

    def test_fail(self):
        self.put(comments=json.dumps([comment("old", "PASS")]))
        self.assertEqual(self.result("FAIL")[0], "FAIL")

    def test_no_verdict_ignores_old_and_foreign_verdicts(self):
        self.put(comments=json.dumps([comment("old", "PASS")]), mode="wait")
        self.start()
        self.until((self.fake / "claude.json").exists)
        self.put(comments=json.dumps([comment("old", "PASS"), comment("x", "PASS", mine=False)]), go="")
        rec, prompts = self.finish()
        self.assertEqual(rec["review_run"]["result"], "NO_VERDICT")
        self.assertIn("NO_VERDICT", prompts[0][-1])

    def test_denied_tools_are_named(self):
        res, text = self.result("denied")
        self.assertEqual(res, "NO_VERDICT")
        self.assertIn("被拒的工具：Bash）", text)

    def test_errors(self):
        for mode, note in (("exit1", "結束碼 1"), ("is_error", "ERROR"), ("text", "ERROR"), ("late-error", "已有這次的判定 PASS")):
            with self.subTest(mode):
                (self.fake / "herdr").unlink(missing_ok=True)
                res, text = self.result(mode)
                self.assertEqual(res, "ERROR")
                self.assertIn(note, text)

    def test_timeout_is_error(self):
        res, text = self.result("sleep", REVIEW_RUN_TIMEOUT="1")
        self.assertEqual(res, "ERROR")
        self.assertIn("逾時", text)

    # ---- command, key, process ----

    def test_command_environment_and_cwd(self):
        self.result("PASS")
        c = self.claude()
        a = c["argv"]
        self.assertEqual(a[0], "-p")
        self.assertTrue(a[1].startswith("請執行 issue #77 的審查"))
        self.assertIn("python3 tools/issue.py review 5 PASS|FAIL --body-file - <<'EOF'", a[1])
        opt = dict(zip(a[2::2], a[3::2]))
        self.assertEqual(opt["--model"], "opus")
        self.assertEqual(opt["--output-format"], "json")
        self.assertEqual(opt["--permission-mode"], "dontAsk")
        self.assertEqual(opt["--setting-sources"], "project")
        self.assertEqual(opt["--disallowedTools"], "Edit,Write,NotebookEdit,AskUserQuestion")
        self.assertEqual(opt["--allowedTools"].split(","), [
            "Read", "Grep", "Glob", "Bash(gh pr diff:*)", "Bash(gh pr view:*)", "Bash(gh pr checks:*)", "Bash(gh issue view:*)",
            "Bash(git log:*)", "Bash(git show:*)", "Bash(git diff:*)", "Bash(python3 tools/rereview.py:*)",
            "Bash(python3 tools/issue.py review:*)"])
        hook, = json.loads(Path(opt["--settings"]).read_text(encoding="utf-8"))["hooks"]["PreToolUse"]
        self.assertNotIn("matcher", hook)
        for path, deny in ((self.key, True), (self.tree / "tools/review_run.py", False)):
            r = subprocess.run(hook["hooks"][0]["command"], shell=True, capture_output=True, encoding="utf-8",
                               input=json.dumps({"tool_name": "Read", "tool_input": {"file_path": str(path)}, "cwd": str(self.tree)}))
            self.assertEqual((r.returncode, "deny" in r.stdout), (0, deny), r.stderr)
        self.assertEqual(Path(c["cwd"]), self.tree)
        self.assertTrue(c["key_ok"])
        self.assertFalse(c["oauth"])
        self.assertEqual(c["other"], "kept")
        self.assertNotEqual(c["sid"], os.getsid(0))

    def test_default_time_limit(self):
        text = (TOOLS / "review_run.py").read_text(encoding="utf-8")
        self.assertIn("\nTIMEOUT = 2700\n", text)

    def test_from_a_worktree_uses_the_main_tree(self):
        git = ["git", "-C", str(self.tree), "-c", "user.name=t", "-c", "user.email=t@example.com"]
        subprocess.run([*git, "add", "."], check=True)
        subprocess.run([*git, "commit", "-qm", "x"], check=True)
        subprocess.run([*git, "worktree", "add", "-q", str(self.d / "wt")], check=True, capture_output=True)
        self.start(tree=self.d / "wt")
        self.finish()
        self.assertEqual(Path(self.claude()["cwd"]), self.tree)
        self.assertTrue(self.log.exists())

    def test_no_key(self):
        for text in (None, "", " \n"):
            self.key.unlink(missing_ok=True) if text is None else self.key.write_text(text, encoding="utf-8")
            self.assertIn("沒有 API key", self.start(code=4).stderr)
        self.assertFalse((self.fake / "claude.json").exists())

    def test_key_is_in_no_file_and_no_message(self):
        self.put(mode="leak")
        r = self.start()
        rec, prompts = self.finish()
        self.assertEqual(rec["result"], "[redacted]")
        s = self.tool("status")
        text = r.stdout + r.stderr + s.stdout + s.stderr + json.dumps(prompts) + self.log.read_text(encoding="utf-8")
        text += "".join(p.read_text(encoding="utf-8") for p in self.runs.iterdir())
        self.assertIn("stderr [redacted]", text)
        self.assertFalse(KEY in text, "the key was written")  # no assertNotIn: it would print the text

    def test_every_allowed_bash_prefix_is_in_the_guard(self):
        sys.path[:0] = [str(TOOLS), str(TOOLS / "hooks")]
        import review_guard
        import review_run
        self.assertEqual({p[5:-3] for p in review_run.ALLOWED if p.startswith("Bash(")},
                         {*review_guard.PREFIXES, "python3 tools/issue.py review"})

    def test_pr_head_is_fetched_without_a_ref(self):
        git = ["git", "-C", str(self.tree)]
        subprocess.run([*git, "-c", "user.name=t", "-c", "user.email=t@example.com", "commit", "-q", "--allow-empty", "-m", "x"], check=True)
        subprocess.run([*git, "update-ref", "refs/pull/5/head", "HEAD"], check=True)
        subprocess.run([*git, "remote", "add", "origin", str(self.tree)], check=True)
        refs = subprocess.run([*git, "for-each-ref"], capture_output=True).stdout
        self.assertEqual(self.start().stderr, "")
        self.finish()
        self.assertIn(f"git diff origin/main...{HEAD} -- <檔>", self.claude()["argv"][1])
        self.assertEqual(subprocess.run([*git, "for-each-ref"], capture_output=True).stdout, refs)

    def test_brief(self):
        (self.d / "r5.md").write_text("第 1 點 {x}", encoding="utf-8")
        self.start(5, "--brief", "r5.md")
        self.finish()
        self.assertIn("第 1 點 {x}", self.claude()["argv"][1])
        self.start(5, "--brief", "missing.md", code=1)

    def test_closed_pr(self):
        self.put(state="MERGED")
        self.start(code=1)
        self.assertEqual(self.slots(), [])

    # ---- resume ----

    def test_resume_uses_the_last_session(self):
        self.assertIn("--resume", self.start(5, "--resume", code=1).stderr)
        self.log.parent.mkdir()
        self.log.write_text("| 2026-01-01 00:00 | review-pr5 | ~/x | aaaaaaaa-1 | review FAIL |\n"
                            "| 2026-01-02 00:00 | review-pr5 | ~/x | bbbbbbbb-2 | review FAIL |\n"
                            "| 2026-01-03 00:00 | review-pr55 | ~/x | cccccccc-3 | review FAIL |\n", encoding="utf-8")
        self.start(5, "--resume")
        self.finish()
        a = self.claude()["argv"]
        self.assertEqual(a[:3], ["-p", "--resume", "bbbbbbbb-2"])
        self.assertIn("重審 PR #5", a[3])

    # ---- slots ----

    def test_same_pr_full_and_status(self):
        self.put(mode="wait")
        self.start(1)
        self.assertIn("已在審查中", self.start(1, code=3).stderr)
        for pr in (2, 3, 4):
            self.start(pr)
        self.assertIn("名額已滿", self.start(9, code=2).stderr)
        self.assertEqual(self.start(4, code=3).stdout, "")
        self.assertEqual(len(re.findall(r"^slot-\d PR #\d started=\S+ \S+ running pid=\d+$", self.tool("status").stdout, re.M)), 4)
        self.put(go="")
        self.finish()
        out = self.tool("status").stdout
        self.assertEqual(len(re.findall(r"^slot-\d 空$", out, re.M)), 4)
        self.assertEqual(out.count("NO_VERDICT cost=$0.25"), 4)
        self.assertIn("today total=$1.00", out)
        self.assertEqual(len(self.prompts()), 4)

    def test_killed_run_frees_the_slot_and_stops_claude(self):
        self.put(mode="wait")
        pid = int(re.search(r"pid=(\d+)", self.start(1).stdout).group(1))
        self.until((self.fake / "claude.json").exists)
        os.kill(pid, signal.SIGKILL)
        self.until(lambda: "slot-1 PR #1" in (s := self.tool("status").stdout) and "crashed" in s)
        mark = str(self.fake / "bin/claude").encode()

        def claude_alive():
            for p in Path("/proc").glob("[0-9]*/cmdline"):
                try:
                    if mark in p.read_bytes():
                        return True
                except OSError:
                    pass
            return False

        self.until(lambda: not claude_alive())
        self.put(mode="PASS")
        self.start(1)  # the same PR can run again, in the same slot
        self.finish()


if __name__ == "__main__":
    unittest.main()
