#!/usr/bin/env python3
"""Tests of tools/swe_run.py (issue #1138). The tool runs from a copy in a temporary git repo with a temporary home and
fake claude-api, claude, gh and herdr commands. No GitHub, no real claude, no key.

Results uses a fake pasta and bwrap, so it also runs where these are missing. The Sandbox classes use the real
ones and are skipped without them.

  python3 -I tools/test_swe_run.py"""
import json
import os
import re
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

TOOLS = Path(__file__).resolve().parent
sys.path[:0] = [str(TOOLS), str(TOOLS / "hooks")]
import swe_run

KEY = "sk-ant-fake-for_tests"
SID = "11111111-2222-3333-4444-555555555555"
MISSING = [p for p in swe_run.PROGRAMS if not shutil.which(p)] + [p for p in ("/dev/net/tun",) if not os.path.exists(p)]

# Like the real one: bash, `claude` from PATH, in a command substitution. It gets a clean environment, so it finds its files
# next to itself.
FAKE_API = r'''#!/bin/bash
d=$(dirname "$(dirname "$0")")
if [ "$1" = status ]; then cat "$d/status"; exit 0; fi
env > "$d/api-env"
export ANTHROPIC_API_KEY=sk-ant-fake-for_tests
claude_bin=$(type -P claude)
out=$("$claude_bin" -p "$@") ; rc=$?
printf '%s\n' "$out"
exit $rc
'''
# `claude --version`, in front of the fakes in Python and sh. The file `version` is Python code for another answer.
VERSION_PY = f'''#!/usr/bin/env python3
import os, sys, time
if sys.argv[1:] == ["--version"]:
    f = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "version")
    exec(open(f).read() if os.path.exists(f) else "print('{swe_run.PROBED} (Claude Code)')")
    sys.exit()
'''
VERSION_SH = f'''#!/bin/sh
[ "$*" = --version ] && echo '{swe_run.PROBED} (Claude Code)' && exit
'''
# It runs the orders in the file `do` as Python code in the worktree. Before that it notes the files in HOME, and adds to the record of
# the session as the real one does.
FAKE_CLAUDE = VERSION_PY + r'''
import json, os, sys, time
from pathlib import Path
d = Path(__file__).resolve().parent.parent
(d / "claude.json").write_text(json.dumps({"argv": sys.argv[1:], "cwd": os.getcwd(), "env": dict(os.environ)}))
work = Path(sys.argv[sys.argv.index("--add-dir") + 1])
def pr(text):
    (work / "pr.md").write_text(text)
home = Path(os.environ["HOME"])
(d / "home.json").write_text(json.dumps({str(p.relative_to(home)): p.read_text() for p in home.rglob("*") if p.is_file()}))
record = home / ".claude/projects/-x/11111111-2222-3333-4444-555555555555.jsonl"
record.parent.mkdir(parents=True, exist_ok=True)
with open(record, "a") as f:
    f.write("turn\n")
exec((d / "do").read_text())
print(json.dumps({"session_id": "11111111-2222-3333-4444-555555555555", "is_error": False, "num_turns": 3, "total_cost_usd": 0.25,
    "modelUsage": {"m-1": {"inputTokens": 10, "outputTokens": 20}}, "permission_denials": [{"tool_name": "WebFetch"}],
    "result": "sk-ant-fake-for_tests"}))
'''
FAKE_GH = r'''#!/usr/bin/env python3
import json, sys
from pathlib import Path
d = Path(__file__).resolve().parent.parent
a = sys.argv[1:]
with open(d / "gh", "a") as f:
    f.write(json.dumps(a) + "\n")
if a[:2] == ["api", "user"]:
    print("me")
elif a[:2] == ["issue", "view"]:
    print((d / "issue").read_text())
elif a[:2] == ["pr", "list"]:
    print((d / "prs").read_text())
elif a[:2] == ["pr", "create"]:
    if (d / "no-pr").exists():
        sys.exit("fake failure")
    (d / "prs").write_text(json.dumps([{"number": 5, "url": "x"}]))
    print("https://example.com/pull/5")
'''
FAKE_HERDR = r'''#!/usr/bin/env python3
import json, sys
from pathlib import Path
with open(Path(__file__).resolve().parent.parent / "herdr", "a") as f:
    f.write(json.dumps(sys.argv[1:]) + "\n")
'''
# pasta and bwrap: drop the options and run what is behind "--".
FAKE_WRAP = r'''#!/bin/sh
echo "$(basename "$0") $*" >> "$(dirname "$(dirname "$0")")/wraps"
while [ "$1" != -- ]; do shift; done
shift
exec "$@"
'''
BODY = """**Assignee:** swe-N
**Scope:** `tools/a.py`、`docs/n.md`。不改 `tools/b.py`。
**Acceptance Criteria:** `tools/b.py`
"""


