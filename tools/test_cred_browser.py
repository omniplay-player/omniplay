#!/usr/bin/env python3
"""Tests of tools/cred_browser.py (issue #1049). A fake Chrome (a Python script that answers /json/version on
127.0.0.1) and a fake nflease.py in a temporary directory; no real browser, profile, lease or herdr.

  python3 -I tools/test_cred_browser.py"""
import contextlib
import importlib.util
import io
import json
import os
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parent.parent
spec = importlib.util.spec_from_file_location("cred_browser", ROOT / "tools/cred_browser.py")
cb = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cb)

LEAD = cb.ROLES["lead"]
QA, OTHER = "w9:pQA", "w9:pX"
FAKE_CHROME = f"""#!{sys.executable} -I
import json, os, signal, sys
from http.server import BaseHTTPRequestHandler, HTTPServer
args = dict(a[2:].split("=", 1) for a in sys.argv[1:] if a.startswith("--") and "=" in a)
here = os.path.dirname(os.path.abspath(__file__))
json.dump(sys.argv[1:], open(here + "/args.json", "w"))
mode = open(here + "/mode").read()
if mode == "exit":
    sys.exit(3)
if mode == "window":  # a window that the user closes after a moment
    import time
    while not os.path.exists(here + "/window-closed"):
        time.sleep(0.05)
    sys.exit(0)
if mode == "ignore-term":
    signal.signal(signal.SIGTERM, signal.SIG_IGN)
class H(BaseHTTPRequestHandler):
    def do_GET(self):
        open(here + "/requests", "a").write(self.path + "\\n")
        body = b"{{}}" if mode == "not-chrome" else b'{{"Browser": "Fake/1"}}'
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)
    def log_message(self, *a):
        pass
HTTPServer((args["remote-debugging-address"], int(args["remote-debugging-port"])), H).serve_forever()
"""
FAKE_NFLEASE = """import os, sys
here = os.path.dirname(os.path.abspath(__file__))
open(here + "/lease-args", "w").write(" ".join(sys.argv[1:]))
print(open(here + "/lease").read())
"""


def free_ports(n):
    socks = [socket.socket() for _ in range(n)]
    for s in socks:
        s.bind(("127.0.0.1", 0))
    ports = [s.getsockname()[1] for s in socks]
    for s in socks:
        s.close()
    return ports


