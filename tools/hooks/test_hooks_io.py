#!/usr/bin/env python3
"""The 4 hooks run as settings.json runs them (python -I, UTF-8 bytes on stdin), with Chinese input
(DEF-WIN-HOOKS). herdr is missing: the deny / block must still come.
Run: python3 -I -B tools/hooks/test_hooks_io.py"""
import json
import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.realpath(__file__))


def run(hook, inp, **env):
    """(stdout JSON or None, stderr) of a hook. No test sends a real prompt: HERDR_BIN_PATH is no file.
    The user's own notify setting is hidden: no env var, and a home directory that does not exist."""
    nohome = os.path.join(HERE, "no-such-home")
    e = {**os.environ, "HERDR_BIN_PATH": os.path.join(HERE, "no-such-herdr"), "HERDR_PANE_ID": "?",
         "HOME": nohome, "USERPROFILE": nohome}
    for name in ("NF_HOOK_NOTIFY_PANE", "PYTHONUTF8", "PYTHONIOENCODING"):
        e.pop(name, None)
    e.update(env)
    r = subprocess.run([sys.executable, "-I", "-B", os.path.join(HERE, hook)], env=e, capture_output=True,
                       input=json.dumps(inp, ensure_ascii=False).encode("utf-8"), timeout=60)
    assert r.returncode == 0, r.stderr.decode("utf-8", "replace")
    out = r.stdout.decode("utf-8")  # strict: the hook writes UTF-8
    return json.loads(out) if out.strip() else None, r.stderr.decode("utf-8")


QUESTION = {"tool_input": {"questions": [{"question": "要用哪一個字幕？", "options": [{"label": "繁體中文"}]}]}}


def pane_in(name):
    with open(os.path.join(HERE, name), encoding="utf-8") as f:
        d = json.load(f)
    return d.get("coordinator") or d["pane"]


class NotifyTarget(unittest.TestCase):
    """TD-HOOKS-HOME-NOTIFY: NF_HOOK_NOTIFY_PANE, then ~/.config/omniplay/hooks.json, then the coordinator."""

    def targets(self, config=None, **env):
        """Run ask_guard and notify with a temporary home holding `config` (bytes; "dir" = a directory).
        Returns (pane ask_guard sent to, its deny reason, pane notify sent to)."""
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, ".config", "omniplay", "hooks.json")
            if config == "dir":
                os.makedirs(path)
            elif config is not None:
                os.makedirs(os.path.dirname(path))
                with open(path, "wb") as f:
                    f.write(config)
            env = {"HOME": d, "USERPROFILE": d, "XDG_RUNTIME_DIR": d, "NF_HOOK_DRYRUN": "1", **env}
            out, err = run("ask_guard.py", QUESTION, **env)
            self.assertEqual(out["hookSpecificOutput"]["permissionDecision"], "deny")
            _, err2 = run("notify.py", {"notification_type": "permission_prompt", "message": "需要權限"}, **env)
            self.assertIn("要用哪一個字幕？", err)
            self.assertIn("【卡住】?（?）：需要權限", err2)
            sent = [e.split("[dryrun] -> ", 1)[1].split(": ", 1)[0] for e in (err, err2)]
            return sent[0], out["hookSpecificOutput"]["permissionDecisionReason"], sent[1]

    def check(self, pane, *a, **kw):
        ask, reason, note = self.targets(*a, **kw)
        self.assertEqual((ask, note), (pane, pane))
        self.assertIn(f"coordinator（{pane}）", reason)

    def test_env(self):
        self.check("w9:pE", NF_HOOK_NOTIFY_PANE="w9:pE")

    def test_file(self):
        self.check("w9:pF", b'{"notify_pane": "w9:pF"}')

    def test_file_with_bom(self):
        self.check("w9:pB", b'\xef\xbb\xbf{"notify_pane": "w9:pB"}')

    def test_env_over_file(self):
        self.check("w9:pE", b'{"notify_pane": "w9:pF"}', NF_HOOK_NOTIFY_PANE="w9:pE")

    def test_empty_env_is_unset(self):
        self.check("w9:pF", b'{"notify_pane": "w9:pF"}', NF_HOOK_NOTIFY_PANE="")

    def test_not_set(self):
        self.assertEqual(pane_in("coordinator.json"), pane_in("roles.json"))
        self.check(pane_in("roles.json"))

    def test_bad_file(self):
        for config in ("dir", b"", b"{", b"\xff\xfe\x00", b"[]", b'"w9:pF"', b"{}", b'{"notify_pane": 5}',
                       b'{"notify_pane": ""}', b'{"notify_pane": "a\\u0000b"}', b"[" * 100000):
            with self.subTest(config=config if config == "dir" else config[:40]):
                self.check(pane_in("roles.json"), config)

    def test_configured_pane_without_herdr(self):
        out, _ = run("ask_guard.py", QUESTION, NF_HOOK_NOTIFY_PANE="w9:pE")
        self.assertEqual(out["hookSpecificOutput"]["permissionDecision"], "deny")
        self.assertIn("通知 coordinator 失敗", out["hookSpecificOutput"]["permissionDecisionReason"])