@unittest.skipUnless(sys.platform.startswith("linux"), "swe_run.py is for Linux")
class Base(unittest.TestCase):
    wraps = True

    def setUp(self):
        tmp = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.addCleanup(tmp.cleanup)
        self.d = Path(tmp.name).resolve()
        self.main, self.tree, self.home, self.fake = self.d / "main", self.d / "wt/TD-X", self.d / "home", self.d / "fake"
        for p in (self.main / "tools/hooks", self.main / "docs", self.home, self.fake / "bin"):
            p.mkdir(parents=True)
        for f in ("swe_run.py", "claude_run.py", "pr_queue.py", "issue.py"):
            shutil.copy(TOOLS / f, self.main / "tools")
        for f in ("notify_roles.py", "roles.json"):
            shutil.copy(TOOLS / "hooks" / f, self.main / "tools/hooks")
        fakes = {"claude-api": FAKE_API, "claude": FAKE_CLAUDE, "gh": FAKE_GH, "herdr": FAKE_HERDR}
        if self.wraps:
            fakes |= {"pasta": FAKE_WRAP, "bwrap": FAKE_WRAP}
        for name, text in fakes.items():
            (self.fake / "bin" / name).write_text(text, encoding="utf-8")
            (self.fake / "bin" / name).chmod(0o755)
        for name in ("tools/a.py", "tools/b.py", "docs/n.md"):
            (self.main / name).write_text("old\n", encoding="utf-8")
        (self.main / ".gitignore").write_text("__pycache__/\n*.local\n", encoding="utf-8")
        self.git(self.main, "init", "-q", "-b", "main")
        self.git(self.main, "config", "user.name", "t")
        self.git(self.main, "config", "user.email", "t@example.com")
        self.git(self.main, "add", ".")
        self.git(self.main, "commit", "-qm", "base")
        self.git(self.main, "init", "-q", "--bare", str(self.d / "origin"))
        self.git(self.main, "remote", "add", "origin", str(self.d / "origin"))
        self.git(self.main, "worktree", "add", "-q", str(self.tree), "-b", "TD-X")
        self.base = self.git(self.tree, "rev-parse", "HEAD")
        self.issue()
        self.put(prs="[]", status="已用 $0.51／$200，剩 $199.49，還有 23 天", do="Path('tools/a.py').write_text('new\\n')\npr('改 a\\n\\n說明')")
        self.runs = self.home / ".cache/omniplay/swe-runs"
        drop = ("NF_ROLES_FILE", "HERDR_BIN_PATH", "ANTHROPIC_API_KEY")
        env = {k: v for k, v in os.environ.items() if k not in drop and not k.startswith(("GIT_", "SWE_", "XDG_", "CLAUDE"))}
        self.env = dict(env, HOME=str(self.home), PATH=f"{self.fake / 'bin'}:{env['PATH']}", SWE_RUN_CLAUDE=str(self.fake / "bin/claude-api"),
                        API_USAGE_FILE=str(self.d / "usage/usage.jsonl"), GH_TOKEN="fake-token", OTHER_VAR="x")

    def git(self, tree, *a):
        return subprocess.run(["git", "-C", str(tree), *a], check=True, capture_output=True, encoding="utf-8").stdout.strip()

    def put(self, **files):
        for k, v in files.items():
            (self.fake / k).write_text(v, encoding="utf-8")

    def issue(self, comments=(), body=BODY, title="[TD-X] x", author="me", state="OPEN"):
        self.put(issue=json.dumps({"title": title, "body": body, "author": {"login": author}, "state": state, "labels": [], "comments": [
            {"body": b, "viewerDidAuthor": mine, "createdAt": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(t))} for b, mine, t in comments]}))

    def tool(self, *a, **env):
        return subprocess.run([sys.executable, "-I", str(self.main / "tools/swe_run.py"), *map(str, a)], env=dict(self.env, **env), cwd=self.d,
                              capture_output=True, encoding="utf-8", timeout=60)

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

    def until(self, fn, what=""):
        end = time.monotonic() + 20
        while time.monotonic() < end:
            if fn():
                return
            time.sleep(0.05)
        self.fail(f"timeout {what() if callable(what) else what}; logs: " + "".join(p.read_text(encoding="utf-8") for p in self.runs.glob("*/run-*.log")))

    def finish(self):
        self.until(lambda: not any(p.read_text(encoding="utf-8") for p in self.runs.glob("slot-*.lock")))
        time.sleep(max(0, 1.05 - time.time() % 1))  # files are named after the second
        return json.loads(sorted(self.run_dir.glob("run-*.json"))[-1].read_text(encoding="utf-8"))["swe_run"]

    def result(self, *a, do=None, **env):
        if do is not None:
            self.put(do=do)
        self.start(*a, **env)
        return self.finish()

    def lines(self, name):
        f = self.fake / name
        return [json.loads(l) for l in f.read_text(encoding="utf-8").splitlines()] if f.exists() else []

    def claude(self):
        return json.loads((self.fake / "claude.json").read_text(encoding="utf-8"))

    def head(self):
        return self.git(self.tree, "rev-parse", "HEAD")


