#!/usr/bin/env python3
"""Tests of tools/issue.py: the local-path guard (issue #319, decision 116 addendum 8) and UTF-8 (#481).
A fake `run` or a fake gh script stands in for gh, git and herdr; nothing is sent to GitHub.
All names are made up.

  python3 -I tools/test_issue.py"""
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
from types import SimpleNamespace

ROOT = Path(__file__).resolve().parent.parent
spec = importlib.util.spec_from_file_location("issue", ROOT / "tools/issue.py")
issue = importlib.util.module_from_spec(spec)
spec.loader.exec_module(issue)  # main() runs only as a script

FAKE_HOME = "/srv/fakehome-q7"
FAKE_PROFILE = "D:\\Profiles\\fakeq7"   # USERPROFILE outside C:\Users, so only the env check can catch it
BAD = {
    "home": "/home/fakeuser/x",
    "own_home": FAKE_HOME + "/x",
    "scratchpad": "/tmp/claude-1000/x",
    "win_home": "C:\\Users\\fakeuser\\x",
    "win_home_slash": "C:/Users/fakeuser/x",
    "win_home_case": "e:\\users\\fakeuser",
    "win_scratchpad": "C:\\Users\\fakeuser\\AppData\\Local\\Temp\\claude\\x",
    "own_profile": FAKE_PROFILE + "\\x",
    "own_profile_slash": "d:/profiles/FAKEQ7/x",
    "win_home_file_url": "file:///C:/Users/fakeuser/x",
    "win_home_long_prefix": "\\\\?\\C:\\Users\\fakeuser\\x",
    "win_home_device_prefix": "\\\\.\\C:\\Users\\fakeuser\\x",
    "own_profile_file_url": "file:///D:/Profiles/fakeq7/x",
    "own_profile_long_prefix": "\\\\?\\" + FAKE_PROFILE + "\\x",
}
GOOD = {"tilde": "~/x", "other_tmp": "/tmp/other/x", "file_name": "wide.png",
        "appdata": "%APPDATA%\\omniplay", "localappdata": "%LOCALAPPDATA%\\omniplay",
        "userprofile_var": "%USERPROFILE%\\x"}


def fake_run(calls):
    def run(cmd, cwd=None, check=True, inp=None):
        calls.append(cmd)
        s = " ".join(cmd)
        if cmd[0] == "git":
            return "TASK-X" if "rev-parse" in cmd else ""
        if cmd[0] == "herdr":
            return ""
        if "issue list" in s or "pr list" in s:
            return "[]"
        if "issue create" in s:
            return "https://github.com/o/r/issues/7"
        if "pr create" in s:
            return "https://github.com/o/r/pull/8"
        if "--json title" in s:
            return json.dumps({"title": "[TASK-X] demo"})
        if "--json labels" in s:
            return json.dumps({"labels": []})
        if "--json headRefOid" in s:
            return json.dumps({"headRefOid": "a" * 40})
        return ""
    return run


# Stands in for the gh executable: raw UTF-8 bytes out, the argv of each call saved as JSON.
FAKE_GH = """import json, sys
from pathlib import Path
here = Path(__file__).parent
with open(here / "calls.jsonl", "a", encoding="utf-8") as f:
    f.write(json.dumps(sys.argv[1:]) + "\\n")
if "number,title,state,author,labels,body,comments" in sys.argv:
    comments = [{"author": {"login": "u1"}, "createdAt": "2026-01-01T00:00:00Z", "body": "留言：結果通過，測試完成 ✓\\r\\n第二行"},
                {"author": None, "body": "第 2 則留言"}]
    if "8" in sys.argv:
        comments = []
    sys.stdout.buffer.write(json.dumps({"number": 7, "title": "[TASK-X] 中文標題 ✓", "state": "OPEN", "author": {"login": "u0"},
                                        "labels": [{"name": "role:swe"}], "body": "派工內文：第一行\\r\\n派工內文：第二行",
                                        "comments": comments}, ensure_ascii=False).encode("utf-8"))
elif "--comments" in sys.argv:
    pass  # gh prints only the comments, so nothing for an issue without one (#486)
elif "title" in sys.argv:
    sys.stdout.buffer.write('{"title": "[TASK-X] 中文標題 ✓"}'.encode("utf-8"))
"""