@unittest.skipUnless(sys.platform == "linux", "Linux only")
class Base(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.d = Path(tmp.name).resolve()
        self.cache = self.d / ".cache/omniplay"
        for sub in ("nf-web", "yt-test", "appletv-test"):
            (self.cache / sub / "chrome").mkdir(parents=True)
        self.chrome, self.nflease = self.d / "fake_chrome", self.d / "fake_nflease.py"
        self.chrome.write_text(FAKE_CHROME, encoding="utf-8")
        self.chrome.chmod(0o755)
        self.nflease.write_text(FAKE_NFLEASE, encoding="utf-8")
        self.notify = self.d / "fake_notify"
        self.notify.write_text(f"#!{sys.executable} -I\nimport json, sys\njson.dump(sys.argv[1:], open({str(self.d / 'notified')!r}, 'w'))\n",
                               encoding="utf-8")
        self.notify.chmod(0o755)
        self.mode("ok")
        self.lease("holder: none")
        # Other ports than 9336-9339: the real browsers may be open on this machine.
        ports = free_ports(4)
        self.port = dict(zip(cb.SERVICES, ports))
        table = {n: (self.port[n], p, l) for n, (_, p, l) in cb.SERVICES.items()}
        self.told = []
        for p in (mock.patch.object(cb, "SERVICES", table), mock.patch.object(cb, "TERM_WAIT", 2),
                  mock.patch.object(cb, "prompt", lambda pane, text: self.told.append((pane, text))),
                  mock.patch.dict(os.environ, {"NF_CRED_TEST_DIR": str(self.d), "NF_CRED_CHROME": str(self.chrome),
                                               "NF_CRED_NFLEASE": str(self.nflease),
                                               "NF_CRED_NOTIFY": str(self.notify), "HERDR_PANE_ID": QA})):
            p.start()
            self.addCleanup(p.stop)
        os.environ.pop("NF_ROLES_FILE", None)
        self.addCleanup(self.kill_all)

    def kill_all(self):
        for p in Path("/proc").iterdir():
            if p.name.isdigit() and str(self.chrome) in cb.cmdline(p.name):
                with contextlib.suppress(ProcessLookupError):
                    os.kill(int(p.name), signal.SIGKILL)

    def mode(self, m):
        (self.d / "mode").write_text(m)

    def lease(self, text):
        (self.d / "lease").write_text(text)

    def run_(self, *argv, me=QA):
        """(exit code, output) of one command as pane `me`."""
        out = io.StringIO()
        with mock.patch.dict(os.environ, {"HERDR_PANE_ID": me}), contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
            code = cb.main([str(a) for a in argv])
        return code, out.getvalue()

    def open_(self, name="youtube", *more, me=QA):
        code, out = self.run_("open", name, "--task", "T-1", *more, me=me)
        self.assertEqual(code, 0, out)
        return cb.load(self.port[name])

    def refused(self, *argv, text="", me=QA):
        code, out = self.run_(*argv, me=me)
        self.assertEqual(code, 1, out)
        self.assertIn(text, out)

    def edit(self, port, /, **new):
        f = cb.state_dir() / f"{port}.json"
        f.write_text(json.dumps(json.loads(f.read_text()) | new))


class Open(Base):
    def test_open_status_close(self):
        e = self.open_()
        port = self.port["youtube"]
        profile = self.cache / "yt-test/chrome"
        self.assertTrue(cb.answers(port))
        self.assertEqual(json.loads((self.d / "args.json").read_text()), [
            "--headless=new", "--mute-audio", f"--user-data-dir={profile}", f"--remote-debugging-port={port}",
            "--remote-debugging-address=127.0.0.1", "--no-first-run", "--no-default-browser-check", "--disable-extensions",
            "about:blank"])
        self.assertEqual(os.getsid(e["pid"]), e["pid"])  # own session
        self.assertEqual((cb.state_dir() / f"{port}.json").stat().st_mode & 0o777, 0o600)
        self.assertEqual((e["holder"], e["task"], e["expires"] - e["start"]), (QA, "T-1", 3600))
        self.assertEqual(self.told, [(LEAD, f"CRED 開 youtube {port} T-1 {QA}")])
        self.assertIn(f"youtube {port} pid {e['pid']} T-1 {QA}", self.run_("status")[1])
        self.assertEqual(self.run_("close", port)[0], 0)
        self.assertFalse(cb.listeners(port)[0])
        self.assertEqual(cb.profile_pids(profile), [])
        self.assertTrue(profile.is_dir())  # only anon is deleted
        self.assertEqual(self.told[1], (LEAD, f"CRED 關 youtube {port} T-1 {QA}"))
        self.assertIn("沒有開著的瀏覽器", self.run_("status")[1])
        self.assertEqual(set((self.d / "requests").read_text().split()), {"/json/version"})

    def test_port_in_use(self):
        with socket.socket() as s:
            s.bind(("127.0.0.1", self.port["youtube"]))
            s.listen()
            self.refused("open", "youtube", "--task", "T-1", text="已經在用")
            self.assertIn("沒有可用的紀錄", self.run_("status")[1])
        self.assertFalse((self.d / "args.json").exists())
        self.open_()
        self.refused("open", "youtube", "--task", "T-2", text="已經在用（T-1", me=OTHER)

    def test_profile_in_use(self):
        p = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(60)",
                              f"--user-data-dir={self.cache / 'yt-test/chrome'}"])
        self.addCleanup(p.wait)
        self.addCleanup(p.kill)
        self.assertTrue(cb.until(lambda: cb.profile_pids(self.cache / "yt-test/chrome"), 5))
        self.refused("open", "youtube", "--task", "T-1", text="設定檔")
        self.assertFalse((self.d / "args.json").exists())

    def test_arguments(self):
        self.refused("open", "youtube", "--task", "T-1", "--minutes", 121, text="120")
        self.refused("open", "youtube", "--task", "T-1", "--minutes", 0, text="120")
        self.refused("open", "youtube", "--task", "T 1; x", text="TaskID")
        self.refused("open", "youtube", "--task", "T-1", me="", text="HERDR_PANE_ID")
        for argv in (["close", "9222"], ["close", "9223"], ["extend", "9222", "--minutes", "5"], ["open", "disney", "--task", "T-1"]):
            with self.subTest(argv=argv), self.assertRaises(SystemExit), contextlib.redirect_stderr(io.StringIO()):
                cb.main(argv)

    def test_no_profile_yet(self):
        (self.cache / "yt-test/chrome").rmdir()
        self.refused("open", "youtube", "--task", "T-1", text="第 1 次登入由 lead")

    def test_failed_start_leaves_nothing(self):
        for mode in ("exit", "not-chrome"):
            with self.subTest(mode=mode), mock.patch.object(cb, "START_WAIT", 1):
                self.mode(mode)
                self.refused("open", "anon", "--task", "T-1", text="沒有在")
                self.assertFalse(cb.listeners(self.port["anon"])[0])
                self.assertIsNone(cb.load(self.port["anon"]))
                self.assertEqual(list(self.cache.glob("anon-*")), [])
        self.assertEqual(self.told, [])

    def test_open_after_the_browser_ended_by_itself(self):
        old = self.open_("anon")
        os.kill(old["pid"], signal.SIGKILL)
        self.assertTrue(cb.until(lambda: cb.gone(old), 5))
        self.assertIn("程序不在", self.run_("status")[1])
        time.sleep(1.1)  # the directory name has seconds
        new = self.open_("anon")
        self.assertNotEqual(old["profile"], new["profile"])
        self.assertFalse(Path(old["profile"]).parent.exists())


