#!/usr/bin/env python3
"""Tests of tools/rereview.py with temporary git repos: main-only and author-change.

  python3 -I tools/test_rereview.py"""
import importlib.util
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
spec = importlib.util.spec_from_file_location("rereview", ROOT / "tools/rereview.py")
rr = importlib.util.module_from_spec(spec)
spec.loader.exec_module(rr)


class Repo(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = Path(self.tmp.name)
        rr.ROOT = self.dir
        self.g("init", "-q", "-b", "main")
        self.g("config", "user.name", "t")
        self.g("config", "user.email", "t@example.invalid")
        self.write("a.txt", "1\n2\n3\n")
        self.commit("base")
        self.g("branch", "-q", "origin-main")  # stands in for origin/main
        self.g("checkout", "-q", "-b", "feat")
        self.write("feat.txt", "x\n")
        self.commit("feat 1")
        self.old = self.head()

    def tearDown(self):
        self.tmp.cleanup()

    def g(self, *a):
        return subprocess.run(["git", *a], cwd=self.dir, check=True, capture_output=True, text=True).stdout.strip()

    def write(self, name, text):
        (self.dir / name).write_text(text, encoding="utf-8")

    def commit(self, msg):
        self.g("add", "-A")
        self.g("commit", "-q", "-m", msg)

    def head(self):
        return self.g("rev-parse", "HEAD")

    def advance_main_and_merge(self):
        self.g("checkout", "-q", "origin-main")
        self.write("other.txt", "o\n")
        self.commit("main moves")
        self.g("checkout", "-q", "feat")
        self.g("merge", "-q", "--no-ff", "-m", "merge main", "origin-main")

    def classify(self):
        new = self.head()
        return rr.classify(rr.base_of(self.old, "origin-main"), self.old, rr.base_of(new, "origin-main"), new)

    def test_main_only(self):
        self.advance_main_and_merge()
        kind, _, files = self.classify()
        self.assertEqual((kind, files), ("main-only", []))
        self.assertEqual(len(rr.merges(self.old, self.head(), "origin-main")), 1)

    def test_author_change(self):
        self.advance_main_and_merge()
        self.write("feat.txt", "x\ny\n")
        self.commit("feat 2")
        kind, _, files = self.classify()
        self.assertEqual(kind, "author-change")
        self.assertIn("feat.txt", files)
        self.assertNotIn("other.txt", files)

    def test_no_merge_conflict_shows_dash(self):
        self.advance_main_and_merge()
        self.assertEqual(rr.remerge(self.head()), "-")

    def test_clean_merge_has_no_warning(self):
        self.advance_main_and_merge()
        lines = rr.merge_lines(self.head())
        self.assertFalse(any("WARNING" in l for l in lines))
        self.assertEqual(lines[1:], ["    -"])

    def test_conflict_resolution_warns(self):
        self.g("checkout", "-q", "origin-main")
        self.write("a.txt", "1\nmain\n3\n")
        self.commit("main edits a")
        self.g("checkout", "-q", "feat")
        self.write("a.txt", "1\nfeat\n3\n")
        self.commit("feat edits a")
        subprocess.run(["git", "merge", "-q", "--no-ff", "origin-main"], cwd=self.dir, capture_output=True)
        self.write("a.txt", "1\nboth\n3\n")
        self.commit("merge main")
        lines = rr.merge_lines(self.head())
        warns = [l for l in lines if "WARNING" in l]
        self.assertEqual(len(warns), 1)
        self.assertIn(self.head()[:9], warns[0])
        self.assertTrue(any("both" in l for l in lines))

    def test_last_reviewed_head(self):
        sha = "a" * 40
        comments = [{"body": f"**Review：** FAIL\n**Head：** {'b' * 40}"}, {"body": "chat"},
                    {"body": f"【review】\n\n**Review：** PASS\n**Head：** {sha}\n\nok"}, {"body": "later chat"}]
        self.assertEqual(rr.last_reviewed_head(comments), sha)
        self.assertIsNone(rr.last_reviewed_head([{"body": "x"}]))


if __name__ == "__main__":
    unittest.main()