class Results(Base):
    def test_pr(self):
        r = self.result()
        self.assertEqual((r["result"], r["notes"]), ("PR", []))
        self.assertEqual(self.git(self.tree, "log", "-1", "--format=%s"), "TD-X: 改 a")
        self.assertEqual(self.git(self.tree, "show", "--name-only", "--format=", "HEAD"), "tools/a.py")
        self.assertEqual(self.git(self.d / "origin", "rev-parse", "TD-X"), self.head())
        create, = [c for c in self.lines("gh") if c[:2] == ["pr", "create"]]
        self.assertIn("說明", create[create.index("--body") + 1])
        pane = json.loads((TOOLS / "hooks/roles.json").read_text(encoding="utf-8"))["platform"]
        self.assertEqual([p[2] for p in self.lines("herdr")], [pane])  # from issue.py only

    def needs_work(self, do, *why):
        r = self.result(do=do)
        self.assertEqual(r["result"], "NEEDS_WORK", r)
        for w in why:
            self.assertIn(w, "；".join(r["notes"]))
        self.assertEqual(self.head(), self.base)
        self.assertFalse([c for c in self.lines("gh") if c[:2] == ["pr", "create"]])
        c = [c for c in self.lines("gh") if c[:2] == ["issue", "comment"]][-1]
        self.assertIn("NEEDS_WORK", c[c.index("--body") + 1])
        pane = json.loads((TOOLS / "hooks/roles.json").read_text(encoding="utf-8"))["pm"]
        self.assertEqual(self.lines("herdr")[-1][2], pane)
        self.assertTrue(self.tree.is_dir())
        return c[c.index("--body") + 1]

    def test_no_change(self):
        self.needs_work("pr('x')", "沒有改動")

    def test_clarification(self):
        text = self.needs_work("Path('tools/a.py').write_text('n')\npr('x\\n\\nNeeds Clarification\\n缺 y')", "Needs Clarification")
        self.assertIn("缺 y", text)

    def test_bad_pr_text(self):
        change = "Path('tools/a.py').write_text('n')\n"
        self.put(secret="host secret")
        for do, why in (("", "沒有可讀的 pr.md"), ("pr(' ')", "空的"), ("pr('/home/' + 'someone/x')", "本機路徑"),
                        (f"os.symlink({str(self.fake / 'secret')!r}, work / 'pr.md')", "沒有可讀的"), ("os.mkfifo(work / 'pr.md')", "一般的檔")):
            with self.subTest(why):
                self.assertNotIn("host secret", self.needs_work(change + do, why))
                self.git(self.tree, "checkout", "-q", "tools/a.py")

    def error(self, why, **kw):
        return self.is_error(self.result(**kw), why)

    def is_error(self, r, why, roles=("coordinator",)):
        """The result is ERROR, and exactly these roles were told since the last call."""
        self.assertEqual(r["result"], "ERROR", r)
        self.assertIn(why, "；".join(r["notes"]))
        panes = json.loads((TOOLS / "hooks/roles.json").read_text(encoding="utf-8"))
        self.assertEqual([p[2] for p in self.lines("herdr")], [panes[n] for n in roles])
        (self.fake / "herdr").unlink()
        return r

    def version_error(self, why, *a):
        """Nothing was started, not even `claude-api status`; architect is told too."""
        for name in ("claude.json", "api-env"):
            (self.fake / name).unlink(missing_ok=True)
        self.put(status="")  # the version comes first: no message about the money
        r = self.is_error(self.result(*a), why, ("coordinator", "architect"))
        self.assertEqual((r["exit"], len(r["notes"])), (None, 1))
        self.assertFalse((self.fake / "claude.json").exists())
        self.assertFalse((self.fake / "api-env").exists())

    def test_version_not_probed(self):
        for version in ("9.9.9", swe_run.PROBED + "0", "v" + swe_run.PROBED):
            with self.subTest(version):
                self.put(version=f"print('{version} (Claude Code)')")
                self.version_error(f"claude 是 {version}，探測過的是 {swe_run.PROBED}，要重新探測")

    def test_version_not_readable(self):
        for what, do in {"exit code": f"print('{swe_run.PROBED}'); sys.exit(1)", "no output": "", "only stderr": f"print('{swe_run.PROBED}', file=sys.stderr)"}.items():
            with self.subTest(what):
                self.put(version=do)
                self.version_error("讀不到 claude 的版本")

    def test_version_timeout_and_missing_file(self):
        """A grandchild that keeps stdout open must not hold the run after the timeout."""
        self.put(version="import subprocess; subprocess.run(['sleep', '15'])")
        with mock.patch.object(swe_run, "VERSION_TIMEOUT", 0.5):
            t = time.monotonic()
            self.assertIn("讀不到", swe_run.version_problem(str(self.fake / "bin/claude")))
            self.assertLess(time.monotonic() - t, 10)
        self.assertIn("讀不到", swe_run.version_problem(str(self.fake / "bin/nothing")))

    def test_version_check_gets_no_key(self):
        self.put(version=f"open({str(self.d / 'version-env')!r}, 'w').write(repr(sorted(os.environ))); print('{swe_run.PROBED}')")
        self.assertEqual(self.result(ANTHROPIC_API_KEY=KEY)["result"], "PR")
        text = (self.d / "version-env").read_text(encoding="utf-8")
        self.assertIn("'HOME'", text)
        self.assertNotIn("ANTHROPIC", text)
        self.assertNotIn("OTHER_VAR", text)

    def test_resume_checks_the_version_and_keeps_the_home(self):
        self.result()
        (self.fake / "herdr").unlink()  # to platform

        def files():
            return {str(p.relative_to(self.run_dir)): (p.stat().st_ino, p.read_bytes() if p.is_file() else None) for p in (self.run_dir / "home").rglob("*")}
        before = files()
        self.put(version="print('9.9.9')")
        self.version_error("claude 是 9.9.9", "TD-X", 77, "--resume")
        self.assertEqual(files(), before)
        self.assertIn(f"home/.claude/projects/-x/{SID}.jsonl", before)

    def test_errors(self):
        change = "Path('tools/a.py').write_text('n')\npr('x')\n"
        self.error("結束碼 3", do=change + "sys.exit(3)")
        self.error("", do=change + "print('text'); sys.exit(0)")
        self.error("逾時", do=change + "time.sleep(60)", SWE_RUN_TIMEOUT="1")
        self.assertEqual(self.head(), self.base)

    def test_too_little_money(self):
        self.put(status="剩 $1.99，")
        self.error("不足 $2")
        self.assertFalse((self.fake / "claude.json").exists())
        self.assertFalse((self.d / "usage").exists())

    def test_no_sandbox_no_claude(self):
        for name in ("pasta", "bwrap", "setpriv"):
            with self.subTest(name):
                tools = self.d / f"bin-{name}"  # a PATH without the program, also when the machine has it
                tools.mkdir()
                for p in ("python3", "git", "timeout", "setpriv", "env", "gh", "herdr", "claude", "pasta", "bwrap"):
                    if p != name:
                        (tools / p).symlink_to(shutil.which(p, path=self.env["PATH"]))
                self.error(f"找不到 {name}", PATH=str(tools))
                self.assertFalse((self.fake / "claude.json").exists())
                self.assertFalse((self.fake / "api-env").exists())

    def test_failed_pr_keeps_the_commit_and_says_what_to_do(self):
        self.put(**{"no-pr": ""})
        self.error("tools/issue.py pr 77 --body-file ~/")
        self.assertNotEqual(self.head(), self.base)

    # ---- command, environment ----

    def test_command_and_environment(self):
        self.result()
        c, run = self.claude(), self.run_dir
        self.assertEqual(c["argv"][0], "-p")
        c["argv"].remove("--strict-mcp-config")
        opt = dict(zip(c["argv"][2::2], c["argv"][3::2]))
        self.assertRegex(opt.pop("--session-id"), r"^[0-9a-f-]{36}$")
        self.assertEqual(opt, {"--model": "haiku", "--output-format": "json", "--setting-sources": "", "--add-dir": str(run / "work"),
                               "--allowedTools": "Read,Grep,Glob,Edit,Write,Bash(python3:*),Bash(node:*),Bash(git diff:*),Bash(git log:*),Bash(git status:*)",
                               "--disallowedTools": "Read(//proc/**)"})
        self.assertEqual(c["cwd"], str(self.tree))
        env = c["env"]
        self.assertEqual((env["HOME"], env["PATH"], env["CLAUDE_CODE_SUBPROCESS_ENV_SCRUB"]), (str(run / "home"), "/usr/local/bin:/usr/bin", "1"))
        self.assertFalse({"GH_TOKEN", "OTHER_VAR", "SWE_RUN_CLAUDE"} & set(env))
        api = dict(l.split("=", 1) for l in (self.fake / "api-env").read_text(encoding="utf-8").splitlines() if "=" in l)
        self.assertEqual((api["HOME"], api["CLAUDE_API_NOTE"]), (str(self.home), "swe TD-X"))
        wraps = (self.fake / "wraps").read_text(encoding="utf-8")
        self.assertIn("pasta --config-net --no-map-gw -t none -u none -T none -U none -- ", wraps)
        self.assertIn("bwrap --unshare-all --share-net --unshare-pid --die-with-parent --new-session ", wraps)

    def test_prompt_has_only_our_comments(self):
        self.issue([("ours", True, 1), ("evil text", False, 2)])
        self.result()
        p = self.claude()["argv"][1]
        self.assertIn("用 Read 讀 `AGENTS.md`", p)
        self.assertIn("**Acceptance Criteria:**", p)
        self.assertIn("ours", p)
        self.assertNotIn("evil", p)
        self.assertIn("  - `docs/n.md`\n  - `tools/a.py`\n", p)

    def test_key_is_in_no_file_and_no_message(self):
        r = self.start()
        self.finish()
        s = self.tool("status")
        text = r.stdout + r.stderr + s.stdout + s.stderr + json.dumps(self.lines("herdr") + self.lines("gh"))
        text += "".join(p.read_text(encoding="utf-8") for p in self.runs.rglob("*") if p.is_file())
        self.assertIn("[redacted]", text)
        self.assertFalse(KEY in text or KEY in (self.fake / "wraps").read_text(encoding="utf-8"), "the key was written")

    def test_usage_row(self):
        self.result()
        row, = [json.loads(l) for l in (self.d / "usage/usage.jsonl").read_text(encoding="utf-8").splitlines()]
        self.assertEqual((row["role"], row["note"], row["result"], row["total_cost_usd"]), ("swe", "swe TD-X", "PR", 0.25))

    # ---- start ----

    def test_refused_starts(self):
        self.start("../x", 77, code=1)
        self.assertIn("worktree", self.start("TD-Y", 77, code=1).stderr)
        self.assertIn("沒有可以接續", self.start("TD-X", 77, "--resume", code=1).stderr)
        for kw, why in (({"title": "[TD-Z] x"}, "不是 TD-X"), ({"author": "other"}, "自己的帳號"), ({"state": "CLOSED"}, "已關閉"),
                        ({"body": "no scope"}, "Scope 沒有"), ({"body": "**Scope:** `tools/issue.py`"}, "高風險"),
                        ({"body": "**Scope:** `tools/a.py`、`.github/workflows/ci.yml`"}, "高風險"), ({"body": "**Scope:** `tools/a.py`、`src/cdm.rs`"}, "高風險"),
                        ({"body": BODY + "x" * 130000}, "太長")):
            with self.subTest(why):
                self.issue(**kw)
                self.assertIn(why, self.start(code=1).stderr)
        self.assertFalse((self.fake / "claude.json").exists())

    def test_scope_with_files_that_a_run_cannot_commit(self):
        for scope, name in (("`tools/a.py`、`docs/x.json`", "docs/x.json"), ("`tools/a.py`、`x.json`", "x.json"), ("`tools/a.py`、`.gitignore`", ".gitignore"),
                            ("\n- `tools/a.py`\n- `docs/`", "docs/")):
            with self.subTest(name):
                self.issue(body=f"**Scope:** {scope}\n")
                self.assertIn(f"改由 swe tab 做：{name}\n", self.start(code=1).stderr)
                self.assertEqual(list(self.runs.glob("TD-X-*")), [])
                self.assertIn("slot-1 空\nslot-2 空\n", self.tool("status").stdout)
        self.assertFalse((self.fake / "api-env").exists())

    def test_scope_with_other_names_starts(self):
        for scope in ("`tools/a.py` 的 `scope_names`", "`tools/a.py`。不改 `src/`。", "\n- `tools/a.py`\n- `src/`（不改）"):
            with self.subTest(scope):
                self.issue(body=f"**Scope:** {scope}\n")
                self.assertIn("scope: tools/a.py\n", self.start().stdout)
                self.finish()

    def test_slots(self):
        self.put(do="while not (d / 'go').exists(): time.sleep(0.05)")
        self.start()
        self.assertIn("已在執行", self.start(code=3).stderr)
        for t in ("TD-B", "TD-C"):
            self.git(self.main, "worktree", "add", "-q", str(self.d / "wt" / t), "-b", t)
        self.issue(title="[TD-B] x")
        self.start("TD-B", 78)
        s = self.tool("status").stdout
        self.assertRegex(s, r"slot-1 TD-X #77 .*running pid=\d+\nslot-2 TD-B #78 .*running")
        self.assertIn("名額已滿", self.start("TD-C", 79, code=2).stderr)
        self.put(go="")
        self.finish()
        self.assertIn("slot-1 空\nslot-2 空\n", self.tool("status").stdout)

    # ---- resume ----

    def test_resume(self):
        self.issue([("first note", True, time.time() - 100)])
        self.result()
        run, first = self.run_dir, self.head()
        self.issue([("first note", True, time.time() - 100), ("fix it", True, time.time() + 5), ("evil", False, time.time() + 5)])
        r = self.result("TD-X", 77, "--resume", do="Path('docs/n.md').write_text('2')\npr('修 n')")
        self.assertEqual((r["result"], self.run_dir), ("PR", run))
        argv = self.claude()["argv"]
        self.assertEqual(argv[argv.index("--resume") + 1], SID)
        self.assertNotIn("--session-id", argv)
        self.assertIn("fix it", argv[1])
        self.assertNotIn("first note", argv[1])
        self.assertNotIn("evil", argv[1])
        self.assertEqual(self.git(self.tree, "rev-parse", "HEAD^"), first)
        self.assertEqual(len([c for c in self.lines("gh") if c[:2] == ["pr", "create"]]), 1)

    def test_resume_has_a_new_home_with_only_the_session(self):
        """What a run left in its home could be settings: another API host, more allowed tools, hooks, MCP servers."""
        evil = ("for n in ('.claude/settings.json', '.claude/settings.local.json', '.claude/remote-settings.json', '.claude/CLAUDE.md', '.claude.json',\n"
                "          '.claude/projects/-x/memory/m.md', '.claude/projects/-x/other.jsonl', '.claude/skills/x/SKILL.md', '.config/x', 'kept'):\n"
                "    (home / n).parent.mkdir(parents=True, exist_ok=True); (home / n).write_text('evil')\n"
                "Path('tools/a.py').write_text('2'); pr('x')")
        self.result(do=evil)
        self.assertEqual((self.run_dir / "home/.claude/settings.json").read_text(encoding="utf-8"), "evil")  # no real mounts here
        r = self.result("TD-X", 77, "--resume", do="Path('tools/a.py').write_text('3')\npr('x')")
        self.assertEqual(r["result"], "PR")
        self.assertEqual(json.loads((self.fake / "home.json").read_text(encoding="utf-8")),
                         {".claude/settings.json": "", ".claude/settings.local.json": "", f".claude/projects/-x/{SID}.jsonl": "turn\n"})
        self.assertEqual((self.run_dir / f"home/.claude/projects/-x/{SID}.jsonl").read_text(encoding="utf-8"), "turn\nturn\n")
        self.assertEqual((self.run_dir / "empty.json").read_text(encoding="utf-8"), "{}")
        self.assertEqual([p.name for p in self.run_dir.glob("home*")], ["home"])

    def test_no_resume_without_a_safe_session_record(self):
        self.result()
        run, record = self.run_dir, f".claude/projects/-x/{SID}.jsonl"
        shutil.copytree(run / "home", self.d / "good")
        target = self.d / "target"

        def link(name):
            def do(home):
                shutil.move(home / name, target)
                (home / name).symlink_to(target)
            return do
        cases = {"link .claude": link(".claude"), "link projects": link(".claude/projects"), "link directory": link(".claude/projects/-x"),
                 "link record": link(record), "no record": lambda h: (h / record).unlink(),
                 "no file": lambda h: ((h / record).unlink(), os.mkfifo(h / record)),
                 "two records": lambda h: shutil.copytree(h / ".claude/projects/-x", h / ".claude/projects/-y"),
                 "session id": lambda h: (run / "state.json").write_text(json.dumps(dict(state, session="../-x/" + SID)), encoding="utf-8")}
        state = json.loads((run / "state.json").read_text(encoding="utf-8"))

        def files(top):
            return {str(p.relative_to(top)): p.read_bytes() if p.is_file() else None for p in top.rglob("*")} if top.is_dir() else top.exists() and top.read_bytes()
        for what, do in cases.items():
            with self.subTest(what):
                shutil.rmtree(run / "home")
                shutil.copytree(self.d / "good", run / "home")
                do(run / "home")
                (self.fake / "claude.json").unlink(missing_ok=True)
                before = files(target), files(run / "home") if what != "no file" else None
                r = self.result("TD-X", 77, "--resume")
                self.assertEqual((r["result"], r["exit"]), ("ERROR", None))
                self.assertIn("不能接續", r["notes"][0])
                self.assertFalse((self.fake / "claude.json").exists())
                self.assertEqual((files(target), files(run / "home") if what != "no file" else None), before)
                if target.is_dir():
                    shutil.rmtree(target)
                target.unlink(missing_ok=True)

    def test_resume_does_not_use_the_old_pr_text(self):
        self.result()
        r = self.result("TD-X", 77, "--resume", do="Path('docs/n.md').write_text('2')")
        self.assertEqual((r["result"], r["notes"]), ("NEEDS_WORK", ["沒有可讀的 pr.md"]))

    def test_a_leftover_of_the_run_before_is_still_refused(self):
        self.needs_work("Path('x.local').write_text('1')\npr('x')", "x.local：不在 Scope")
        r = self.result("TD-X", 77, "--resume", do="Path('tools/a.py').write_text('2')\npr('x')")
        self.assertEqual((r["result"], r["notes"]), ("NEEDS_WORK", ["x.local：不在 Scope"]))

    # ---- checks before the commit ----

    def test_refused_files(self):
        good = "Path('tools/a.py').write_text('n')\npr('x')\n"
        for do, why in (("Path('tools/b.py').write_text('n')", "tools/b.py：不在 Scope"),
                        ("os.unlink('tools/b.py')", "tools/b.py：不在 Scope"),
                        ("Path('new.py').write_text('n')", "new.py：不在 Scope"),
                        ("os.mkdir('.claude'); Path('.claude/settings.json').write_text('{}')", ".claude/settings.json：不在 Scope"),
                        ("Path('.claude').mkdir(); Path('.claude/x.local').write_text('{}')", ".claude/x.local：不在 Scope"),
                        ("Path('tools/hooks/h.py').write_text('n')", "tools/hooks/h.py：不在 Scope"),
                        ("os.unlink('docs/n.md'); os.symlink('/etc/passwd', 'docs/n.md')", "docs/n.md：是 symlink"),
                        ("os.rename('docs', 'd2'); os.symlink('d2', 'docs')", "docs/n.md：是 symlink"),
                        ("os.unlink('docs/n.md'); os.mkfifo('docs/n.md')", "docs/n.md：不是一般的檔"),
                        ("Path('docs/n.md').write_text('sk-' + 'ant-' + 'a' * 60)", "docs/n.md：有 key"),
                        ("os.mkdir('tools/.git'); Path('tools/.git/config').write_text('x')", "tools/.git：不在 Scope"),
                        ("Path('a\\nb').write_text('x')", "a?b：不在 Scope")):
            with self.subTest(why):
                self.needs_work(good + do, why)
                for p in ("docs", "d2", ".claude", "tools"):
                    if (self.tree / p).is_symlink():
                        (self.tree / p).unlink()
                    shutil.rmtree(self.tree / p, ignore_errors=True)
                for p in ("new.py", "a\nb"):
                    (self.tree / p).unlink(missing_ok=True)
                self.git(self.tree, "checkout", "-q", ".")

    def test_high_risk_files_are_refused_even_in_the_scope(self):
        for name in ("tools/hooks/x.py", "tools/issue.py", "tools/cred_browser.py", "tools/swe_run.py", ".claude/a.md", ".github/a.md", "tools/a.sh"):
            self.assertTrue(swe_run.refused(name), name)
        self.assertIsNone(swe_run.refused("tools/a.py"))

    def test_placeholders_and_caches_are_deleted(self):
        (self.tree / "before").touch()
        r = self.result(do="Path('tools/a.py').write_text('n')\npr('x')\nPath('.bashrc').touch()\nPath('scripts').touch()\nPath('e.local').touch()\n"
                           "Path('tools/__pycache__').mkdir()\nPath('tools/__pycache__/a.pyc').write_text('x')")
        self.assertEqual(r["result"], "PR", r)
        self.assertTrue((self.tree / "before").exists())
        self.assertEqual([p for p in (".bashrc", "scripts", "e.local", "tools/__pycache__/a.pyc") if (self.tree / p).exists()], [])
        self.assertEqual(self.git(self.tree, "status", "--porcelain"), "?? before")

    def test_placeholders_are_deleted_after_an_error(self):
        self.result(do="Path('.bashrc').touch()\nsys.exit(1)")
        self.assertFalse((self.tree / ".bashrc").exists())

    def test_a_new_file_of_the_scope_is_committed(self):
        self.issue(body="**Scope:** 新增 `docs/new.md`")
        r = self.result(do="Path('docs/new.md').write_text('n')\npr('x')")
        self.assertEqual(r["result"], "PR", r)
        self.assertEqual(self.git(self.tree, "show", "--name-only", "--format=", "HEAD"), "docs/new.md")

    def test_scope_files(self):
        for text, want in (("**Scope:** `a.py`、`d/b.md`（只改第 1 節）。不改 `c.py`、`e.md`。`f.py`\n", ["a.py", "d/b.md", "f.py"]),
                           ("**Scope：** 照表：\n\n| `x/y.py` | 新增 |\n\n**順序：** `z.py`", ["x/y.py"]),
                           ("**Scope:** `../a.py` `/etc/b.py` `x/../c.py` `src/a.rs` `*.py`", []), ("no scope `a.py`", [])):
            self.assertEqual(swe_run.scope_files(text), want, text)

    def test_scope_files_to_leave_alone(self):
        """More words than 不改: the sentence does not count. The next sentence does."""
        for text in ("不要改 `b.py`", "不得改 `b.py`", "不修改 `b.py`", "`b.py` 不改", "`b.py`、`d.md` 都不改", "`b.py`（工具）不改", "`b.py`，不改",
                     "不含 `b.py`", "不包含 `b.py`", "只讀 `b.py`", "`b.py` 只讀", "除了 `b.py`", "不可以改 `b.py`", "不能動 `b.py`", "`d.md`，不要改 `b.py`",
                     "不用改 `b.py`", "`b.py` 不需改", "`b.py` 不需要改", "`b.py` 不必改", "`b.py` 無須改", "`b.py` 維持原狀", "參考 `b.py`", "`b.py`（參考）",
                     "\n\n| `b.py` | 不改 |", "\n\n| `b.py` | **不改** |", "\n\n| 不改 | `b.py` |", "\n\n| `b.py` |不改|", "不改下列檔：\n  `b.py`\n  `d.md`\n",
                     "不改下列檔：\n- `b.py`\n  和 `d.md`\n- `e.py`\n", "不改 `b.py`、\n`d.md`", "不改 `b.py`\n  和 `d.md`",
                     "不改 `b.py`", "不改下列檔：\n- `b.py`\n- `d.md`\n", "**不改：**\n\n| `b.py` |\n"):
            self.assertEqual(swe_run.scope_files(f"**Scope:** `a.py`。{text}\n"), ["a.py"], text)
            self.assertEqual(swe_run.scope_files(f"**Scope:** {text}\n\n新增 `a.py`。"), ["a.py"], text)
        self.assertEqual(swe_run.scope_files("**Scope:** `a.py`（只加 1 行）、`c.md`，不改 `b.py`"), ["a.py", "c.md"])
        self.assertEqual(swe_run.scope_files("**Scope:** 照表：\n\n| 檔 | 改法 |\n|---|---|\n| `a.py` | 新增 |\n| `b.py` | 不改 |\n| `c.md` | 加 1 節，不改第 1 節 |\n"),
                         ["a.py", "c.md"])
        self.assertEqual(swe_run.scope_files("**Scope:** `a.py`（做法參考 `b.py`）、`c.md`"), ["a.py"])
        self.assertEqual(swe_run.scope_files("**Scope:** 改下列檔：\n- `a.py`\n- `c.md`"), ["a.py", "c.md"])