class Play(Base):
    def test_not_the_holder(self):
        line = "since 2026-12-27 10:00:00 expires 2026-12-27 12:00:00"
        for text in ("appletv holder: none", "", "garbage", f"appletv holder: T-1 {OTHER} {line}",
                     f"appletv holder: T-1 {QA} {line} (EXPIRED)", f"appletv holder: T-1 {QA} {line} machine=home state=sent",
                     f"holder: T-1 {QA} {line}", f"appletv holder: none\nappletv trial holder: T-1 {QA} {line}",
                     f"appletv holder: {QA} {OTHER} {line}"):
            with self.subTest(status=text):
                self.lease(text)
                self.refused("open", "appletv", "--play", "--task", "T-1", text="不是有效的持有者")
        self.assertFalse((self.d / "args.json").exists())

    def test_holder(self):
        line = "since 2026-12-27 10:00:00 expires 2026-12-27 12:00:00"
        self.lease(f"appletv holder: T-1 {QA} {line}\nappletv last playback ended 10:00:00")
        self.open_("appletv", "--play")
        self.assertEqual((self.d / "lease-args").read_text(), "status --service appletv")
        self.lease(f"holder: T-1 {QA} {line}")
        self.open_("netflix", "--play")
        self.assertEqual((self.d / "lease-args").read_text(), "status --service netflix")

    def test_lease_only_for_play(self):
        self.open_("youtube", "--play")
        _, out = self.run_("open", "appletv", "--task", "T-1")
        self.assertIn("播放前要先領 `--service appletv` 的租約", out)
        self.assertFalse((self.d / "lease-args").exists())


