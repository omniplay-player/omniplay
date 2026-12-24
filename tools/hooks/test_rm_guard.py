#!/usr/bin/env python3
"""Tests of rm_guard.py (TD-HOOK-RM-VAR). Run: python3 -I -B tools/hooks/test_rm_guard.py"""
import json
import os
import subprocess
import sys
import unittest

HERE = os.path.dirname(os.path.realpath(__file__))
sys.path.insert(0, HERE)
import rm_guard as g  # noqa: E402

BLOCK = {
    "rm -rf $S/x": 'rm -rf "${S:?}/x"',
    'rm "$D"/a': 'rm "${D:?}/a"',
    "rm ${T}/b": 'rm "${T:?}/b"',
    "cd x && rm -f $S/y": 'rm -f "${S:?}/y"',
    "rm a $S/b": 'rm a "${S:?}/b"',
    "sudo rm -rf $S/x": 'sudo rm -rf "${S:?}/x"',
    "sudo -u root rm $S/x": 'sudo -u root rm "${S:?}/x"',
    "command rm $S/x": 'command rm "${S:?}/x"',
    "/bin/rm $S/x": '/bin/rm "${S:?}/x"',
    "/usr/bin/rm $S/x": '/usr/bin/rm "${S:?}/x"',
    "true; rm $S/x": 'rm "${S:?}/x"',
    "true || rm $S/x": 'rm "${S:?}/x"',
    "ls | rm $S/x": 'rm "${S:?}/x"',
    "X=1 rm $S/x": 'X=1 rm "${S:?}/x"',
    "sudo -u nobody rm -f $X/a": 'sudo -u nobody rm -f "${X:?}/a"',
    "LC_ALL=C rm $X/a": 'LC_ALL=C rm "${X:?}/a"',
    "sudo rm $X/a": 'sudo rm "${X:?}/a"',
    "rm ${S:-/tmp}/x": 'rm "${S:?}/x"',
    'rmdir "$W/$d"': 'rmdir "${W:?}/${d:?}"',
    "sudo rmdir $X/a": 'sudo rmdir "${X:?}/a"',
    "/usr/bin/rmdir $X/a": '/usr/bin/rmdir "${X:?}/a"',
    "/bin/rmdir $X/a": '/bin/rmdir "${X:?}/a"',
    "command rmdir $X/a": 'command rmdir "${X:?}/a"',
    "X=1 rmdir $S/x": 'X=1 rmdir "${S:?}/x"',
}
ALLOW = [
    'rm "${S:?}"/x', 'rm -rf "${S:?}/x"', "rm -rf /tmp/a/b", "echo $S; rm /tmp/a",
    'git commit -m "rm $X"', "echo 'rm $X'", "cat <<'EOF'\nrm $X\nEOF", "cat <<EOF\nrm $X\nEOF",
    'rmdir "${W:?}/x"', "rmdir /tmp/a", "rmdir '$S/x'", "git rmdir $S", "git rm $S/x", "cargo rm $S", "npm rm $S", "rm '$S/x'", "rm \\$S/x", "ls $S", "rm 'unbalanced $S", 'rm "$X', "rm '$X",
    "", "# rm $X",
]


class Guard(unittest.TestCase):
    def test_block(self):
        for cmd, fixed in BLOCK.items():
            with self.subTest(cmd):
                r = g.decide(cmd)
                self.assertIsNotNone(r)
                self.assertIn(fixed, r)

    def test_allow(self):
        for cmd in ALLOW:
            with self.subTest(cmd):
                self.assertIsNone(g.decide(cmd))

    def run_hook(self, stdin):
        return subprocess.run([sys.executable, "-I", "-B", os.path.join(HERE, "rm_guard.py")], input=stdin,
                              capture_output=True, encoding="utf-8")

    def test_output_format(self):
        p = self.run_hook(json.dumps({"tool_input": {"command": "rm -rf $S/x"}}))
        o = json.loads(p.stdout)["hookSpecificOutput"]
        self.assertEqual((o["hookEventName"], o["permissionDecision"]), ("PreToolUse", "deny"))
        self.assertIn('rm -rf "${S:?}/x"', o["permissionDecisionReason"])

    def test_allow_output_empty(self):
        p = self.run_hook(json.dumps({"tool_input": {"command": 'rm "${S:?}"/x'}}))
        self.assertEqual((p.returncode, p.stdout), (0, ""))

    def test_fail_open(self):
        for stdin in ("not json", "{}", json.dumps({"tool_input": None})):
            with self.subTest(stdin):
                p = self.run_hook(stdin)
                self.assertEqual((p.returncode, p.stdout), (0, ""))


if __name__ == "__main__":
    unittest.main()
