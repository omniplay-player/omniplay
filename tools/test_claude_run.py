#!/usr/bin/env python3
"""Tests of tools/claude_run.py (issue #1092). A fake claude-api in a temporary directory. No network, no real claude, no key file.

  python3 -I tools/test_claude_run.py"""
import contextlib
import io
import json
import os
import re
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

TOOLS = Path(__file__).resolve().parent
sys.path.insert(0, str(TOOLS))
import claude_run as cr  # noqa: E402

KEY = "sk-ant-fake-for_tests"
LINUX = unittest.skipUnless(sys.platform.startswith("linux"), "needs flock, /proc and prctl")


class Case(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.d = Path(tmp.name)


@LINUX
class Budget(Case):
    def problem(self, left="199.49", code=0, sleep=0, limit=20, who="審查"):
        api = self.d / "claude-api"
        api.write_text(f'#!/bin/sh\n[ "$*" = status ] || exit 9\n[ {sleep} = 0 ] || exec sleep {sleep}\n'
                       f"echo '已用 $0.51／$200，剩 ${left}，還有 23 天，平均每天要用 $8.67'\nexit {code}\n", encoding="utf-8")
        api.chmod(0o755)
        return cr.budget_problem(str(api), limit, who)

    def test_enough(self):
        for left in ("2", "2.00", "199.49", "1,234.56"):
            self.assertIsNone(self.problem(left), left)

    def test_too_little(self):
        for left in ("1.99", "0.00", "-3.10"):
            self.assertEqual(self.problem(left), "API 剩餘金額不足 $2，沒有起審查", left)
        self.assertEqual(self.problem("1.99", who=" qa-p"), "API 剩餘金額不足 $2，沒有起 qa-p")

    def test_unknown(self):
        text = "讀不到 API 預算，沒有起審查"
        self.assertEqual(self.problem("?"), text)
        self.assertEqual(self.problem(code=1), text)
        self.assertEqual(self.problem(sleep=30, limit=0.5), text)
        self.assertEqual(cr.budget_problem(str(self.d / "missing"), 20, "審查"), text)
        self.assertEqual(self.problem("?", who=" qa-p"), "讀不到 API 預算，沒有起 qa-p")


@LINUX
class RunClaude(Case):
    def test_output_without_key_and_env_as_given(self):
        code = (f"import os, sys; print('out {KEY}', os.getcwd(), *sorted(k for k in os.environ if k != 'LC_CTYPE'));"
                f"print('err {KEY}', file=sys.stderr); sys.exit(3)")
        rc, out, err = cr.run_claude([sys.executable, "-I", "-c", code], str(self.d), {"ONLY": "1"})
        self.assertEqual((rc, out, err), (3, f"out [redacted] {self.d.resolve()} ONLY\n", "err [redacted]\n"))


@LINUX
class Slot(Case):
    def test_lock_and_text(self):
        path = self.d / "slot-1.lock"
        self.assertIsNone(cr.read_lock(path))  # no file
        fd = cr.lock_slot(path)
        self.addCleanup(os.close, fd)
        self.assertIsNone(cr.lock_slot(path))
        self.assertIsNone(cr.read_lock(path))  # empty
        info = {"pid": os.getpid(), "ticks": cr.start_ticks(os.getpid()), "pr": 5}
        cr.set_slot(fd, info)
        self.assertEqual(cr.read_lock(path, "pr"), dict(info, alive=True))
        self.assertIsNone(cr.read_lock(path, "pr", "started"))  # a key is missing
        cr.set_slot(fd, dict(info, ticks=info["ticks"] + 1))  # the pid belongs to another process now
        self.assertIs(cr.read_lock(path)["alive"], False)
        cr.set_slot(fd, None)
        self.assertEqual(path.read_bytes(), b"")


class Cost(Case):
    def test_today_counts_only_the_rows_of_the_prefix(self):
        now = time.strftime("%Y-%m-%dT%H:%M:%S%z")
        ledger = self.d / "ledger.tsv"
        ledger.write_text("".join(f"{t}\t{usd}\t/x\t-\t{note}\n" for t, usd, note in (
            (now, 0.5, "review PR#5"), (now, 1.25, "qa TD-X"), (now, 9, "other"), ("2020-01-01T00:00:00+08:00", 9, "qa TD-OLD"))) + "broken\n",
            encoding="utf-8")
        for prefix, row in (("review PR#", "review PR#5 $0.50"), ("qa ", "qa TD-X $1.25")):
            out = io.StringIO()
            with mock.patch.object(cr, "LEDGER", ledger), contextlib.redirect_stdout(out):
                cr.print_today(prefix)
            first, last = out.getvalue().splitlines()
            self.assertRegex(first, rf"^\d{{4}}-\d\d-\d\d \d\d:\d\d {re.escape(row)}$")
            self.assertEqual(last, f"today total={row.split()[-1]}")

    def test_usage_row(self):
        row = cr.usage_row("qa", "qa TD-X", {}, "ERROR")
        self.assertEqual((row["role"], row["note"], row["model"], row["session_id"], row["result"]), ("qa", "qa TD-X", "", "", "ERROR"))
        for k in ("num_turns", "input_tokens", "output_tokens", "cache_creation_tokens", "cache_read_tokens", "total_cost_usd"):
            self.assertIsNone(row[k], k)
        self.assertEqual(json.loads(json.dumps(row)), row)
        row = cr.usage_row("review", "review PR#5", {"modelUsage": {"a": {"inputTokens": 1}, "b": {"inputTokens": 2}}}, "PASS")
        self.assertEqual((row["model"], row["input_tokens"], row["output_tokens"]), ("a,b", 3, 0))


class Import(unittest.TestCase):
    def test_without_fcntl(self):
        """Windows: patrol.py imports the tools there."""
        code = ("import sys; sys.modules['fcntl'] = None; sys.path.insert(0, sys.argv[1])\n"
                "import claude_run, qa_run, review_run; assert claude_run.fcntl is None")
        subprocess.run([sys.executable, "-I", "-c", code, str(TOOLS)], check=True, timeout=60)

    def test_the_tools_do_not_import_each_other(self):
        for f in ("claude_run.py", "review_run.py", "qa_run.py"):
            self.assertNotRegex((TOOLS / f).read_text(encoding="utf-8"), r"(?m)^\s*(import|from) (review_run|qa_run)\b", f)


if __name__ == "__main__":
    unittest.main()
