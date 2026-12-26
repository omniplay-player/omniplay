#!/usr/bin/env python3
"""Tests of review_guard.py (issue #1034). Run: python3 -I -B tools/hooks/test_review_guard.py"""
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = os.path.dirname(os.path.realpath(__file__))
sys.path.insert(0, HERE)
import review_guard as g  # noqa: E402

DENY = [
    "git diff --output=/tmp/x", "git show --output x", "git diff --outp=x", "git diff --output-indicator-new=x",
    "git log -p --ext-diff", "git log -p --ext", "git show --textconv", "git -c diff.external=x diff", "git diff -c x",
    "rg --pre cat x", "rg x", "cat x", "git push", "git commit -m x", "gh pr merge 1", "gh pr comment 1 --body x",
    "gh pr diff 1037 > x", "gh pr view 1 | sh", "gh pr view 1; id", "gh pr view 1 && id", "gh pr view 1 & id",
    "gh pr view `id`", "gh pr view $(id)", "gh pr view 1\nid", "git diff < x", "git diff x $HOME/key", "git diff x {/etc/passwd,y}",
    "git diff --no-index a b", "git diff a /etc/passwd", "git diff a ~/key", "git diff a ../key", "git diff a 'b/../../key'",
    'git diff a "/etc/passwd"', "git diff a \\/etc/passwd", "git show HEAD:../x",
    "gh pr view 1 --json title -q env.ANTHROPIC_API_KEY", "gh pr view 1 --json title -qenv", "git diff 'unbalanced",
    "python3 tools/rereview.py 1; id", "python3 tools/other.py", "python3 tools/rereview.pyx",
    "python3 tools/issue.py merge 5", "python3 tools/issue.py review 5 PASS --body-file ~/key",
    "python3 tools/issue.py review 5 PASS --body-file - < x",
    "python3 tools/issue.py review 5 PASS --body-file - <<EOF\n$(id)\nEOF",
    "python3 tools/issue.py review 5 PASS --body-file - <<'EOF'\nx\nEOF\nid",
    "python3 tools/issue.py review 5 PASS --body-file - <<'EOF'\nx\nEOF\nid\nEOF",
    "python3 tools/issue.py review 5 PASS --body-file - <<'EOF' | sh\nx\nEOF",
    "gh pr view 1 --json a <<'EOF'\nx\nEOF", "",
]
ALLOW = [
    "python3 tools/issue.py review 5 PASS --body-file - <<'EOF'\n結果 `a | b` > $(x); EOF 在行內\n\n| t |\nEOF",
    "python3 tools/issue.py review 5 FAIL --body-file - <<'EOF'\nx\nEOF\n",
    "gh pr diff 1037", "gh pr diff 1037 -R omniplay-player/omniplay --name-only", "gh pr view 1 --comments", "gh pr checks 1",
    "gh issue view 1034 --comments", "git log --oneline -5 --pretty=format:%h", "git show HEAD:tools/patrol.py",
    "git diff origin/main...abc123 -- tools/patrol.py", "git log a..b -p", "git diff --stat", "python3 tools/rereview.py 5",
]


def verdict(pr, body="x"):
    return f"python3 tools/issue.py review {pr} PASS --body-file - <<'EOF'\n{body}\nEOF"


def bash(cmd):
    return g.check("/m", {"tool_name": "Bash", "tool_input": {"command": cmd}})