class Hooks(unittest.TestCase):
    def test_ask_guard_without_herdr(self):
        out, _ = run("ask_guard.py", QUESTION)
        self.assertEqual(out["hookSpecificOutput"]["permissionDecision"], "deny")
        self.assertIn("通知 coordinator 失敗", out["hookSpecificOutput"]["permissionDecisionReason"])

    def test_ask_guard_text(self):
        out, err = run("ask_guard.py", QUESTION, NF_HOOK_DRYRUN="1")
        self.assertIn("要用哪一個字幕？（選項：繁體中文）", err)
        self.assertIn("已經轉給 coordinator", out["hookSpecificOutput"]["permissionDecisionReason"])

    def test_notify(self):
        with tempfile.TemporaryDirectory() as d:
            inp = {"notification_type": "permission_prompt", "message": "需要權限：執行指令"}
            _, err = run("notify.py", inp, NF_HOOK_DRYRUN="1", XDG_RUNTIME_DIR=d)
            self.assertIn("需要權限：執行指令", err)
            run("notify.py", {**inp, "message": "再一次"}, XDG_RUNTIME_DIR=d)

    def test_display_guard(self):
        out, _ = run("display_guard.py", {"tool_name": "PowerShell", "cwd": HERE,
                                          "tool_input": {"command": "# 播放測試\n& ./omniplay play 81205851"}})
        self.assertIn("租約", out["hookSpecificOutput"]["permissionDecisionReason"])

    def test_display_guard_lone_cr(self):
        """TD-HOOKS-PS-EDGE: a CR alone in the JSON command is a line break."""
        out, _ = run("display_guard.py", {"tool_name": "PowerShell", "cwd": HERE,
                                          "tool_input": {"command": "git status\romniplay play 81205851"}})
        self.assertIn("租約", out["hookSpecificOutput"]["permissionDecisionReason"])

    def stop(self, text, *tool_cmds):
        entries = [{"type": "user", "message": {"content": text}}] + [
            {"type": "assistant", "message": {"content": [{"type": "tool_use", "input": {"command": c}}]}}
            for c in tool_cmds]
        with tempfile.TemporaryDirectory() as d:
            tp = os.path.join(d, "t.jsonl")
            with open(tp, "w", encoding="utf-8") as f:
                f.write("".join(json.dumps(e, ensure_ascii=False) + "\n" for e in entries))
            return run("stop_guard.py", {"transcript_path": tp})[0]

    def test_stop_guard_issue(self):
        out = self.stop("請執行 issue #1（先看內容）", "echo 中文")
        self.assertEqual(out["decision"], "block")
        self.assertIn("issue #1", out["reason"])
        self.assertIsNone(self.stop("請執行 issue #1", "python tools\\issue.py comment 1 --body-file 回覆.md"))

    def test_stop_guard_handoff(self):
        with tempfile.TemporaryDirectory() as d:
            handoff = os.path.join(d, "任務.md")
            with open(handoff, "w", encoding="utf-8") as f:
                f.write("# 任務\n## Reply\n")
            out = self.stop(f"請執行 {handoff}")
            self.assertEqual(out["decision"], "block")
            self.assertIn("Reply 區是空的", out["reason"])


if __name__ == "__main__":
    unittest.main(verbosity=1)
