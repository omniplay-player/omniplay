#!/usr/bin/env python3
"""Tests of qa_guard.py (issue #1048). Run: python3 -I -B tools/hooks/test_qa_guard.py"""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = os.path.dirname(os.path.realpath(__file__))
sys.path.insert(0, HERE)
import qa_guard as g  # noqa: E402

RUN = "tools/headless.sh ./target/release/omniplay"
ENV = "tools/headless.sh env"
PLAYER = "./target/release/omniplay"


@unittest.skipUnless(sys.platform.startswith("linux"), "qa_run.py is for Linux")
class Guard(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.d = Path(tmp.name).resolve()
        self.root, self.run_dir = self.d / "main", self.d / "run"
        self.work, self.home = self.run_dir / "work", self.run_dir / "home"
        for p in (self.root / "tests/fixtures/browse", self.root / "target/release", self.root / "src", self.home, self.run_dir / "bin",
                  self.work / "release"):
            p.mkdir(parents=True)
        (self.root / "tests/fixtures/a.vtt").write_text("x", encoding="utf-8")
        (self.d / "secret").write_text("k", encoding="utf-8")
        self.report("# T\n\n**qa-p：** PASS\n\n內文")
        self.env = {"HOME": str(self.home), "QA_GUARD_ISSUE": "77", "NF_HEADLESS": "nftest-qa", "PATH": os.environ["PATH"],
                    **{k: str(self.home / v) for k, v in g.XDG.items()}}
        p = mock.patch.dict(os.environ, self.env, clear=True)
        p.start()
        self.addCleanup(p.stop)

    def report(self, text):
        (self.work / "report.md").write_text(text, encoding="utf-8")

    def tool(self, name, cwd=None, **args):
        """The reason of the denial. ValueError: main() denies too (test_fails_closed)."""
        try:
            return g.check(str(self.root), str(self.run_dir), {"tool_name": name, "tool_input": args, "cwd": str(cwd or self.root)})
        except ValueError as e:
            return f"ValueError {e}"

    def allow(self, *cmds):
        for c in cmds:
            with self.subTest(c):
                self.assertIsNone(self.tool("Bash", command=c))

    def deny(self, *cmds, why=""):
        for c in cmds:
            with self.subTest(c):
                self.assertIn(why, self.tool("Bash", command=c) or self.fail("allowed"))

    # ---- player ----

    def test_player_commands(self):
        self.allow(f"{RUN} browse --fake tests/fixtures/browse",
                   f"{RUN} browse --fake {self.root}/tests/fixtures/browse --fake-delay-ms 0 --fake-fail disney.home:1:5",
                   f"{RUN} test-play", f"{RUN} test-play 20", f"{RUN} test-play 20 --content angel --sub-lang zh-Hant --sub-bg-opacity 50",
                   f"{RUN} test-play --subs tests/fixtures/a.vtt", f"{RUN} yt-play aqz-KE-bpKQ 20", f"{RUN} yt-play aqz-KE-bpKQ 20 --max-height 720",
                   f"{RUN} --version")

    def test_other_players_and_commands(self):
        self.deny("tools/headless.sh /usr/bin/true", "tools/headless.sh ./target/debug/omniplay test-play", "tools/headless.sh omniplay test-play",
                  "tools/headless.sh --stop", "tools/headless.sh", f"tools/headless.sh {self.root}/target/release/omniplay --version",
                  "tools/headless.sh python3 tools/nflease.py run -- ./target/release/omniplay test-play", why="只能接")
        self.deny("tools/nflease.py run -- tools/headless.sh ./target/release/omniplay test-play", "python3 tools/nflease.py grant --self",
                  "python3 tools/cred_browser.py open netflix", f"{PLAYER} test-play", f"/x/{RUN} test-play")

    def test_subcommands(self):
        self.deny(RUN, f"{RUN} login netflix", f"{RUN} logout netflix", f"{RUN} play 80000000", f"{RUN} play --fake", f"{RUN} catalog home",
                  f"{RUN} --cdp 9336", f"{RUN} mfprobe", f"{RUN} --fake tests/fixtures/browse")
        self.deny(f"{RUN} browse", f"{RUN} browse --fake-delay-ms 1 --fake tests/fixtures/browse", why="--fake")

    def test_player_options(self):
        self.deny(f"{RUN} browse --fake tests/fixtures/browse --cache-dir /x", f"{RUN} browse --fake tests/fixtures/browse --cdp 9336",
                  f"{RUN} browse --fake", f"{RUN} browse --fake tests/fixtures/browse 5", f"{RUN} browse --fake tests/fixtures/browse login",
                  f"{RUN} test-play 20 30", f"{RUN} test-play --cdp", f"{RUN} test-play --sub-lang", f"{RUN} yt-play aqz-KE-bpKQ --cookies x",
                  why="參數不在清單")
        self.deny(f"{RUN} test-play --content netflix", f"{RUN} browse --fake tests/fixtures/browse --fake-delay-ms x", why="的值不對")
        self.deny(f"{RUN} yt-play", f"{RUN} yt-play https://x", why="影片 id")
        self.deny(f"{RUN} --version x")

    def test_player_paths(self):
        (self.root / "tests/fixtures/out").symlink_to(self.d)
        self.deny(f"{RUN} browse --fake /etc", f"{RUN} browse --fake src", f"{RUN} browse --fake tests/fixtures/../../src",
                  f"{RUN} browse --fake tests/fixtures/out", f"{RUN} browse --fake {self.work}", f"{RUN} test-play --subs {self.d}/secret",
                  f"{RUN} test-play --subs ../secret", why="測試檔")

    # ---- env ----

    def test_env(self):
        self.allow(f"{ENV} NFVIEW_UI_LAYOUT=1 {PLAYER} browse --fake tests/fixtures/browse",
                   f"{ENV} OMNIPLAY_NO_AUDIO=1 OMNIPLAY_WINDOW_SIZE=1248x591 NFVIEW_FAKE_E123=1 NFVIEW_FAKE_LICENSE_ERR=disney:quota {PLAYER} test-play 20",
                   f"{ENV} NFVIEW_UI_SCRIPT='1:key=enter;2.5: shot={self.work}/a.png;8:key=q' NFVIEW_UI_LAYOUT=1 {PLAYER} test-play 20",
                   f"{ENV} NFVIEW_UI_SCRIPT='1:text=$(x) `y` | z' {PLAYER} test-play 20")

    def test_env_needs_the_player(self):
        self.deny(ENV, f"{ENV} NFVIEW_UI_LAYOUT=x", f"{ENV} NFVIEW_UI_LAYOUT=x printenv",
                  f"{ENV} NFVIEW_UI_SCRIPT='1:key=q' printenv", f"{ENV} NFVIEW_UI_LAYOUT=1 env {PLAYER} test-play", why="後面")
        self.deny(f"{ENV} NFVIEW_UI_SCRIPT='1:key=q'")

    def test_env_names(self):
        self.deny(*(f"{ENV} {n}=x {PLAYER} test-play" for n in (
            "HOME", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "LD_PRELOAD", "PATH", "NF_HEADLESS", "OMNIPLAY_YT_ABR", "OMNIPLAY_TEST_BASE_JS",
            "NFVIEW_INJECT_NET_ERR", "nfview_ui_layout", "")), f"{ENV} NFVIEW_UI_LAYOUT=1 NFVIEW_UI_LAYOUT=1 {PLAYER} test-play",
            f"{ENV} NFVIEW_UI_LAYOUT=1 HOME=/x {PLAYER} test-play", why="env 只能設")
        self.deny(f"{ENV} -u HOME {PLAYER} test-play", f"{ENV} -i {PLAYER} test-play", f"{ENV} -S x {PLAYER} test-play",
                  f"{ENV} --chdir=/x {PLAYER} test-play", f"{ENV} NFVIEW_UI_LAYOUT=1 -u HOME {PLAYER} test-play")

    def test_env_fake_states(self):
        browse = f"{PLAYER} browse --fake tests/fixtures/browse"
        self.allow(*(f"{ENV} {v} {browse}" for v in (
            "NFVIEW_FAKE_AUTH_EXPIRED=netflix", "NFVIEW_FAKE_AUTH_EXPIRED=netflix,disney", "NFVIEW_FAKE_AUTH_EXPIRED=disney,netflix",
            "NFVIEW_FAKE_YT_STATE=nudge-cards", "NFVIEW_FAKE_NOTIFICATIONS=notifications.json", "NFVIEW_FAKE_NOTIFICATIONS=notifications-9.json",
            "NFVIEW_FAKE_AUTH_EXPIRED=disney NFVIEW_FAKE_YT_STATE=empty NFVIEW_UI_LAYOUT=1")))
        values = {"NFVIEW_FAKE_AUTH_EXPIRED": ("", "appletv", "netflix,netflix", "netflix,", ",netflix", "netflix,disney,netflix", "Netflix", "netflix=x"),
                  "NFVIEW_FAKE_YT_STATE": ("", "x", "nudge-", "empty,anon"),
                  "NFVIEW_FAKE_NOTIFICATIONS": ("", "../x.json", "../notifications.json", "/x/notifications.json", "notifications/x.json",
                                                "notifications..json", "notifications-json", "none.json", "notifications.json.x")}
        self.assertEqual(set(values), set(g.ENV_VALUES))
        self.deny(*(f"{ENV} {n}={v} {browse}" for n, vs in values.items() for v in vs), why="的值不在清單")
        self.deny(f"{ENV} NFVIEW_FAKE_AUTH_EXPIRED=netflix NFVIEW_FAKE_AUTH_EXPIRED=disney {browse}",
                  *(f"{ENV} {n}=netflix {browse}" for n in ("NFVIEW_INJECT_NET_ERR", "NFVIEW_INJECT_EXPIRED")), why="env 只能設")
        self.deny(f"{ENV} NFVIEW_FAKE_AUTH_EXPIRED=netflix", f"{ENV} NFVIEW_FAKE_YT_STATE=empty printenv", why="後面")

    def script(self, text):
        return f"{ENV} NFVIEW_UI_SCRIPT='{text}' {PLAYER} test-play 20"

    def test_shot_stays_in_work(self):
        (self.work / "out").symlink_to(self.d)
        (self.work / "link.png").symlink_to(self.d / "secret")
        w = self.work
        self.deny(*(self.script(f"1:shot={p}") for p in (
            "/x/a.png", "a.png", f"{w}/../a.png", f"{w}/../home/a.png", f"{w}/out/a.png", f"{w}/link.png", f"{w}/a.txt", f"{w}/release/a.png",
            f"{w}/.a.png", f"{self.run_dir}/bin/a.png", "")), self.script("1:shot"), self.script(f"1:key=q;2:shot={w}/../a.png"),
            self.script("1:key=q; 2: shot=/x/a.png"), self.script(f"1:shot={w}/a.png;2:shot=/x/a.png"), why="shot=")
        self.deny(self.script("key=q"), self.script("1:key=q;shot=/x.png"), self.script("1:key=q;"), self.script("x:key=q"), why="<秒>:<動作>")

    def test_script_quotes(self):
        self.deny(f"{ENV} NFVIEW_UI_SCRIPT=1:key=q {PLAYER} test-play", why="單引號")
        self.deny(f'{ENV} NFVIEW_UI_SCRIPT="1:key=q;id" {PLAYER} test-play', f"{ENV} NFVIEW_UI_SCRIPT=1:key=q;id {PLAYER} test-play",
                  f"{ENV} 'NFVIEW_UI_SCRIPT=1:key=q' {PLAYER} test-play", f"{ENV} NFVIEW_UI_SCRIPT='1:key=q'x {PLAYER} test-play",
                  f"{ENV} NFVIEW_UI_SCRIPT='1:key=q';id {PLAYER} test-play", f"{ENV} NFVIEW_UI_LAYOUT='1;id' {PLAYER} test-play",
                  f"{ENV} NFVIEW_UI_SCRIPT='1:key=q\n2:x' {PLAYER} test-play",
                  f"{ENV} NFVIEW_UI_SCRIPT='1:key=q' NFVIEW_UI_SCRIPT='1:key=q' {PLAYER} test-play", why="指令不可以有")
        self.deny(f"sha256sum NFVIEW_UI_SCRIPT='1:key=q' {self.work}/report.md")

    # ---- shell, other commands ----

    def test_shell(self):
        self.deny(*(f"{RUN} test-play 20{x}" for x in ("; id", " | sh", " & id", " && id", " > x", " 2>&1", " < x", " `id`", " $(id)", " $HOME",
                                                       "\nid", "\rid", " {a,b}", " *", " ~", " \\x", " 'x'", ' "x"', " (x)", " !x", " #x")), why="指令不可以有")

    def test_files(self):
        self.allow("sha256sum target/release/omniplay", f"ldd {self.root}/target/release/omniplay", f"sha256sum {self.work}/release/a {self.work}/b")
        (self.work / "link").symlink_to(self.d / "secret")
        self.deny("ldd /usr/bin/true", "sha256sum ../secret", f"sha256sum {self.work}/link", f"sha256sum {self.work}/a /etc/passwd",
                  f"ldd {self.home}/x", f"ldd {self.run_dir}/bin/claude", f"sha256sum {self.root}x", why="主 tree 與 work")
        self.deny("sha256sum ~/.config/claude-oauth/api.token", "sha256sum -c x", "sha256sum --check x", "ldd", "ldd -v x", "ldd =true", "sha256sum  x")

    def test_git_and_gh(self):
        self.allow("git log --oneline -5", "git log -p -- src/ui.rs", "gh issue view 77 --comments", "gh pr view 5 --json title,body")
        self.deny("git log --output=x", "git log -p --ext-diff", "git log /etc", "git log; id", "gh pr view 1 -q env.X", "gh issue view 77 > x",
                  "gh issue view 77 --web", "gh pr view 5 -w", "gh pr view 5 -cw")
        self.deny("git push", "git commit -m x", "git diff", "git add x", "gh pr diff 5", "gh pr merge 5", "gh pr comment 5 --body x",
                  "gh issue comment 77 --body x", "gh release download v1.0.0", "cat x", "rg x", "sudo id", "sh install.sh", "env", "printenv", "")

    def test_comment(self):
        ok = f"python3 tools/issue.py comment 77 --role qa --body-file {self.work}/report.md"
        self.allow(ok)
        self.deny(ok.replace("77", "78"), ok.replace("77", "077"), ok.replace("--role qa", "--role pm"), ok + " --notify pm", ok + " --status done",
                  ok + " --body-file x", ok.replace("report.md", "other.md"), ok.replace("report.md", "../work/report.md"),
                  "python3 tools/issue.py comment 77 --role qa --body-file -", f"python3 tools/issue.py comment 77 --role qa --body-file {self.d}/secret",
                  why="留言只能用")
        self.deny(ok + " <<'EOF'\nx\nEOF", ok.replace("comment 77", "open T"), "python3 tools/issue.py merge 5", ok.replace("comment", "review"),
                  "python3 tools/qa_run.py status", "python3 -c x")
        for value in ("", "0", "x", "７７"):
            with mock.patch.dict(os.environ, {"QA_GUARD_ISSUE": value}):
                self.deny(ok, why="QA_GUARD_ISSUE")

    def test_comment_needs_one_verdict(self):
        ok = f"python3 tools/issue.py comment 77 --role qa --body-file {self.work}/report.md"
        for text in ("沒有判定", "**qa-p：** PASS|FAIL", "**qa-p：** PASS\n**qa-p：** FAIL", "x **qa-p：** PASS"):
            self.report(text)
            self.deny(ok, why="剛好 1 行")
        (self.work / "report.md").unlink()
        (self.work / "report.md").symlink_to(self.d / "secret")
        self.deny(ok)

    # ---- environment of the run ----

    def test_wrong_environment_denies_every_command(self):
        cmds = (f"{RUN} --version", "git log", "sha256sum src", f"python3 tools/issue.py comment 77 --role qa --body-file {self.work}/report.md")
        self.allow(*cmds)
        for k in ("HOME", *g.XDG):
            with mock.patch.dict(os.environ):
                del os.environ[k]
                self.deny(*cmds, why="暫時目錄")
            with mock.patch.dict(os.environ, {k: str(self.d)}):
                self.deny(*cmds, why="暫時目錄")
        for v in ("", "nftest"):
            with mock.patch.dict(os.environ, {"NF_HEADLESS": v}):
                self.deny(*cmds, why="NF_HEADLESS")
        self.assertTrue(self.tool("Bash", cwd=self.d, command="git log"))

    def test_login_cookie_denies_every_command(self):
        (self.home / ".config/omniplay/youtube").mkdir(parents=True)
        (self.home / ".config/omniplay/youtube/cookies").write_text("x", encoding="utf-8")
        self.deny(f"{RUN} yt-play aqz-KE-bpKQ 20", why="cookie")

    # ---- files ----

    def test_read(self):
        (self.work / "environ").symlink_to("/proc/self/environ")
        (self.root / "out").symlink_to(self.d)
        for p in ("src/a.rs", f"{self.root}/src/a.rs", f"{self.work}/a.png", f"{self.work}/release/checks.txt"):
            self.assertIsNone(self.tool("Read", file_path=p), p)
        for p in ("/proc/self/environ", f"{self.work}/environ", "out/secret", "../secret", f"{self.home}/x", f"{self.run_dir}/guard.json",
                  f"{self.work}/../home/x", f"{self.work}x", "~/.config/omniplay/netflix/x", "~/.config/nfplay/x",
                  "~/.config/claude-oauth/api.token", "~/.config/gh/hosts.yml"):
            self.assertTrue(self.tool("Read", file_path=p), p)

    def test_grep_and_glob(self):
        self.assertIsNone(self.tool("Grep", pattern="/x"))
        self.assertIsNone(self.tool("Grep", pattern="x", path=str(self.work)))
        self.assertIsNone(self.tool("Glob", pattern="**/*.png", path=str(self.work)))
        for a in ({"path": "/etc"}, {"path": str(self.run_dir)}, {"path": str(self.home)}, {"path": "/proc/self"}, {"glob": "../*"}):
            self.assertTrue(self.tool("Grep", pattern="x", **a), a)
        for a in ({"pattern": "/etc/*"}, {"pattern": "*", "path": str(self.d)}, {"pattern": "../*", "path": str(self.work)}):
            self.assertTrue(self.tool("Glob", **a), a)

    def test_write(self):
        (self.work / "out").symlink_to(self.d)
        for p in ("report.md", "notes/a.txt"):
            self.assertIsNone(self.tool("Write", file_path=str(self.work / p), content="x"), p)
        for p in (self.root / "docs/qa/T.md", "report.md", self.run_dir / "bin/claude", self.home / ".claude/settings.json", self.run_dir / "guard.json",
                  self.work, f"{self.work}/../home/x", f"{self.work}/../bin/x", self.work / "out/x", self.work / "release/arch/install.sh",
                  self.work / ".claude/settings.json", self.d / "x"):
            self.assertTrue(self.tool("Write", file_path=str(p), content="x"), p)

    def test_write_fake_login(self):
        fake = self.home / ".config/omniplay/fake/netflix"
        files = [str(fake / "cookies.json"), str(fake / "cookies.json.lock")]
        self.assertEqual(files, [str(self.run_dir / p) for p in g.FAKE_LOGIN])

        def denied(path, tool="Write", **args):
            with self.subTest(path, tool=tool, args=args):
                self.assertTrue(self.tool(tool, file_path=str(path), **args))

        for f in files:
            self.assertIsNone(self.tool("Write", file_path=f, content=""), f)
            for args in ({"content": "x"}, {"content": "\n"}, {"content": None}, {"content": []}, {}):
                denied(f, **args)
            for tool in ("Edit", "MultiEdit", "NotebookEdit"):
                denied(f, tool, content="")
        import pwd  # not on Windows
        real = pwd.getpwuid(os.getuid()).pw_dir  # HOME is the one of the run
        for p in (f"{fake}/../netflix/cookies.json", f"{self.work}/../{g.FAKE_LOGIN[0]}", f"{fake}//cookies.json", g.FAKE_LOGIN[0],
                  "~/.config/omniplay/fake/netflix/cookies.json", f"{real}/.config/omniplay/fake/netflix/cookies.json",
                  self.home / ".claude/settings.json", self.home / ".config/omniplay/netflix/cookies.json",
                  self.home / ".config/omniplay/youtube/cookies", fake / "other.json", fake / "cookies.json.x", fake,
                  self.home / ".config/omniplay/fake/disney/cookies.json"):
            denied(p, content="")
        # the base is the run directory of the hook, not the working directory
        self.assertTrue(self.tool("Write", cwd=self.run_dir, file_path=g.FAKE_LOGIN[0], content=""))

    def test_write_fake_login_symlinks(self):
        fake = self.home / ".config/omniplay/fake"
        files = [fake / "netflix/cookies.json", fake / "netflix/cookies.json.lock"]
        other = self.d / "other"
        (other / "netflix").mkdir(parents=True)
        fake.parent.mkdir(parents=True)

        def denied():
            for f in files:
                self.assertTrue(self.tool("Write", file_path=str(f), content=""), f)

        fake.symlink_to(other)
        denied()
        fake.unlink()
        fake.mkdir()
        (fake / "netflix").symlink_to(other / "netflix")
        denied()
        (fake / "netflix").unlink()
        (fake / "netflix").mkdir()
        for f in files:
            f.symlink_to(self.d / "secret")
        denied()
        for f in files:
            f.unlink()
            self.assertIsNone(self.tool("Write", file_path=str(f), content=""), f)

    def test_other_tools(self):
        for name, args in (("Edit", {"file_path": str(self.work / "report.md")}), ("NotebookEdit", {}), ("Monitor", {"command": "git log"})):
            self.assertTrue(self.tool(name, **args), name)
        self.assertIsNone(self.tool("TodoWrite", todos=[]))

    # ---- the hook itself ----

    def hook(self, data, guard="qa_guard.py", *args):
        r = subprocess.run([sys.executable, "-I", os.path.join(HERE, guard), *args], input=data, capture_output=True, env=self.env)
        self.assertEqual(r.returncode, 0, r.stderr)
        return json.loads(r.stdout)["hookSpecificOutput"] if r.stdout.strip() else None

    def data(self, cmd):
        return json.dumps({"tool_name": "Bash", "tool_input": {"command": cmd}, "cwd": str(self.root), "session_id": "x"}).encode()

    def test_decisions(self):
        dirs = (str(self.root), str(self.run_dir))
        self.assertIsNone(self.hook(self.data("git log"), "qa_guard.py", *dirs))
        out = self.hook(self.data(f"ldd {self.d}/secret"), "qa_guard.py", *dirs)
        self.assertEqual(out["permissionDecision"], "deny")
        self.assertNotIn("secret", out["permissionDecisionReason"])

    def test_fails_closed(self):
        dirs = (str(self.root), str(self.run_dir))
        for data in (b"", b"{}", b'{"tool_name": "Read", "tool_input": {}}', b'{"tool_name": "Bash", "tool_input": {"command": "git log"}}'):
            self.assertEqual(self.hook(data, "qa_guard.py", *dirs)["permissionDecision"], "deny", data)
        self.assertEqual(self.hook(self.data("git log"))["permissionDecision"], "deny")  # no directories

    def test_broken_review_guard_denies_every_tool(self):
        """The hook runs from a copy: without review_guard.py, then with one that cannot be imported."""
        copy = self.d / "hooks"
        copy.mkdir()
        shutil.copy(os.path.join(HERE, "qa_guard.py"), copy)
        write = json.dumps({"tool_name": "Write", "tool_input": {"file_path": str(self.work / "a")}, "cwd": str(self.root)}).encode()
        for text in (None, "x = (", "raise RuntimeError", "raise SystemExit(0)"):
            if text:
                (copy / "review_guard.py").write_text(text, encoding="utf-8")
            for data in (self.data("git log"), write):
                with self.subTest(text, data=data):
                    out = self.hook(data, str(copy / "qa_guard.py"), str(self.root), str(self.run_dir))
                    self.assertEqual((out or {}).get("permissionDecision"), "deny")


if __name__ == "__main__":
    unittest.main()