# Runs issue.py with gh replaced by FAKE_GH. The default encoding is forced to cp1252, so the test
# fails on Linux too when an encoding is left out (on Windows the real default is not UTF-8 either).
RUNNER = """import importlib.util, json, locale, os, subprocess, sys
script, fake, argv = sys.argv[1], sys.argv[2], sys.argv[3:]
locale.getencoding = locale.getpreferredencoding = lambda *a: "cp1252"
sys.stdout.reconfigure(encoding="cp1252")
sys.stderr.reconfigure(encoding="cp1252")
spec = importlib.util.spec_from_file_location("issue", script)
issue = importlib.util.module_from_spec(spec)
spec.loader.exec_module(issue)
real = subprocess.run
def run(cmd, *a, **kw):
    if cmd[0] == "herdr":  # never the real one
        with open(os.path.join(os.path.dirname(fake), "herdr.jsonl"), "a", encoding="utf-8") as f:
            f.write(json.dumps(cmd[1:]) + chr(10))
        return subprocess.CompletedProcess(cmd, 0)
    assert cmd[0] == "gh", cmd
    return real([sys.executable, fake, *cmd[1:]], *a, **kw)
subprocess.run = run
sys.argv = [script, *argv]
issue.main()
"""


class Utf8(unittest.TestCase):
    """#481: Chinese text is read and written right with PYTHONUTF8 and PYTHONIOENCODING unset."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = Path(self.tmp.name)
        (self.dir / "gh.py").write_text(FAKE_GH, encoding="utf-8")
        (self.dir / "runner.py").write_text(RUNNER, encoding="utf-8")
        (self.dir / "roles.json").write_text('{"lead": "面板"}', encoding="utf-8")

    def tearDown(self):
        self.tmp.cleanup()

    def issue_py(self, *argv):
        env = {k: v for k, v in os.environ.items() if k not in ("PYTHONUTF8", "PYTHONIOENCODING")}
        env["NF_ROLES_FILE"] = str(self.dir / "roles.json")
        r = subprocess.run([sys.executable, "-X", "utf8=0", str(self.dir / "runner.py"), str(ROOT / "tools/issue.py"),
                            str(self.dir / "gh.py"), *argv], capture_output=True, env=env, timeout=60)
        self.assertEqual(r.returncode, 0, r.stderr.decode("utf-8", "replace"))
        return r.stdout.decode("utf-8")

    def calls(self):
        return [json.loads(x) for x in (self.dir / "calls.jsonl").read_text(encoding="utf-8").splitlines()]

    def test_view_prints_cjk(self):
        self.assertIn("留言：結果通過，測試完成 ✓", self.issue_py("view", "7"))

    def test_view_prints_body_and_every_comment(self):
        """#486: stdout is a pipe here, as in an agent's tool call."""
        out = self.issue_py("view", "7").replace("\r\n", "\n")
        for want in ("title:\t[TASK-X] 中文標題 ✓\n", "state:\tOPEN\n", "labels:\trole:swe\n",
                     "派工內文：第一行\n派工內文：第二行\n", "comment:\tu1\t2026-01-01T00:00:00Z\n",
                     "留言：結果通過，測試完成 ✓\n第二行\n", "comment:\t?\t\n", "第 2 則留言"):
            self.assertIn(want, out)
        self.assertLess(out.index("派工內文"), out.index("留言：結果"))
        self.assertLess(out.index("留言：結果"), out.index("第 2 則留言"))

    def test_view_without_comments_prints_body(self):
        self.assertIn("派工內文：第一行", self.issue_py("view", "8"))

    def test_comment_sends_cjk(self):
        body = self.dir / "body.md"
        body.write_bytes("結果：通過 ✓\n".encode("utf-8"))
        self.issue_py("comment", "7", "--role", "審查", "--body-file", str(body))
        sent = self.calls()[0]
        self.assertEqual(sent[sent.index("--body") + 1], "【審查】\n\n結果：通過 ✓\n")


