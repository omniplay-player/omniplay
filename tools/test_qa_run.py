#!/usr/bin/env python3
"""Tests of tools/qa_run.py (issue #1048). The tool runs from a copy in a temporary git repo with a temporary home
and fake claude-api, claude, gh, herdr, headless.sh and player commands. No network, no real claude, no window.

  python3 -I tools/test_qa_run.py"""
import hashlib
import io
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import tarfile
import tempfile
import time
import unittest
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
KEY = "sk-ant-fake-for_tests"
SID = "11111111-2222-3333-4444-555555555555"

# Each fake reads its orders from $FAKE_DIR. The fake claude-api finds `claude` in PATH, like the real one.
FAKE_API = r'''#!/usr/bin/env python3
import json, os, subprocess, sys, time
from pathlib import Path
d = Path(os.environ["FAKE_DIR"])
if sys.argv[1:] == ["status"]:
    print((d / "status").read_text())
    print("stderr sk-ant-fake-for_tests", file=sys.stderr)
    sys.exit(int((d / "status-exit").read_text()))
(d / "api.json").write_text(json.dumps({k: os.environ.get(k) for k in ("HOME", "PATH", "CLAUDE_API_NOTE", "OTHER_VAR")} | {"argv": sys.argv[1:]}))
with open(d / "order", "a") as f:
    f.write("claude\n")
r = subprocess.run(["claude", "-p", *sys.argv[1:]], env=dict(os.environ, ANTHROPIC_API_KEY="sk-ant-fake-for_tests"))
ledger = Path.home() / ".local/state/claude-api/ledger.tsv"
ledger.parent.mkdir(parents=True, exist_ok=True)
with open(ledger, "a") as f:
    f.write(f"{time.strftime('%Y-%m-%dT%H:%M:%S%z')}\t0.25\t{os.getcwd()}\t-\t{os.environ['CLAUDE_API_NOTE']}\n")
sys.exit(r.returncode)
'''
FAKE_CLAUDE = r'''#!/usr/bin/env python3
import json, os, subprocess, sys, time
from pathlib import Path
d = Path(os.environ["FAKE_DIR"])
mode = (d / "mode").read_text()
(d / "claude.json").write_text(json.dumps({"argv": sys.argv[1:], "cwd": os.getcwd(), "sid": os.getsid(0),
    "env": {k: v for k, v in os.environ.items() if k != "ANTHROPIC_API_KEY"}}))
if mode == "wait":
    while not (d / "go").exists():
        time.sleep(0.05)
if mode == "sleep":
    time.sleep(60)
if mode == "headless":
    (d / "claude-names").write_text(" ".join(os.environ))
    subprocess.run(["tools/headless.sh", "./target/release/omniplay", "--version"], check=True, stdout=sys.stderr)
work = Path(sys.argv[sys.argv.index("--add-dir") + 1])
if (d / "report").exists():
    (work / "report.md").write_text((d / "report").read_text())
if mode in ("PASS", "FAIL", "late-error"):
    c = json.loads((d / "comments").read_text())
    c.append({"id": f"new{len(c)}", "viewerDidAuthor": True, "body": "【qa】\n\n# T 驗收\n\n**qa-p：** " + ("FAIL" if mode == "FAIL" else "PASS") + "\n\nx"})
    (d / "comments").write_text(json.dumps(c))
if mode == "text":
    print("not json"); sys.exit(0)
print(json.dumps({"session_id": "11111111-2222-3333-4444-555555555555", "is_error": mode == "is_error", "num_turns": 3, "total_cost_usd": 0.25,
    "modelUsage": {"m-1": {"inputTokens": 10, "outputTokens": 20, "cacheReadInputTokens": 300, "cacheCreationInputTokens": 40}},
    "permission_denials": [{"tool_name": "Bash"}] if mode == "denied" else [], "result": "sk-ant-fake-for_tests"}))
sys.exit(1 if mode in ("exit1", "late-error") else 0)
'''
FAKE_GH = r'''#!/usr/bin/env python3
import json, os, sys
from pathlib import Path
d = Path(os.environ["FAKE_DIR"])
prs = json.loads((d / "prs").read_text())  # {number: [state, merge commit]}
if sys.argv[1:3] == ["pr", "view"]:
    if (d / "no-pr-view").exists():
        sys.exit("fake pr view failure")
    state, commit = prs[sys.argv[3]]
    print(json.dumps({"state": state, "mergeCommit": commit and {"oid": commit}}))
    sys.exit()
assert sys.argv[1:3] == ["issue", "view"], sys.argv
print(json.dumps({"title": (d / "title").read_text(), "comments": json.loads((d / "comments").read_text()),
                  "closedByPullRequestsReferences": [{"number": int(n)} for n in prs]}))
'''
FAKE_HERDR = r'''#!/usr/bin/env python3
import json, os, sys
from pathlib import Path
with open(Path(os.environ["FAKE_DIR"]) / "herdr", "a") as f:
    f.write(json.dumps(sys.argv[1:]) + "\n")
'''
FAKE_HEADLESS = """#!/bin/sh
echo "display $* $NF_HEADLESS $HOME ${ANTHROPIC_API_KEY:-nokey}" >> "$FAKE_DIR/order"
[ "$1" != --stop ] || exit 0
[ ! -e "$FAKE_DIR/no-display" ] || exit 1
exec "$@"
"""
FAKE_PLAYER = """#!/bin/sh
echo "$HOME" > "$FAKE_DIR/player-home"
if [ "$1" = yt-play ]; then
    echo "$0 $* $HOME $XDG_CONFIG_HOME $NF_HEADLESS $NF_HEADLESS_TIMEOUT ${ANTHROPIC_API_KEY:-nokey}" > "$FAKE_DIR/played"
    echo "shown=480"
    exit "$(cat "$FAKE_DIR/play-exit")"
fi
echo "omniplay 1.2.3 ($(cat "$FAKE_DIR/commit"))"
"""