class Close(Base):
    def test_only_holder_or_lead(self):
        e = self.open_()
        self.refused("close", e["port"], me=OTHER, text="只有持有者")
        self.assertTrue(cb.answers(e["port"]))
        self.assertEqual(self.run_("close", e["port"], me=LEAD)[0], 0)
        self.assertEqual([p for p, _ in self.told[1:]], [LEAD, QA])

    def test_lead_comes_from_the_repo_file(self):
        e = self.open_()
        f = self.d / "roles.json"
        f.write_text(json.dumps({"lead": OTHER}))
        with mock.patch.dict(os.environ, {"NF_ROLES_FILE": str(f)}):
            self.refused("close", e["port"], me=OTHER, text="只有持有者")

    def test_other_cmdline_is_not_killed(self):
        e = self.open_()
        p = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(60)"])
        self.addCleanup(p.wait)
        self.addCleanup(p.kill)
        self.edit(e["port"], pid=p.pid)
        self.refused("close", e["port"], text="不結束它")
        self.assertIsNone(p.poll())
        self.assertTrue(cb.answers(e["port"]))
        self.assertIsNotNone(cb.load(e["port"]))
        os.kill(e["pid"], signal.SIGKILL)  # the browser is gone and its pid belongs to another process: only the record goes
        self.assertEqual(self.run_("close", e["port"])[0], 0)
        self.assertIsNone(p.poll())
        self.assertIsNone(cb.load(e["port"]))

    def test_matches(self):
        e = {"profile": "/c/yt-test/chrome", "port": 9337}
        good = "/opt/google/chrome/chrome --user-data-dir=/c/yt-test/chrome --remote-debugging-port=9337 about:blank"
        for cmd, want in ((good, True), (good.replace(" ", "\0"), True), (good.replace("9337", "93370"), False),
                          (good.replace("/chrome --rem", "/chrome2 --rem"), False), (good + " --type=renderer", False)):
            with self.subTest(cmd=cmd), mock.patch.object(cb.Path, "read_bytes", lambda _: cmd.encode()):
                self.assertEqual(cb.matches(1, e), want)

    def test_kill_after_term(self):
        self.mode("ignore-term")
        e = self.open_()
        self.assertEqual(self.run_("close", e["port"])[0], 0)
        self.assertTrue(cb.gone(e))

    def test_anon_directory(self):
        e = self.open_("anon")
        d = Path(e["profile"]).parent
        self.assertRegex(d.name, r"^anon-\d{8}-\d{6}$")
        self.assertEqual(d.stat().st_mode & 0o777, 0o700)
        self.assertEqual(self.run_("close", e["port"])[0], 0)
        self.assertFalse(d.exists())

    def test_anon_path_check(self):
        outside = self.d / "anon-1"
        (outside / "chrome").mkdir(parents=True)
        self.cache.joinpath("anon-2").symlink_to(outside)
        bad = [outside / "chrome", self.cache / "anon-2/chrome", self.cache / "yt-test/chrome", self.cache / "anon-x/chrome",
               self.cache / "anon-1/../yt-test/chrome", self.cache / "anon-1", f"{self.cache}/anon-1/chrome/chrome"]
        e = self.open_("anon")
        for p in bad:
            with self.subTest(profile=str(p)):
                self.assertFalse(cb.is_anon(p))
                self.edit(e["port"], profile=str(p))
                self.refused("close", e["port"], text="內容不對")
                with self.assertRaises(cb.Refused):
                    cb.forget({"name": "anon", "port": e["port"], "profile": str(p)})
        self.assertTrue((outside / "chrome").is_dir() and (self.cache / "yt-test/chrome").is_dir())
        self.assertTrue(cb.answers(e["port"]))

    def test_bad_records(self):
        e = self.open_()
        for new in ({"pid": 1}, {"pid": "5"}, {"name": "netflix"}, {"port": 9222}, {"profile": "/x/chrome"}, {"holder": "x y"}):
            with self.subTest(new=new):
                self.edit(e["port"], **(e | new))
                self.refused("close", e["port"], text="內容不對")
                self.assertIn("內容不對", self.run_("status")[1])
        self.refused("close", self.port["anon"], text="沒有紀錄")