class BadRolesFile(unittest.TestCase):
    """TD-ROLES-FILE-HARDEN: a bad $NF_ROLES_FILE leaves the repo's panes, with a warning."""

    REPO = json.loads((ROOT / "tools/hooks/roles.json").read_text(encoding="utf-8"))

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.dir = Path(self.tmp.name)
        (self.dir / "gh.py").write_text(FAKE_GH, encoding="utf-8")
        (self.dir / "runner.py").write_text(RUNNER, encoding="utf-8")
        (self.dir / "body.md").write_text("ok", encoding="utf-8")

    def notify(self, roles, role="lead"):
        """`comment --notify <role>`: (panes prompted, stderr). roles: the file; None: variable not set."""
        log = self.dir / "herdr.jsonl"
        log.unlink(missing_ok=True)
        env = {k: v for k, v in os.environ.items() if k != "NF_ROLES_FILE"}
        if roles is not None:
            env["NF_ROLES_FILE"] = str(roles)
        r = subprocess.run([sys.executable, str(self.dir / "runner.py"), str(ROOT / "tools/issue.py"),
                            str(self.dir / "gh.py"), "comment", "7", "--role", "swe", "--body-file",
                            str(self.dir / "body.md"), "--notify", role], capture_output=True, env=env, timeout=60)
        err = r.stderr.decode("utf-8", "replace")
        self.assertEqual(r.returncode, 0, err)
        return [json.loads(x)[2] for x in log.read_text(encoding="utf-8").splitlines()], err

    def test_unset_and_good_file(self):
        self.assertEqual(self.notify(None), ([self.REPO["lead"]], ""))
        (self.dir / "good.json").write_text('{"lead": "w9:pL"}', encoding="utf-8")
        self.assertEqual(self.notify(self.dir / "good.json"), (["w9:pL"], ""))

    def test_platform_merge_role(self):
        """TD-ROLES-PLATFORM-MERGE: `--notify platform-merge` prompts w1A:pX3 (fake herdr, nothing sent)."""
        self.assertEqual(self.REPO["platform-merge"], "w1A:pX3")
        self.assertEqual(self.notify(None, "platform-merge"), (["w1A:pX3"], ""))
        self.assertEqual(self.notify(None, "platform"), ([self.REPO["platform"]], ""))

    def test_bad_file(self):
        files = {"missing": None, "cut": b"{", "bytes": bytes([255, 254, 0]), "list": b"[]", "no-key": b"{}",
                 "number": b'{"lead": 5}', "text": b'{"lead": "a b; rm"}',
                 "long": json.dumps({"lead": "w9:p" + "L" * 40000}).encode()}
        for name, data in files.items():
            with self.subTest(name):
                if data is not None:
                    (self.dir / name).write_bytes(data)
                panes, err = self.notify(self.dir / name)
                self.assertEqual(panes, [self.REPO["lead"]])
                self.assertIn("WARN NF_ROLES_FILE: lead: ", err)
                self.assertNotIn("LLLL", err)


class PrNotify(unittest.TestCase):
    def test_default_is_platform(self):
        a = issue.build_parser().parse_args(["pr", "7", "--body-file", "x"])
        self.assertEqual(a.notify, "platform")

    def test_explicit_lead(self):
        a = issue.build_parser().parse_args(["pr", "7", "--body-file", "x", "--notify", "lead"])
        self.assertEqual(a.notify, "lead")