def comment(i, verdict, mine=True, head="【qa】\n\n"):
    return {"id": i, "viewerDidAuthor": mine, "body": f"{head}# T\n\n**qa-p：** {verdict}\n\nx"}


@unittest.skipUnless(sys.platform.startswith("linux"), "qa_run.py is for Linux (flock, /proc)")
class QaRun(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.addCleanup(tmp.cleanup)
        self.d = Path(tmp.name).resolve()
        self.tree, self.home, self.fake = self.d / "main", self.d / "home", self.d / "fake"
        for p in (self.tree / "tools/hooks", self.tree / "target/release", self.tree / "docs", self.home, self.fake / "bin"):
            p.mkdir(parents=True)
        for f in ("qa_run.py", "claude_run.py"):
            shutil.copy(TOOLS / f, self.tree / "tools")
        for f in ("notify_roles.py", "roles.json", "review_guard.py", "qa_guard.py"):
            shutil.copy(TOOLS / "hooks" / f, self.tree / "tools/hooks")
        for path, text in ((self.fake / "bin/claude-api", FAKE_API), (self.fake / "bin/claude", FAKE_CLAUDE), (self.fake / "bin/gh", FAKE_GH),
                           (self.fake / "bin/herdr", FAKE_HERDR), (self.tree / "tools/headless.sh", FAKE_HEADLESS),
                           (self.tree / "target/release/omniplay", FAKE_PLAYER)):
            path.write_text(text, encoding="utf-8")
            path.chmod(0o755)
        self.git("init", "-q", "-b", "main")
        self.git("config", "user.name", "t")
        self.git("config", "user.email", "t@example.com")
        self.git("add", "tools")
        self.git("commit", "-qm", "base")
        self.base = self.git("rev-parse", "HEAD")
        self.put(commit=self.base[:8], prs=json.dumps({"5": ["MERGED", self.base]}))
        self.put(mode="PASS", title="[TD-X] x", comments="[]", report="# TD-X 驗收\n\n**qa-p：** PASS\n", status=self.status("199.49"), **{"status-exit": "0", "play-exit": "0"})
        self.runs = self.home / ".cache/omniplay/qa-runs"
        drop = ("NF_ROLES_FILE", "HERDR_BIN_PATH", "ANTHROPIC_API_KEY", "GH_CONFIG_DIR", "NF_HEADLESS")
        env = {k: v for k, v in os.environ.items() if k not in drop and not k.startswith(("GIT_", "QA_", "REVIEW_", "XDG_"))}
        self.path = f"{self.fake / 'bin'}:{env['PATH']}"
        self.env = dict(env, HOME=str(self.home), PATH=self.path, FAKE_DIR=str(self.fake), QA_RUN_CLAUDE=str(self.fake / "bin/claude-api"),
                        API_USAGE_FILE=str(self.d / "usage/usage.jsonl"), OTHER_VAR="kept", OMNIPLAY_YT_ABR="f38", NFVIEW_UI_LAYOUT="1",
                        NF_HEADLESS="desktop", NF_HEADLESS_X11="1")

    def git(self, *a, check=True):
        return subprocess.run(["git", "-C", str(self.tree), *a], check=check, capture_output=True, encoding="utf-8").stdout.strip()

    def status(self, left):
        return f"本期 2026-12-27～2027-01-19：已用 $0.51／$200，剩 ${left}，還有 23 天，平均每天要用 $8.67"

    def put(self, **files):
        for k, v in files.items():
            (self.fake / k).write_text(v, encoding="utf-8")

    def tool(self, *a, **env):
        return subprocess.run([sys.executable, "-I", str(self.tree / "tools/qa_run.py"), *map(str, a)], env=dict(self.env, **env),
                              cwd=self.d, capture_output=True, encoding="utf-8", timeout=60)

    def start(self, *a, code=0, **env):
        r = self.tool("start", *(a or ("TD-X", 77)), **env)
        self.assertEqual(r.returncode, code, r.stdout + r.stderr)
        if code == 0:
            self.pid = int(re.search(r"pid=(\d+)", r.stdout).group(1))
            self.addCleanup(self.stop, self.pid)
            self.run_dir = self.home / re.search(r"run=~/(\S+)", r.stdout).group(1)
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
        self.fail("timeout; logs: " + "".join(p.read_text(encoding="utf-8") for p in self.runs.glob("*/run.log")))

    def finish(self):
        """Wait for the end of the run; its record and the text for pm."""
        self.until(lambda: not (self.runs / "slot-1.lock").read_text(encoding="utf-8"))
        rec = json.loads((self.run_dir / "result.json").read_text(encoding="utf-8"))
        return rec, self.prompts()[-1][-1]

    def result(self, mode="PASS", *a, **env):
        self.put(mode=mode)
        self.start(*a, **env)
        rec, text = self.finish()
        return rec["qa_run"]["result"], text

    def prompts(self):
        f = self.fake / "herdr"
        return [json.loads(l) for l in f.read_text(encoding="utf-8").splitlines()] if f.exists() else []

    def claude(self):
        return json.loads((self.fake / "claude.json").read_text(encoding="utf-8"))

    def order(self):
        return (self.fake / "order").read_text(encoding="utf-8").splitlines()

    def check_script_rules(self, prompt):
        self.assertIn("log 有 `bad item` 時，先核對動作的格式，再判斷能不能測。", prompt)
        self.assertIn("可以在 `env` 後面加 `NFVIEW_UI_LAYOUT=1`", prompt)

    def check_evidence_rules(self, prompt):
        """The rules come before the example of the report, and the example has the only result line."""
        rules, example = prompt.split("有做的條件都通過才是 PASS：\n\n# ")
        self.assertIn("結論只寫有指令輸出或截圖的項目", rules)
        self.assertIn("同一個操作做了多次時，每次的結果都要寫", rules)
        self.assertEqual(re.findall(r"^\*\*qa-p：.*$", prompt, re.M), ["**qa-p：** PASS"])
        self.assertIn("**qa-p：** PASS\n", example)

    # ---- results ----

    def test_pass(self):
        res, text = self.result()
        self.assertEqual(res, "PASS")
        self.assertRegex(text, r"^qa-p TD-X #77 PASS，見 ~/\.cache/omniplay/qa-runs/TD-X-\d{8}-\d{6}/result\.json$")
        pane = json.loads((TOOLS / "hooks/roles.json").read_text(encoding="utf-8"))["pm"]
        self.assertEqual([p[:3] for p in self.prompts()], [["agent", "prompt", pane]])

    def test_fail(self):
        self.put(comments=json.dumps([comment("old", "PASS")]))
        self.assertEqual(self.result("FAIL")[0], "FAIL")

    def test_no_verdict_ignores_other_comments(self):
        old = [comment("old", "PASS")]
        self.put(comments=json.dumps(old), mode="wait")
        self.start()
        self.until((self.fake / "claude.json").exists)
        self.put(comments=json.dumps(old + [comment("a", "PASS", mine=False), comment("b", "PASS", head="【swe】\n\n"), comment("c", "PASS|FAIL"),
                                            {"id": "d", "viewerDidAuthor": True, "body": "【qa】\n\n驗收 PASS"}]), go="")
        rec, text = self.finish()
        self.assertEqual(rec["qa_run"]["result"], "NO_VERDICT")
        self.assertIn("NO_VERDICT", text)
        self.assertFalse((self.tree / "docs/qa").exists(), "the report of a run without a verdict was committed")

    def test_errors(self):
        for mode, note in (("exit1", "結束碼 1"), ("is_error", "ERROR"), ("text", "ERROR"), ("late-error", "已有這次的判定 PASS")):
            with self.subTest(mode):
                res, text = self.result(mode)
                self.assertEqual(res, "ERROR")
                self.assertIn(note, text)
                self.assertIn("--stop", self.order()[-1])
                time.sleep(1.1)  # the run directory is named after the second

    def test_timeout_is_error(self):
        res, text = self.result("sleep", QA_RUN_TIMEOUT="1")
        self.assertEqual(res, "ERROR")
        self.assertIn("逾時", text)
        self.assertIn("--stop", self.order()[-1])

    def test_denied_tools_are_named(self):
        self.assertIn("被拒的工具：Bash", self.result("denied")[1])

    def test_too_little_or_unknown_money_does_not_start_claude(self):
        for status, code, why in ((self.status("1.99"), "0", "不足 $2"), (self.status("9.00"), "1", "讀不到"), ("", "0", "讀不到")):
            with self.subTest(why):
                self.put(status=status, **{"status-exit": code})
                res, text = self.result()
                self.assertEqual(res, "ERROR")
                self.assertIn(why, text)
                self.assertFalse((self.fake / "order").exists(), "claude or the display was started")
                self.assertFalse((self.d / "usage").exists(), "a usage row without a run")
                time.sleep(1.1)

    def no_claude(self, why):
        res, text = self.result()
        self.assertEqual(res, "NO_VERDICT")
        self.assertIn("執行檔太舊", text)
        self.assertIn(why, text)
        self.assertFalse((self.fake / "order").exists(), "claude or the display was started")
        self.assertFalse((self.d / "usage").exists(), "a usage row without a run")
        time.sleep(1.1)  # the run directory is named after the second

    def test_old_player_does_not_start_claude(self):
        self.git("commit", "-q", "--allow-empty", "-m", "merged")
        merged = self.git("rev-parse", "HEAD")
        self.put(prs=json.dumps({"5": ["MERGED", self.base], "6": ["MERGED", merged]}))
        self.no_claude("PR #6")
        self.put(commit="0" * 8)
        self.no_claude("PR #5")
        self.put(commit="unknown")
        self.no_claude("--version")
        self.git("commit", "-q", "--allow-empty", "-m", "later")
        self.put(commit=self.git("rev-parse", "--short=8", "HEAD"))
        self.assertEqual(self.result()[0], "PASS")

    def test_no_merged_pr_does_not_start_claude(self):
        for prs in ({}, {"5": ["OPEN", None], "6": ["CLOSED", None]}):
            with self.subTest(prs):
                self.put(prs=json.dumps(prs))
                self.no_claude("找不到 issue #77 合併的 PR")

    def test_failed_pr_view_is_error(self):
        """Not NO_VERDICT: it is not known if the player is too old."""
        self.put(**{"no-pr-view": ""})
        res, text = self.result()
        self.assertEqual(res, "ERROR")
        self.assertIn("RuntimeError，見 run.log", text)
        self.assertIn("gh pr view exit 1: fake pr view failure", (self.run_dir / "run.log").read_text(encoding="utf-8"))
        self.assertFalse((self.fake / "order").exists(), "claude or the display was started")
        self.assertFalse((self.d / "usage").exists(), "a usage row without a run")

    # ---- command and environment ----

    def test_command(self):
        self.result()
        a = self.claude()["argv"]
        self.assertEqual(a[0], "-p")
        self.assertTrue(a[1].startswith("請執行 issue #77 的合併後實測（TD-X）"))
        self.assertIn(f"omniplay 1.2.3 ({self.base[:8]})", a[1])
        self.assertNotIn("不留言", a[1])
        self.check_evidence_rules(a[1])
        self.check_script_rules(a[1])
        self.assertIn(f"python3 tools/issue.py comment 77 --role qa --body-file {self.run_dir}/work/report.md", a[1])
        opt = dict(zip(a[2::2], a[3::2]))
        self.assertEqual((opt["--model"], opt["--output-format"], opt["--permission-mode"], opt["--setting-sources"]),
                         ("haiku", "json", "dontAsk", "project"))
        self.assertEqual(opt["--disallowedTools"], "Edit,NotebookEdit,AskUserQuestion")
        self.assertEqual(opt["--allowedTools"].split(","), [
            "Read", "Grep", "Glob", "Write", "Bash(tools/headless.sh:*)", "Bash(python3 tools/issue.py comment:*)", "Bash(sha256sum:*)",
            "Bash(ldd:*)", "Bash(git log:*)", "Bash(gh issue view:*)", "Bash(gh pr view:*)"])
        self.assertEqual(Path(self.claude()["cwd"]), self.tree)
        self.assertNotEqual(self.claude()["sid"], os.getsid(0))

    def test_environment(self):
        self.result()
        api, env, home = json.loads((self.fake / "api.json").read_text(encoding="utf-8")), self.claude()["env"], self.run_dir / "home"
        self.assertEqual(api["HOME"], str(self.home))  # claude-api needs its key and ledger
        self.assertEqual(api["PATH"], f"{self.run_dir}/bin:{self.path}")
        self.assertEqual(api["CLAUDE_API_NOTE"], "qa TD-X")
        self.assertEqual(env["PATH"], self.path)
        self.assertEqual({k: env[k] for k in ("HOME", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME", "XDG_STATE_HOME")},
                         {"HOME": str(home), "XDG_CONFIG_HOME": f"{home}/.config", "XDG_DATA_HOME": f"{home}/.local/share",
                          "XDG_CACHE_HOME": f"{home}/.cache", "XDG_STATE_HOME": f"{home}/.local/state"})
        self.assertEqual((env["QA_GUARD_ISSUE"], env["NF_HEADLESS"], env["GH_CONFIG_DIR"], env["OTHER_VAR"]),
                         ("77", "nftest-qa", f"{self.home}/.config/gh", "kept"))
        self.assertFalse({"OMNIPLAY_YT_ABR", "NFVIEW_UI_LAYOUT", "NF_HEADLESS_X11"} & set(env))
        self.assertEqual((self.fake / "player-home").read_text(encoding="utf-8").strip(), str(home))

    def test_no_player_variable_of_the_starter_stays(self):
        """Also not the ones that qa_guard.py allows on the command line."""
        self.result(NFPLAY_MAX_HEIGHT="720", OMNIPLAY_FOO="1", OMNIPLAY_NO_AUDIO="1", NFVIEW_UI_SCRIPT="1:shot=/x/a.png")
        self.assertEqual([k for k in self.claude()["env"] if k.startswith(("NFPLAY_", "NFVIEW_", "OMNIPLAY_"))], [])

    def test_the_hook_accepts_the_environment_of_claude(self):
        self.result()
        c = self.claude()
        hook, = json.loads((self.run_dir / "guard.json").read_text(encoding="utf-8"))["hooks"]["PreToolUse"]
        self.assertNotIn("matcher", hook)
        report = self.run_dir / "work/report.md"
        for tool, args, deny in (("Bash", {"command": "tools/headless.sh ./target/release/omniplay --version"}, False),
                                 ("Bash", {"command": f"python3 tools/issue.py comment 77 --role qa --body-file {report}"}, False),
                                 ("Bash", {"command": "python3 tools/nflease.py status"}, True),
                                 ("Write", {"file_path": str(report)}, False), ("Write", {"file_path": str(self.tree / "x")}, True)):
            r = subprocess.run(hook["hooks"][0]["command"], shell=True, capture_output=True, encoding="utf-8", env=c["env"],
                               input=json.dumps({"tool_name": tool, "tool_input": args, "cwd": c["cwd"]}))
            self.assertEqual((r.returncode, "deny" in r.stdout), (0, deny), (args, r.stdout, r.stderr))

    def test_every_allowed_bash_prefix_is_in_the_guard(self):
        sys.path[:0] = [str(TOOLS), str(TOOLS / "hooks")]
        import qa_guard
        import qa_run
        self.assertEqual({p[5:-3] for p in qa_run.ALLOWED if p.startswith("Bash(")}, set(qa_guard.PREFIXES))

    def test_display_starts_before_the_key_and_stops(self):
        self.result()
        self.assertEqual(self.order(), [f"display true nftest-qa {self.home} nokey", "claude", f"display --stop nftest-qa {self.home} nokey"])

    def test_real_headless_script_drops_the_key(self):
        """The real script with fake pgrep, pkill, pactl and KWin (dbus-run-session). The player and KWin write the names
        of their variables. The display is found the first time and gone the second time, so claude's command starts it."""
        shutil.copy(TOOLS / "headless.sh", self.tree / "tools")
        names = "#!/usr/bin/env python3\nimport os, socket\nopen(os.environ['FAKE_DIR'] + '/%s', 'w').write(' '.join(os.environ))\n"
        for name, text in (("pgrep", '#!/bin/sh\n[ ! -e "$FAKE_DIR/claude.json" ]\n'), ("pkill", "#!/bin/sh\n"), ("pactl", "#!/bin/sh\necho 1 nfnull x\n"),
                           ("dbus-run-session", names % "kwin-names" + "s = socket.socket(socket.AF_UNIX)\ns.bind('nftest-qa')\n")):
            f = self.fake / "bin" / name
            f.write_text(text, encoding="utf-8")
            f.chmod(0o755)
        run = self.d / "r"
        run.mkdir()
        # A socket path has at most 107 bytes: bind with a relative one.
        kwin = self.fake / "bin/dbus-run-session"
        kwin.write_text(kwin.read_text(encoding="utf-8").replace("s = socket", "os.chdir(os.environ['XDG_RUNTIME_DIR'])\ns = socket"), encoding="utf-8")
        (self.tree / "target/release/omniplay").write_text(names % "player-names" + f"print('omniplay 1.2.3 ({self.base[:8]})')\n", encoding="utf-8")
        res, _ = self.result("headless", XDG_RUNTIME_DIR=str(run), CLAUDE_CODE_OAUTH_TOKEN="fake")
        self.assertEqual(res, "NO_VERDICT")
        self.assertIn("ANTHROPIC_API_KEY", (self.fake / "claude-names").read_text(encoding="utf-8").split())
        for f in ("kwin-names", "player-names"):
            found = (self.fake / f).read_text(encoding="utf-8").split()
            self.assertIn("FAKE_DIR", found)
            self.assertFalse({"ANTHROPIC_API_KEY", "CLAUDE_CODE_OAUTH_TOKEN"} & set(found), f)
        self.assertIn("WAYLAND_DISPLAY", found)  # the player ran in the script

    def test_no_display_is_error(self):
        self.put(**{"no-display": ""})
        res, _ = self.result()
        self.assertEqual(res, "ERROR")
        self.assertNotIn("claude", self.order())
        self.assertIn("--stop", self.order()[-1])

    def test_key_is_in_no_file_and_no_message(self):
        r = self.start()
        self.finish()
        s = self.tool("status")
        text = r.stdout + r.stderr + s.stdout + s.stderr + json.dumps(self.prompts())
        text += "".join(p.read_text(encoding="utf-8") for p in self.runs.rglob("*") if p.is_file())
        self.assertIn("[redacted]", text)
        self.assertFalse(KEY in text, "the key was written")

    def test_usage_row(self):
        self.result()
        row, = [json.loads(l) for l in (self.d / "usage/usage.jsonl").read_text(encoding="utf-8").splitlines()]
        row.pop("ts")
        self.assertEqual(row, {"project": "netflix-linux-poc", "role": "qa", "note": "qa TD-X", "model": "m-1", "session_id": SID, "num_turns": 3,
                               "input_tokens": 10, "output_tokens": 20, "cache_creation_tokens": 40, "cache_read_tokens": 300,
                               "total_cost_usd": 0.25, "result": "PASS"})

    # ---- start: refused, slot ----

    def test_refused_starts(self):
        self.assertIn("不是 TD-Y 的 issue", self.start("TD-Y", 77, code=1).stderr)
        self.start("../x", 77, code=1)
        self.start("TD-X", 77, "--brief", "missing", code=1)
        self.start("TD-X", 77, "--release", self.d, code=1)
        self.start("v1.2.3", 77, "--release", self.d, code=1)
        (self.tree / "target/release/omniplay").unlink()
        self.assertIn("先在主 tree build", self.start(code=1).stderr)
        self.assertFalse((self.fake / "order").exists())
        self.assertIn("slot-1 空", self.tool("status").stdout)

    def test_brief(self):
        (self.d / "b.md").write_text("看 {x}", encoding="utf-8")
        self.start("TD-X", 77, "--brief", "b.md")
        self.finish()
        self.assertIn("看 {x}", self.claude()["argv"][1])

    def test_one_slot_and_status(self):
        self.put(mode="wait")
        self.start()
        self.assertIn("名額已滿", self.start("TD-X", 77, code=2).stderr)
        self.assertRegex(self.tool("status").stdout, r"slot-1 TD-X #77 started=\S+ \S+ running pid=\d+\n")
        self.put(go="")
        self.finish()
        self.assertRegex(self.tool("status").stdout, r"^slot-1 空\n.* qa TD-X \$0\.25\ntoday total=\$0\.25\n$")

    def test_killed_run_frees_the_slot(self):
        self.put(mode="wait")
        self.start()
        self.until((self.fake / "claude.json").exists)
        os.kill(self.pid, signal.SIGKILL)
        self.until(lambda: "crashed" in self.tool("status").stdout)
        time.sleep(1.1)
        self.assertEqual(self.result()[0], "PASS")

    # ---- report ----

    def test_report_is_committed_alone(self):
        (self.tree / "other").write_text("x", encoding="utf-8")
        self.git("add", "other")
        self.result()
        self.assertEqual(self.git("log", "-1", "--format=%s", "--name-only").split("\n"), ["qa: TD-X (qa-p)", "", "docs/qa/TD-X.md"])
        self.assertEqual(self.git("show", "HEAD:docs/qa/TD-X.md"), "# TD-X 驗收\n\n**qa-p：** PASS")
        self.assertEqual(self.git("diff", "--cached", "--name-only"), "other")

    def test_report_is_added_to_an_old_one(self):
        old = self.tree / "docs/qa/TD-X.md"
        old.parent.mkdir()
        old.write_text("# 舊\n", encoding="utf-8")
        self.git("add", "docs")
        self.git("commit", "-qm", "old")
        self.result()
        self.assertEqual(old.read_text(encoding="utf-8"), "# 舊\n\n---\n\n# TD-X 驗收\n\n**qa-p：** PASS\n")

    def not_committed(self, why):
        head = self.git("rev-parse", "HEAD")
        res, text = self.result()
        self.assertEqual(res, "PASS")
        self.assertIn(f"報告沒有 commit：{why}", text)
        self.assertEqual(self.git("rev-parse", "HEAD"), head)
        return re.search(r"qa_run\.py commit (\S+?)）", text).group(1)

    def test_merge_blocks_the_commit_and_commit_does_it_later(self):
        mark = self.tree / ".git/MERGE_HEAD"
        mark.write_text(self.git("rev-parse", "HEAD") + "\n", encoding="utf-8")
        run = self.not_committed("主 tree 正在合併")
        self.assertIn("正在合併", self.tool("commit", run).stderr)
        mark.unlink()
        self.assertEqual(self.tool("commit", run).returncode, 0)
        self.assertTrue((self.tree / "docs/qa/TD-X.md").exists())
        self.assertIn("已經 commit", self.tool("commit", run).stderr)
        self.assertEqual(self.tool("commit", "../x").returncode, 1)

    def test_release_blocks_the_commit(self):
        def release(tree):
            (tree / "tools/release.py").write_text("import time; time.sleep(60)", encoding="utf-8")
            p = subprocess.Popen([sys.executable, "-I", "tools/release.py", "publish", "1.0.0"], cwd=tree)
            self.addCleanup(p.wait)
            self.addCleanup(p.kill)
            return p

        ours = release(self.tree)
        run = self.not_committed("出版期間")
        ours.kill()
        ours.wait()
        (self.d / "other/tools").mkdir(parents=True)
        release(self.d / "other")  # another repo does not count
        self.assertEqual(self.tool("commit", run).returncode, 0)

    def test_private_text_blocks_the_commit(self):
        for text in ("見 /home/x/a", "見 /tmp/claude-1/a", f"見 {self.home}/a", KEY):
            with self.subTest(text):
                self.put(report=text)
                self.not_committed("report.md 有本機路徑或 key")
                time.sleep(1.1)

    def test_other_blocks(self):
        (self.fake / "report").unlink()
        self.not_committed("沒有可讀的 report.md")
        self.put(report="x")
        (self.tree / "docs/qa").mkdir()
        (self.tree / "docs/qa/TD-X.md").write_text("別人的", encoding="utf-8")
        time.sleep(1.1)
        self.not_committed("docs/qa/TD-X.md 有未提交的修改")
        self.assertEqual((self.tree / "docs/qa/TD-X.md").read_text(encoding="utf-8"), "別人的")

    def test_failed_commit_leaves_no_file(self):
        hook = self.tree / ".git/hooks/pre-commit"
        hook.parent.mkdir(exist_ok=True)
        hook.write_text("#!/bin/sh\nexit 1\n", encoding="utf-8")
        hook.chmod(0o755)
        self.not_committed("git commit 失敗")
        self.assertFalse((self.tree / "docs/qa/TD-X.md").exists())
        self.assertEqual(self.git("diff", "--cached", "--name-only"), "")

    # ---- release files ----

    def release(self, install="#!/bin/sh\nset -eu\nmkdir -p \"$HOME/.local/bin\"\ncp omniplay omniplay-ytbg \"$HOME/.local/bin\"\n", sums=lambda s: s):
        d = self.d / "release"
        d.mkdir()
        with tarfile.open(d / "omniplay-v1.2.3-x86_64-arch.tar.gz", "w:gz") as t:
            for name, data in (("install.sh", install.encode()), ("omniplay", FAKE_PLAYER.encode()), ("omniplay-ytbg", Path("/bin/true").read_bytes())):
                i = tarfile.TarInfo(name)
                i.size, i.mode = len(data), 0o755
                t.addfile(i, io.BytesIO(data))
        for n in ("omniplay-v1.2.3-x86_64-ubuntu.tar.gz", "omniplay-windows-1.2.3.exe", "omniplay-windows-1.2.3.zip"):
            (d / n).write_text(n, encoding="utf-8")
        text = "".join(f"{hashlib.sha256(f.read_bytes()).hexdigest()}  {f.name}\n" for f in sorted(d.iterdir()))
        (d / "SHA256SUMS").write_text(sums(text), encoding="utf-8")
        self.put(title="[v1.2.3] 出版驗收")
        (self.tree / "target/release/omniplay").unlink()  # not needed
        self.start("v1.2.3", 77, "--release", d, ANTHROPIC_API_KEY=KEY)
        self.finish()
        return (self.run_dir / "work/release/checks.txt").read_text(encoding="utf-8")

    def test_release(self):
        text = self.release()
        self.assertEqual(len(re.findall(r"^PASS sha256 ", text, re.M)), 4)
        for line in ("PASS SHA256SUMS 剛好是 4 個檔", "PASS Arch 版 install.sh 裝到暫時的 HOME，結束碼 0", "PASS Arch 版 ldd omniplay-ytbg，結束碼 0，not found 0 個",
                     f"PASS Arch 版 --version：omniplay 1.2.3 ({self.base[:8]})", "未執行（要容器）"):
            self.assertIn(line, text)
        self.assertEqual((self.fake / "player-home").read_text(encoding="utf-8").strip(), f"{self.run_dir}/work/release/home")
        self.assertFalse((self.home / ".local/bin").exists())
        release = f"{self.run_dir}/work/release"
        self.assertIn("PASS Arch 版 yt-play aqz-KE-bpKQ 20（未登入），結束碼 0\n", text)
        self.assertEqual((self.fake / "played").read_text(encoding="utf-8").strip(),
                         f"{release}/home/.local/bin/omniplay yt-play aqz-KE-bpKQ 20 {release}/home {release}/home/.config nftest-qa 120 nokey")
        self.assertEqual(Path(release, "yt-play.log").read_text(encoding="utf-8"), "shown=480\n")
        self.assertEqual([" ".join(l.split()[:2]) for l in self.order()],
                         ["display true", f"display {release}/home/.local/bin/omniplay", "claude", "display --stop"])
        self.assertIn(f"{release}/yt-play.log", self.claude()["argv"][1])
        self.assertIn("未執行（要 root）", self.claude()["argv"][1])
        self.check_evidence_rules(self.claude()["argv"][1])
        self.check_script_rules(self.claude()["argv"][1])
        self.assertTrue((self.tree / "docs/qa/v1.2.3.md").exists())

    def test_release_that_does_not_play(self):
        self.put(**{"play-exit": "1"})
        self.assertIn("FAIL Arch 版 yt-play aqz-KE-bpKQ 20（未登入），結束碼 1\n", self.release())

    def test_release_needs_its_own_issue(self):
        (self.d / "SHA256SUMS").write_text("", encoding="utf-8")
        self.assertIn("不是 v1.2.3 的 issue", self.start("v1.2.3", 77, "--release", self.d, code=1).stderr)

    def test_release_with_a_wrong_sum_is_not_installed(self):
        text = self.release(sums=lambda s: re.sub(r"^[0-9a-f]{64}(?=  omniplay-v1\.2\.3-x86_64-arch)", "0" * 64, s, flags=re.M))
        self.assertIn("FAIL sha256 omniplay-v1.2.3-x86_64-arch.tar.gz", text)
        self.assertIn("FAIL Arch 版沒有安裝", text)
        self.assertIn("FAIL Arch 版沒有播放", text)
        self.assertFalse((self.run_dir / "work/release/arch").exists())
        self.assertFalse((self.fake / "played").exists())

    def test_release_with_a_failed_install(self):
        text = self.release(install="echo \"$HOME: broken\" >&2; exit 3\n")
        self.assertIn("FAIL Arch 版 install.sh 裝到暫時的 HOME，結束碼 3：<work>/release/home: broken", text)


if __name__ == "__main__":
    unittest.main()