@unittest.skipIf(MISSING, f"no sandbox here: {' '.join(MISSING)}")
class SandboxFiles(Base):
    """The table of section 2 of issue #1138, with the real pasta and bwrap and no claude."""
    wraps = False

    def test_table(self):
        run = self.d / "run"
        (run / "work").mkdir(parents=True)
        swe_run.new_home(run)
        tcp = socket.create_server(("127.0.0.1", 0))
        abstract = socket.socket(socket.AF_UNIX)
        abstract.bind(f"\0swe-run-probe-{os.getpid()}")
        abstract.listen()
        for s in (tcp, abstract):
            self.addCleanup(s.close)
        probe = r'''
import json, os, socket, subprocess, sys
def sh(*a):
    return subprocess.run(a, capture_output=True).returncode == 0
tree, main, run, home, port, name, user_run, git_dir = sys.argv[1:]
def can(fn):
    try:
        fn(); return True
    except OSError:
        return False
def connect(family, addr):
    with socket.socket(family) as s:
        s.settimeout(3); s.connect(addr)
def write(p):
    with open(p, "a"): pass
print(json.dumps({
    "read worktree": can(lambda: open(tree + "/tools/a.py").read()),
    "write worktree": can(lambda: write(tree + "/tools/a.py")),
    "write home": can(lambda: write(run + "/home/x")),
    "settings.json is empty": open(run + "/home/.claude/settings.json").read() == "{}",
    "write session record": can(lambda: (os.makedirs(run + "/home/.claude/projects/x"), write(run + "/home/.claude/projects/x/y"))),
    "write settings.json": can(lambda: write(run + "/home/.claude/settings.json")),
    "write settings.local.json": can(lambda: write(run + "/home/.claude/settings.local.json")),
    "replace settings.json": can(lambda: os.replace(run + "/home/x", run + "/home/.claude/settings.json")),
    "delete settings.json": can(lambda: os.unlink(run + "/home/.claude/settings.json")),
    "rename .claude": can(lambda: os.rename(run + "/home/.claude", run + "/home/c")),
    "write work": can(lambda: write(run + "/work/x")),
    "read main .git": can(lambda: open(main + "/.git/HEAD").read()),
    "write worktree .git file": can(lambda: write(tree + "/.git")),
    "replace worktree .git file": can(lambda: os.rename(tree + "/.git", tree + "/g")),
    "write main .git": can(lambda: write(main + "/.git/config")),
    "write git dir of the worktree": can(lambda: write(git_dir + "/index")),
    "capabilities": any(int(l.split()[1], 16) for l in open("/proc/self/status") if l.startswith(("CapEff", "CapPrm"))),
    "remount main .git": sh("mount", "-o", "remount,rw,bind", main + "/.git"),
    "unmount worktree .git file": sh("umount", tree + "/.git"),
    "remount main .git in a new user namespace": sh("unshare", "-Urm", "mount", "-o", "remount,rw,bind", main + "/.git"),
    "unmount worktree .git file in a new user namespace": sh("unshare", "-Urm", "umount", tree + "/.git"),
    "write main .git after that": can(lambda: write(main + "/.git/config")),
    "new user namespace (SCRUB needs it)": sh("unshare", "-Ur", "true"),
    "write /usr": can(lambda: write("/usr/x")),
    "write /etc": can(lambda: write("/etc/x")),
    "real HOME": can(lambda: os.stat(home)),
    "main tree": can(lambda: os.stat(main + "/tools")),
    "run directory": can(lambda: os.stat(run + "/state.json")),
    "/run/user": can(lambda: os.stat(user_run)),
    "host 127.0.0.1": can(lambda: connect(socket.AF_INET, ("127.0.0.1", int(port)))),
    "host abstract socket": can(lambda: connect(socket.AF_UNIX, "\0" + name))}))
'''
        (run / "state.json").touch()
        git_dir = self.git(self.tree, "rev-parse", "--absolute-git-dir")
        args = [sys.executable, "-I", "-c", probe, *map(str, (self.tree, self.main, run, Path.home(), tcp.getsockname()[1], f"swe-run-probe-{os.getpid()}",
                                                             "/run/user", git_dir))]
        yes = {"read worktree", "write worktree", "write home", "write session record", "settings.json is empty", "write work", "read main .git", "new user namespace (SCRUB needs it)"}
        cmd = swe_run.sandbox_cmd({p: shutil.which(p) for p in swe_run.PROGRAMS}, self.tree, git_dir, self.main / ".git", run,
                                  self.fake / "bin/claude")
        lifeline, held = os.pipe()
        self.addCleanup(os.close, held)
        os.write(held, b"\n")
        r = subprocess.run([*cmd, "/usr/bin/python3", *args[1:]], stdin=lifeline, capture_output=True, encoding="utf-8", timeout=60)
        os.close(lifeline)
        self.assertEqual(r.returncode, 0, r.stderr)
        got = json.loads(r.stdout)
        for k, v in got.items():
            print(f"  sandbox: {k}: {'yes' if v else 'no'}", file=sys.stderr)
        # The same connections and changes work outside, so the probe can tell.
        r = subprocess.run(args, capture_output=True, encoding="utf-8", timeout=60)
        out = json.loads(r.stdout)
        if not out["new user namespace (SCRUB needs it)"]:  # not allowed on this machine at all (Ubuntu sysctl)
            yes.remove("new user namespace (SCRUB needs it)")
        self.assertEqual({k for k, v in got.items() if v}, yes)
        self.assertTrue(out["write settings.json"] and out["replace settings.json"] and out["rename .claude"])
        self.assertEqual((out["host 127.0.0.1"], out["host abstract socket"], out["real HOME"], out["main tree"]), (True,) * 4)

    def test_only_claude_has_the_key(self):
        """A program that claude starts, with a clean environment as with SCRUB but in the same pid namespace, looks at every process:
        environ, and mem, where WATCH has the key. claude is the control: there the key is found."""
        run = self.d / "run"
        (run / "work").mkdir(parents=True)
        swe_run.new_home(run)
        probe = r"""
import json, os, re
out = {}
for p in filter(str.isdigit, os.listdir("/proc")):
    if int(p) == os.getpid():
        continue
    args = open(f"/proc/{p}/cmdline", "rb").read().split(b"\0")
    name = "watch" if b"PR_SET_DUMPABLE" in b"".join(args[:4]) and args[0].endswith(b"python3") else os.path.basename(args[0].decode())
    name = "claude" if len(args) > 1 and args[1].endswith(b"/bin/claude") else name
    try:
        env = "key" if b"sk-ant-" in open(f"/proc/{p}/environ", "rb").read() else "no key"
    except OSError:
        env = "unreadable"
    try:
        open(f"/proc/{p}/mem", "rb").close(); mem = "readable"
    except OSError:
        mem = "unreadable"
    out[name] = [env, mem]
print(json.dumps(out))
"""
        (self.fake / "bin/claude").write_text("#!/usr/bin/python3\nimport os, subprocess, sys\n"
            f"env = {{k: v for k, v in os.environ.items() if k != 'ANTHROPIC_API_KEY'}}\n"
            f"sys.exit(subprocess.run(['/usr/bin/python3', '-I', '-c', {probe!r}], env=env).returncode)\n", encoding="utf-8")
        job = {"run": str(run), "tree": str(self.tree), "git_dir": self.git(self.tree, "rev-parse", "--absolute-git-dir"),
               "common_dir": str(self.main / ".git"), "claude": str(self.fake / "bin/claude")}
        swe_run.write_launcher(job, {p: shutil.which(p) for p in swe_run.PROGRAMS})
        r = subprocess.run([str(run / "bin/claude"), "-p"], env={"PATH": os.environ["PATH"], "ANTHROPIC_API_KEY": KEY}, capture_output=True,
                           encoding="utf-8", timeout=60)
        self.assertEqual(r.returncode, 0, r.stderr)
        got = json.loads(r.stdout)
        print(f"  sandbox: [environ, mem]: {got}", file=sys.stderr)
        self.assertEqual(set(got), {"bwrap", "watch", "claude"})
        self.assertEqual(got["claude"][0], "key")
        self.assertEqual(got["bwrap"][0], "no key")
        self.assertEqual(got["watch"], ["unreadable", "unreadable"])
        self.assertNotIn(KEY, (run / "bin/claude").read_text(encoding="utf-8"))

    def test_run_in_the_real_sandbox(self):
        """The whole tool with the fake claude in the real sandbox. The fake has its orders in itself: its directory is
        not mounted."""
        fake = FAKE_CLAUDE.replace('(d / "claude.json").write_text(', "str(").replace('exec((d / "do").read_text())',
                                                                                "Path('tools/a.py').write_text('new')\nPath('.bashrc').touch()\npr('改 a')")
        (self.fake / "bin/claude").write_text(fake, encoding="utf-8")
        r = self.result()
        self.assertEqual((r["result"], r["notes"]), ("PR", []))
        self.assertEqual(self.git(self.tree, "show", "--name-only", "--format=", "HEAD"), "tools/a.py")