class ReviewNotify(unittest.TestCase):
    def test_review_notifies_platform(self):
        calls = []
        old = issue.run, issue.notify
        issue.run = lambda cmd, **kw: subprocess.CompletedProcess(cmd, 0, json.dumps({"headRefOid": "a" * 40, "labels": []}), "")
        issue.gh = lambda *a, **kw: json.dumps({"headRefOid": "a" * 40, "labels": []})
        issue.notify = lambda role, text: calls.append(role)
        try:
            with tempfile.TemporaryDirectory() as d:
                f = Path(d) / "b.md"
                f.write_text("ok")
                with contextlib.redirect_stdout(io.StringIO()):
                    issue.c_review(SimpleNamespace(pr=8, verdict="PASS", body_file=str(f)))
        finally:
            issue.run, issue.notify = old
        self.assertEqual(calls, ["platform"])


class Guard(unittest.TestCase):
    def setUp(self):
        self.calls = []
        self.old = issue.run, issue.notify, os.environ.get("HOME"), os.environ.get("USERPROFILE")
        issue.run = fake_run(self.calls)
        issue.notify = lambda role, text: self.calls.append(["herdr", role])
        os.environ["HOME"] = FAKE_HOME
        os.environ["USERPROFILE"] = FAKE_PROFILE
        self.tmp = tempfile.TemporaryDirectory()

    def tearDown(self):
        issue.run, issue.notify, *env = self.old
        for name, value in zip(("HOME", "USERPROFILE"), env):
            if value is None:
                os.environ.pop(name, None)
            else:
                os.environ[name] = value
        self.tmp.cleanup()

    def body(self, text):
        p = Path(self.tmp.name) / "body.md"
        p.write_text(text)
        return str(p)

    def args(self, cmd, body_file, title="demo"):
        return {
            "open": SimpleNamespace(task="TASK-X", title=title, role="swe", status="pending", body_file=body_file, flag=[]),
            "comment": SimpleNamespace(n=7, role="swe", body_file=body_file, notify=None, status=None, flag=[], unflag=[]),
            "pr": SimpleNamespace(n=7, role="swe", body_file=body_file, notify=None),
            "review": SimpleNamespace(pr=8, verdict="PASS", body_file=body_file),
        }[cmd]

    def call(self, cmd, a):
        fn = {"open": issue.c_open, "comment": issue.c_comment, "pr": issue.c_pr, "review": issue.c_review}[cmd]
        err, out = io.StringIO(), io.StringIO()
        with contextlib.redirect_stderr(err), contextlib.redirect_stdout(out):
            try:
                fn(a)
                code = 0
            except SystemExit as e:
                code = e.code
        return code, err.getvalue() + out.getvalue()

    def assert_blocked(self, code, output, line, what="body", secret=None):
        self.assertNotEqual(code, 0)
        self.assertEqual(self.calls, [], "gh/git/herdr must not run")
        self.assertEqual(output, f"issue.py: {what} has local path (line {line}): use ~/ or a file name\n")
        if secret:
            self.assertNotIn(secret, output)

    def test_every_command_blocks_each_path_kind(self):
        for cmd in ("open", "comment", "pr", "review"):
            for kind, path in BAD.items():
                with self.subTest(cmd=cmd, kind=kind):
                    self.calls.clear()
                    code, out = self.call(cmd, self.args(cmd, self.body(f"first line\n\nlog at {path}\n")))
                    self.assert_blocked(code, out, 3, secret="log at")

    def test_every_command_sends_clean_bodies(self):
        for cmd in ("open", "comment", "pr", "review"):
            for kind, text in GOOD.items():
                with self.subTest(cmd=cmd, kind=kind):
                    self.calls.clear()
                    code, out = self.call(cmd, self.args(cmd, self.body(f"result\nsee {text}\n")))
                    self.assertEqual(code, 0, out)
                    sent = [c for c in self.calls if c[0] == "gh" and "--body" in c]
                    self.assertEqual(len(sent), 1)
                    self.assertIn(f"see {text}", sent[0][sent[0].index("--body") + 1])

    def test_open_blocks_title(self):
        for kind, path in BAD.items():
            with self.subTest(kind=kind):
                self.calls.clear()
                code, out = self.call("open", self.args("open", self.body("ok\n"), title=f"fix {path}"))
                self.assert_blocked(code, out, 1, what="title", secret="fix")

    def test_url_and_relative_paths_pass(self):
        for text in ("https://example.com/home/page", "./home/x", "~/home/x", "src/tmp/claude-notes",
                     "https://example.com/C:/Users/x", "Users\\x", "see Users/x", "%APPDATA%\\omniplay\\x.toml",
                     "%LOCALAPPDATA%\\omniplay", "C:\\Program Files\\x", FAKE_PROFILE + "2\\x"):
            with self.subTest(text=text):
                self.assertEqual(issue.check_local_paths(text), text)

    def test_path_after_cjk_text_is_blocked(self):
        with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
            issue.check_local_paths("路徑/home/fakeuser/x")

    def test_win_path_after_cjk_text_is_blocked(self):
        with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
            issue.check_local_paths("路徑C:\\Users\\fakeuser\\x")

    def test_unset_or_root_userprofile_blocks_nothing_extra(self):
        for value in (None, "", "C:\\", "/"):
            with self.subTest(value=value):
                if value is None:
                    os.environ.pop("USERPROFILE", None)
                else:
                    os.environ["USERPROFILE"] = value
                self.assertEqual(issue.check_local_paths("C:\\x and D:/y"), "C:\\x and D:/y")

    def test_body_file_is_read_as_utf8(self):
        # Stand in for Windows: a default encoding that is not UTF-8.
        class Cp1252Path(type(Path())):
            def read_text(self, encoding=None, errors=None):
                return super().read_text(encoding or "cp1252", errors)
        text = "結果：通過\n測試 12 項\n"
        p = Path(self.tmp.name) / "zh.md"
        p.write_bytes(text.encode("utf-8"))
        old = issue.Path
        issue.Path = Cp1252Path
        try:
            self.assertEqual(issue.body_of(str(p)), text)
        finally:
            issue.Path = old

    def test_stdin_body_is_read_as_utf8(self):
        text = "結果：通過\n"
        old = issue.sys.stdin
        issue.sys.stdin = io.TextIOWrapper(io.BytesIO(text.encode("utf-8")), encoding="cp1252")
        try:
            self.assertEqual(issue.body_of("-"), text)
        finally:
            issue.sys.stdin = old

    def test_own_home_prefix_of_other_dir_passes(self):
        self.assertEqual(issue.check_local_paths(FAKE_HOME + "2/x"), FAKE_HOME + "2/x")

    def test_gh_wrapper_blocks_body_and_title(self):
        # merge and the composed PR title send no user file; they reach GitHub only through gh().
        for flag, what in (("--body", "body"), ("--title", "title")):
            for path in BAD.values():
                with self.subTest(flag=flag, path=path):
                    self.calls.clear()
                    err = io.StringIO()
                    with contextlib.redirect_stderr(err), self.assertRaises(SystemExit) as e:
                        issue.gh("pr", "comment", "8", flag, f"ok\n{path}")
                    self.assert_blocked(e.exception.code, err.getvalue(), 2, what=what)