class Login(Base):
    def test_only_lead(self):
        f = self.d / "roles.json"
        f.write_text(json.dumps({"lead": QA}))
        self.refused("login", "youtube", text="只有 lead")
        with mock.patch.dict(os.environ, {"NF_ROLES_FILE": str(f)}):
            self.refused("login", "youtube", text="只有 lead")
        self.refused("login", "youtube", me="", text="HERDR_PANE_ID")
        self.assertFalse((self.d / "args.json").exists() or (self.d / "notified").exists())

    def test_window_without_cdp(self):
        self.mode("window")
        profile = self.cache / "yt-test/chrome"
        result = []
        t = threading.Thread(target=lambda: result.append(cb.main(["login", "youtube"])))
        out = io.StringIO()
        with mock.patch.dict(os.environ, {"HERDR_PANE_ID": LEAD}), contextlib.redirect_stdout(out):
            t.start()
            try:
                self.assertTrue(cb.until(lambda: "等使用者關閉" in out.getvalue() and (self.d / "args.json").exists(), 20))
                self.assertEqual(result, [])  # waits for the user
                with self.assertRaises(cb.Refused):  # and `open` cannot take the profile meanwhile
                    cb.free_profile("youtube")
                with cb.locked():  # the lock is free: patrol.py is not held up
                    pass
            finally:
                (self.d / "window-closed").touch()
                t.join(20)
        self.assertEqual(result, [0])
        self.assertEqual(json.loads((self.d / "args.json").read_text()), [
            f"--user-data-dir={profile}", "--no-first-run", "--no-default-browser-check", "--disable-extensions",
            "https://www.youtube.com/"])  # no --headless, no --remote-debugging-port
        note = json.loads((self.d / "notified").read_text())
        self.assertEqual(note[:2], ["-a", "Claude Code"])
        self.assertIn("youtube", note[2])
        self.assertIn(f"來源：Claude Code（herdr {LEAD}）", note[3])
        self.assertIsNone(cb.load(self.port["youtube"]))

    def test_refused(self):
        e = self.open_()
        self.refused("login", "youtube", me=LEAD, text="已經有程序")
        self.assertTrue(cb.answers(e["port"]))
        (self.d / "args.json").unlink()
        self.notify.write_text("#!/bin/sh\nexit 1\n")
        self.refused("login", "netflix", me=LEAD, text="notify-send")
        self.assertFalse((self.d / "args.json").exists())
        with self.assertRaises(SystemExit), contextlib.redirect_stderr(io.StringIO()):
            cb.main(["login", "anon"])


class Time(Base):
    def test_extend(self):
        e = self.open_()
        self.refused("extend", e["port"], "--minutes", 5, me=LEAD, text="只有持有者")
        self.assertEqual(self.run_("extend", e["port"], "--minutes", 120)[0], 0)
        self.assertEqual(cb.load(e["port"])["expires"], e["start"] + 180 * 60)
        self.refused("extend", e["port"], "--minutes", 61, text="240")
        self.refused("extend", e["port"], "--minutes", 0, text="大於 0")
        self.assertEqual(self.run_("extend", e["port"], "--minutes", 60)[0], 0)

    def test_close_expired(self):
        e = self.open_()
        for now in (e["start"], e["expires"] + 1, e["expires"] + 30 * 60 - 1):
            with self.assertRaises(cb.Refused):
                cb.close_expired(e["port"], now)
        self.assertTrue(cb.answers(e["port"]))
        cb.close_expired(e["port"], e["expires"] + 30 * 60)
        self.assertTrue(cb.gone(e))
        self.assertEqual([p for p, _ in self.told[1:]], [LEAD, QA])
        self.assertIn("patrol", self.told[1][1])


class Limits(Base):
    def test_replacements_need_the_test_directory(self):
        with mock.patch.dict(os.environ):
            del os.environ["NF_CRED_TEST_DIR"]
            self.assertEqual(cb.replaced("NF_CRED_CHROME", "real"), "real")
        with mock.patch.dict(os.environ):
            del os.environ["NF_CRED_CHROME"]
            with self.assertRaises(cb.Refused):
                cb.replaced("NF_CRED_CHROME", "real")

    def test_test_directory_is_not_the_real_one(self):
        home, link = self.d / "home", self.d / "link"
        (home / ".cache/omniplay/yt-test/chrome").mkdir(parents=True)
        (link / ".cache/omniplay").mkdir(parents=True)
        (link / ".cache/omniplay/yt-test").symlink_to(home / ".cache/omniplay/yt-test")
        with mock.patch.object(cb, "real_home", lambda: home):
            for d in (home, link):
                with self.subTest(d=d.name), mock.patch.dict(os.environ, {"NF_CRED_TEST_DIR": str(d)}), self.assertRaises(cb.Refused):
                    cb.test_dir()

    def test_real_table(self):
        s = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(s)
        self.assertEqual({n: (p, l) for n, (p, _, l) in s.SERVICES.items()},
                         {"netflix": (9336, "netflix"), "youtube": (9337, None), "anon": (9338, None), "appletv": (9339, "appletv")})


if __name__ == "__main__":
    unittest.main(verbosity=1)