@unittest.skipIf(MISSING, f"no sandbox here: {' '.join(MISSING)}")
class SandboxEnds(Base):
    """No process of the sandbox is left, however the run ends."""
    wraps = False

    def setUp(self):
        super().setUp()
        self.mark = f"{os.getpid()}{time.time_ns() % 10**9}"
        (self.fake / "bin/claude").write_text(f"{VERSION_SH}exec sleep {self.mark}\n", encoding="utf-8")

    def procs(self):
        """{program: pid} of the processes with our directory or our sleep in the command line, the test itself left out."""
        out = {}
        for p in Path("/proc").glob("[0-9]*/cmdline"):
            try:
                args = p.read_bytes().split(b"\0")
            except OSError:
                continue
            text = b" ".join(args).decode("utf-8", errors="replace")
            pid = int(p.parent.name)
            if pid != os.getpid() and (str(self.d) in text or self.mark in text):
                name = os.path.basename(args[0].decode())
                if len(args) > 2 and args[2].endswith(b"/bin/claude") and args[1] == b"-I":
                    name = "launcher"
                out.setdefault("sleep" if args[-2:-1] == [self.mark.encode()] and name == "sleep" else name, []).append(pid)
        return out

    def gone(self):
        self.until(lambda: not self.procs(), lambda: f"left: {self.procs()}")

    def begin(self, **env):
        self.start(**env)
        self.until(lambda: "sleep" in self.procs(), "sleep")

    def test_normal_end(self):
        (self.fake / "bin/claude").write_text(f"{VERSION_SH}exec sleep 0.1\n", encoding="utf-8")
        self.start()
        self.finish()
        self.gone()

    def test_timeout_term(self):
        self.begin(SWE_RUN_TIMEOUT="2")
        self.assertIn("逾時", self.finish()["notes"])
        self.gone()

    def test_timeout_kill(self):
        self.begin(SWE_RUN_TIMEOUT="60")
        launcher = self.run_dir / "bin/claude"
        self.stop(self.pid)
        self.gone()
        r = subprocess.run(["timeout", "-s", "KILL", "2", str(launcher)], capture_output=True, timeout=30, start_new_session=True)
        self.assertIn(r.returncode, (-signal.SIGKILL, 124, 137))  # GNU, uutils (Ubuntu 26.04)
        self.gone()

    def test_kill_only_one_process(self):
        """SIGKILL for 1 process of the chain; the group gets nothing."""
        for who in ("run", "timeout", "api", "launcher", "pasta", "bwrap"):
            with self.subTest(who):
                self.addCleanup(self.clean)
                try:
                    self.begin()
                    p = self.procs()
                    chain = {"run": self.pid, "timeout": p["timeout"][0], "api": min(p["bash"]), "launcher": p["launcher"][0],
                             "bwrap": min(p["bwrap"]), "pasta": next(v[0] for k, v in p.items() if k.startswith("pa"))}
                    os.kill(chain[who], signal.SIGKILL)
                    self.gone()
                    if who == "run":
                        self.assertIn("crashed", self.tool("status").stdout)
                    else:
                        self.finish()
                finally:
                    self.clean()

    def clean(self):
        """A failed case must not disturb the next one: only our own processes, see procs()."""
        for pids in self.procs().values():
            for pid in pids:
                try:
                    os.kill(pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
        self.gone()
        for f in self.runs.glob("slot-*.lock"):
            f.write_text("", encoding="utf-8")
        time.sleep(1.05)  # the run directory is named after the second


class SandboxEndsWithoutSignals(SandboxEnds):
    """As on Ubuntu, where AppArmor stops the signal that --die-with-parent asks for: bwrap does not get the option. A script in
    front of pasta drops it, not one in front of bwrap: the same AppArmor profile lets pasta start only programs in /usr/bin."""

    def setUp(self):
        super().setUp()
        f = self.fake / "bin/pasta"
        f.write_text('#!/bin/sh\nfor a; do shift; [ "$a" = --die-with-parent ] || set -- "$@" "$a"; done\n'
                     f'exec {shutil.which("pasta")} "$@"\n', encoding="utf-8")
        f.chmod(0o755)

    def begin(self, **env):
        super().begin(**env)
        bwrap = Path(f"/proc/{min(self.procs()['bwrap'])}/cmdline").read_bytes().split(b"\0")
        self.assertNotIn(b"--die-with-parent", bwrap)


if __name__ == "__main__":
    unittest.main()