class MergeCi(unittest.TestCase):
    """Decision 153: merge reads the linux check of the PR's current head before the test merge.
    A fake run stands in for gh and git; it stops at the first git fetch, so nothing is merged or pushed."""
    HEAD = "b" * 40
    base = "main"

    class Fetched(Exception):
        pass

    def setUp(self):
        self.calls = []
        self.old = issue.run
        issue.run = self.fake

    def tearDown(self):
        issue.run = self.old

    def fake(self, cmd, cwd=None, check=True, inp=None):
        self.calls.append(cmd)
        s = " ".join(cmd)
        if cmd[0] == "git":
            if "fetch" in cmd:
                raise self.Fetched()
            return "c" * 40   # rev-parse: the release line is cut, so the target check lets any branch pass
        self.assertEqual(cmd[0], "gh")
        if "headRefName,state,closingIssuesReferences" in s:
            return json.dumps({"headRefName": "TASK-X", "state": "OPEN", "closingIssuesReferences": [],
                               "baseRefName": self.base})
        if "comments,headRefOid" in s:
            body = f"**Review：** PASS\n**Head：** {self.HEAD}\n"
            return json.dumps({"headRefOid": self.HEAD, "comments": [{"body": body}]})
        if "headRefOid,statusCheckRollup" in s:
            return json.dumps({"headRefOid": self.ci_head, "statusCheckRollup": self.rollup})
        raise AssertionError(f"unexpected call {cmd}")

    @staticmethod
    def check(name, status, conclusion=""):
        return {"__typename": "CheckRun", "name": name, "status": status, "conclusion": conclusion}

    def merge(self, rollup, force=False, ci_head=None):
        self.rollup, self.ci_head = rollup, ci_head or self.HEAD
        out = io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
            try:
                issue.c_merge(SimpleNamespace(pr=8, force=force))
                return "returned", out.getvalue()
            except self.Fetched:
                return "fetched", out.getvalue()
            except SystemExit as e:
                self.assertNotEqual(e.code, 0)
                return "refused", out.getvalue()

    def assert_refused(self, result, *words):
        self.assertEqual(result[0], "refused", result[1])
        for w in words:
            self.assertIn(w, result[1])
        self.assertFalse(any(c[0] == "git" and "fetch" in c for c in self.calls), "no test merge after a refusal")

    def test_merge_hold_label_is_refused(self):
        old = self.fake
        def held(cmd, cwd=None, check=True, inp=None):
            if cmd[0] == "gh" and "headRefName,state,closingIssuesReferences" in " ".join(cmd):
                return json.dumps({"headRefName": "TASK-X", "state": "OPEN", "closingIssuesReferences": [],
                                   "labels": [{"name": "merge:hold"}], "baseRefName": "main"})
            return old(cmd, cwd, check, inp)
        issue.run = held
        self.assert_refused(self.merge([self.check("linux", "COMPLETED", "SUCCESS")]), "merge:hold")

    def test_base_not_main_is_refused(self):
        self.base = "Y-SHORTS-SHELF"
        for force in (False, True):
            with self.subTest(force=force):
                self.calls.clear()
                result = self.merge([self.check("linux", "COMPLETED", "SUCCESS")], force=force)
                self.assert_refused(result, "PR #8 base is Y-SHORTS-SHELF, not main; author runs gh pr edit 8 --base main")
                self.assertEqual([c for c in self.calls if c[0] == "git"], [], "no git command (fetch, merge, push)")
                self.assertEqual(len(self.calls), 1, "only the first gh pr view runs")
                self.assertIn("baseRefName", " ".join(self.calls[0]))

    def test_pass_goes_on_to_test_merge(self):
        # A failing windows check does not count.
        self.assertEqual(self.merge([self.check("windows", "COMPLETED", "FAILURE"),
                                     self.check("linux", "COMPLETED", "SUCCESS")])[0], "fetched")

    def test_failure_is_refused(self):
        self.assert_refused(self.merge([self.check("linux", "COMPLETED", "FAILURE"),
                                        self.check("windows", "COMPLETED", "SUCCESS")]), "linux", "FAILURE")

    def test_running_is_refused(self):
        self.assert_refused(self.merge([self.check("linux", "IN_PROGRESS")]), "linux", "等 CI")

    def test_no_linux_check_is_refused(self):
        for rollup in ([], None, [self.check("windows", "COMPLETED", "SUCCESS")]):
            with self.subTest(rollup=rollup):
                self.calls.clear()
                self.assert_refused(self.merge(rollup), "no linux check")

    def test_force_still_checks(self):
        self.assert_refused(self.merge([self.check("linux", "COMPLETED", "FAILURE")], force=True), "linux", "FAILURE")
        self.calls.clear()
        self.assert_refused(self.merge([self.check("linux", "QUEUED")], force=True), "等 CI")

    def test_checks_of_a_newer_head_are_not_used(self):
        self.assert_refused(self.merge([self.check("linux", "COMPLETED", "SUCCESS")], ci_head="d" * 40),
                            "changed after review")


if __name__ == "__main__":
    unittest.main()