@mock.patch.dict(os.environ, {"REVIEW_GUARD_PR": "5"})
class Bash(unittest.TestCase):
    def test_deny(self):
        for cmd in DENY:
            with self.subTest(cmd):
                try:
                    self.assertTrue(g.check("/m", {"tool_name": "Bash", "tool_input": {"command": cmd}}))
                except ValueError:
                    pass  # main() denies: Hook.test_fails_closed

    def test_allow(self):
        for cmd in ALLOW:
            with self.subTest(cmd):
                self.assertIsNone(g.check("/m", {"tool_name": "Bash", "tool_input": {"command": cmd}}))

    def test_verdict_only_to_the_pr_of_this_review(self):
        with mock.patch.dict(os.environ, {"REVIEW_GUARD_PR": "1037"}):
            self.assertIsNone(bash(verdict(1037)))
            for pr in (1036, 103, 10370, "01037", "１０３７"):
                self.assertIn("這次審查的 PR", bash(verdict(pr)), pr)
            for cmd in ("gh pr diff 1036", "gh pr view 1036", "gh pr checks 1036"):
                self.assertIsNone(bash(cmd), cmd)

    def test_no_verdict_without_a_valid_pr(self):
        for value in ("", "0", "-5", "x", "5 ", "5\n", "05", "５"):
            with self.subTest(value), mock.patch.dict(os.environ, {"REVIEW_GUARD_PR": value}):
                self.assertIn("REVIEW_GUARD_PR", bash(verdict(5)) or "")
        with mock.patch.dict(os.environ):
            del os.environ["REVIEW_GUARD_PR"]
            self.assertIn("REVIEW_GUARD_PR", bash(verdict(1037)))
            self.assertIsNone(bash("gh pr diff 1037"))

    def test_expansion_characters(self):
        for cmd in ("git diff AGENTS.md(e:'id':)", "git log *", "git show HEAD~1", "gh pr diff {1,2}", "git log ?", "git log [a]",
                    "git log !x", 'git log "*"', """git log "'" * "'\"""", "git log 'a'*'b'"):
            self.assertTrue(bash(cmd), cmd)
        for c in "()*?[]!~":
            why = bash(f"git log secret{c}")
            self.assertEqual(why, "沒有單引號的展開字元", c)  # the rule, not the command
            self.assertIsNone(bash(f"git log 'x{c}'"), c)
        self.assertIsNone(bash("git show 'HEAD~1'"))
        self.assertIsNone(bash(verdict(5, "f(x) * [y] {z} ~ ! ?")))

    def test_other_tool_with_a_command(self):
        self.assertTrue(g.check("/m", {"tool_name": "Monitor", "tool_input": {"command": "git diff"}}))
        self.assertIsNone(g.check("/m", {"tool_name": "TodoWrite", "tool_input": {"todos": []}}))


class Paths(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve() / "main"
        (self.root / "sub").mkdir(parents=True)
        (self.root / "sub/a").write_text("a", encoding="utf-8")
        (self.root.parent / "main-key").write_text("k", encoding="utf-8")

    def denied(self, tool, cwd=None, **args):
        return g.check(str(self.root), {"tool_name": tool, "tool_input": args, "cwd": str(cwd or self.root)})

    def test_read(self):
        for p in (self.root / "sub/a", "sub/a", self.root / "sub/../sub/a"):
            self.assertIsNone(self.denied("Read", file_path=str(p)), p)
        for p in (self.root.parent / "main-key", "/etc/passwd", f"{self.root}/../x", "../main-key", "~/.config/claude-oauth/api.token"):
            why = self.denied("Read", file_path=str(p))
            self.assertTrue(why, p)
            self.assertNotIn(os.path.basename(str(p)), why)
        self.assertTrue(self.denied("Read", cwd=self.root.parent, file_path="main-key"))

    def test_symlink(self):
        try:
            (self.root / "out").symlink_to(self.root.parent / "main-key")
            (self.root / "in").symlink_to(self.root / "sub/a")
        except OSError:
            self.skipTest("no symlinks here")  # Windows without the privilege
        self.assertTrue(self.denied("Read", file_path=str(self.root / "out")))
        self.assertIsNone(self.denied("Read", file_path=str(self.root / "in")))

    def test_grep_and_glob(self):
        self.assertIsNone(self.denied("Grep", pattern="/etc/.."))  # a regex, not a path
        self.assertIsNone(self.denied("Grep", pattern="x", path="sub", glob="*.{py,rs}"))
        self.assertIsNone(self.denied("Glob", pattern="**/*.py"))
        for args in ({"path": "/etc"}, {"path": ".."}, {"glob": "../*"}):
            self.assertTrue(self.denied("Grep", pattern="x", **args), args)
        for args in ({"pattern": "/etc/*"}, {"pattern": "~/*"}, {"pattern": "sub/../../*"}, {"pattern": "{/etc/passwd,x}"},
                     {"pattern": "*", "path": "/etc"}):
            self.assertTrue(self.denied("Glob", **args), args)


class Hook(unittest.TestCase):
    def run_hook(self, data):
        r = subprocess.run([sys.executable, "-I", os.path.join(HERE, "review_guard.py"), HERE], input=data, capture_output=True)
        self.assertEqual(r.returncode, 0, r.stderr)
        return json.loads(r.stdout)["hookSpecificOutput"]["permissionDecision"] if r.stdout else None

    def test_decisions(self):
        def bash(c):
            return json.dumps({"tool_name": "Bash", "tool_input": {"command": c}}).encode()
        self.assertIsNone(self.run_hook(bash("git diff")))
        self.assertEqual(self.run_hook(bash("git diff --output=x")), "deny")

    def test_fails_closed(self):
        for data in (b"", b"{}", b'{"tool_name": "Read", "tool_input": {}}',
                     json.dumps({"tool_name": "Bash", "tool_input": {"command": "git diff 'x"}}).encode()):
            self.assertEqual(self.run_hook(data), "deny", data)


if __name__ == "__main__":
    unittest.main()
