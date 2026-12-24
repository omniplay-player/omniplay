#!/usr/bin/env python3
"""Tests of release.py (REQ-CLI-013, 056, 066; TD-ONEBIN-RMSHELL; DEF-RELEASE-RANGE) in a temporary root.
Run: python3 -I -B tools/test_release.py
Never touches ~/.local: OMNIPLAY_RELEASE_ROOT and XDG_DATA_HOME point every install, link and
desktop entry into a temporary directory.
Releases are made on Linux only: the tests of the release steps are skipped on Windows."""
import contextlib
import hashlib
import importlib
import io
import os
import shutil
import subprocess
import sys
import tarfile
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
REPO = HERE.parent
sys.path.insert(0, str(HERE))
LINUX_ONLY = unittest.skipIf(sys.platform == "win32", "releases are made on Linux only (symlinks, sh)")
# The fake omniplay records its arguments and exits with $FAKE_EXIT (default 0).
FAKE = '#!/bin/sh\necho "$0 $*" >> "$FAKE_LOG"\necho "fake stderr line" >&2\nexit "${FAKE_EXIT:-0}"\n'
# A 0.4.0 compatibility shell as release.py wrote it (first 2 lines verbatim).
SHELL_040 = ('#!/bin/sh\n# Compatibility shell for omniplay (REQ-CLI-053), installed by tools/release.py.\n'
             'echo "{n} 已改名，改用 omniplay（相容外殼，0.5.0 移除）" >&2\nexec {exe} "$@"\n')


def load(root, var="OMNIPLAY_RELEASE_ROOT"):
    for v in ("OMNIPLAY_RELEASE_ROOT", "NFPLAY_RELEASE_ROOT"):
        os.environ.pop(v, None)
    os.environ[var] = str(root)
    import release
    return importlib.reload(release)


def build(dir, names):
    dir.mkdir(parents=True, exist_ok=True)
    for n in names:
        (dir / n).write_text(FAKE)
        (dir / n).chmod(0o755)
    return dir


def quiet(fn, *a):
    """Run fn(*a) with stdout captured; return (result, stdout text)."""
    with contextlib.redirect_stdout(io.StringIO()) as out:
        res = fn(*a)
    return res, out.getvalue()


class Install(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.t = Path(self.tmp.name)
        self.root = self.t / "root"
        self.r = load(self.root)
        self.log = self.t / "calls.log"
        self.env = {**os.environ, "FAKE_LOG": str(self.log)}

    def tearDown(self):
        self.tmp.cleanup()

    def run_bin(self, name, *args, **env):
        return subprocess.run([str(self.root / "bin" / name), *args], capture_output=True, text=True,
                              env={**self.env, **env})

    def calls(self):
        return self.log.read_text().splitlines() if self.log.exists() else []

    def test_paths_stay_in_root(self):
        self.assertEqual(self.r.INSTALL, self.root)
        self.assertEqual(self.r.OLD_INSTALL, self.root)
        self.assertEqual(self.r.LINKS, self.root / "bin")

    def test_old_env_name(self):
        r = load(self.t / "old", "NFPLAY_RELEASE_ROOT")
        self.assertEqual((r.INSTALL, r.LINKS), (self.t / "old", self.t / "old/bin"))

    def test_default_paths(self):
        for v in ("OMNIPLAY_RELEASE_ROOT", "NFPLAY_RELEASE_ROOT"):
            os.environ.pop(v, None)
        import release
        r = importlib.reload(release)
        home = Path.home()
        self.assertEqual((r.INSTALL, r.OLD_INSTALL, r.LINKS),
                         (home / ".local/opt/omniplay", home / ".local/opt/nfplay", home / ".local/bin"))
        load(self.root)  # back to the temporary root

    @LINUX_ONLY
    def test_rc_layout(self):
        b = build(self.t / "b1", ["omniplay", "nfpoc"])
        dest = self.r.install("v0.5.0-rc.1", b)
        self.assertEqual(dest, self.root / "v0.5.0-rc.1")
        self.assertEqual(sorted(os.listdir(dest)), ["omniplay"])
        self.assertEqual(quiet(self.r.link, dest, "-rc"), (["omniplay-rc"], ""))
        bindir = self.root / "bin"
        self.assertEqual(sorted(os.listdir(bindir)), ["omniplay-rc"])
        self.assertEqual(os.readlink(bindir / "omniplay-rc"), str(dest / "omniplay"))
        self.assertEqual(list(self.root.rglob("nfpoc")), [])
        with tarfile.open(self.r.tarball("v0.5.0-rc.1", dest)) as t:
            self.assertEqual(t.getnames(), ["omniplay"])

    @LINUX_ONLY
    def test_next_rc_keeps_old_install(self):
        d1 = self.r.install("v0.5.0-rc.1", build(self.t / "b1", ["omniplay"]))
        self.r.link(d1, "-rc")
        before = (d1 / "omniplay").read_text()
        d2 = self.r.install("v0.5.0-rc.2", build(self.t / "b2", ["omniplay"]))
        self.r.link(d2, "-rc")
        self.assertEqual(os.readlink(self.root / "bin/omniplay-rc"), str(d2 / "omniplay"))
        self.assertEqual((d1 / "omniplay").read_text(), before)

    @LINUX_ONLY
    def test_final_links(self):
        dest = self.r.install("v0.5.0-rc.1", build(self.t / "b1", ["omniplay"]))
        self.r.link(dest, "-rc")
        self.assertEqual(self.r.rc_dir("v0.5.0-rc.1"), dest)
        self.assertEqual(self.r.link(dest, ""), ["omniplay"])
        bindir = self.root / "bin"
        self.assertEqual(sorted(os.listdir(bindir)), ["omniplay", "omniplay-rc"])
        self.assertEqual(os.readlink(bindir / "omniplay"), str(dest / "omniplay"))
        r = self.run_bin("omniplay", "login", "netflix")
        self.assertEqual(r.returncode, 0)
        self.assertEqual(self.calls(), [f"{self.root}/bin/omniplay login netflix"])

    def test_no_omniplay_refused(self):
        """A v0.3.x build (nfview, nfplay; no omniplay) is no longer installed."""
        b = build(self.t / "b03", ["nfview", "nfplay", "nfpoc"])
        with self.assertRaises(SystemExit), contextlib.redirect_stdout(io.StringIO()) as out:
            self.r.install("v0.3.2-rc.1", b)
        self.assertIn("RELEASE FAIL", out.getvalue())
        self.assertFalse((self.root / "v0.3.2-rc.1").exists())

    def put_040(self):
        """Lay out the bin dir as 0.4.0 left it: omniplay links plus the 4 shells."""
        d = self.r.install("v0.4.0-rc.1", build(self.t / "b04", ["omniplay"]))
        bindir = self.root / "bin"
        bindir.mkdir(parents=True, exist_ok=True)
        for sfx in ("-rc", ""):
            (bindir / f"omniplay{sfx}").symlink_to(d / "omniplay")
            for n in ("nfview", "nfplay"):
                (bindir / f"{n}{sfx}").write_text(SHELL_040.format(n=f"{n}{sfx}", exe=bindir / f"omniplay{sfx}"))
                (bindir / f"{n}{sfx}").chmod(0o755)
        return bindir

    @LINUX_ONLY
    def test_shells_removed_rc_then_final(self):
        """TD-ONEBIN-RMSHELL AC 1: installing 0.5.0 over 0.4.0 removes the 4 shells."""
        bindir = self.put_040()
        self.assertEqual(len(os.listdir(bindir)), 6)
        dest = self.r.install("v0.5.0-rc.1", build(self.t / "b1", ["omniplay"]))
        _, out = quiet(self.r.link, dest, "-rc")
        self.assertEqual(out, "  removed old shells: nfview nfview-rc nfplay nfplay-rc\n")
        self.assertEqual(sorted(os.listdir(bindir)), ["omniplay", "omniplay-rc"])
        self.assertEqual(os.readlink(bindir / "omniplay-rc"), str(dest / "omniplay"))
        self.assertEqual(os.readlink(bindir / "omniplay"), str(self.root / "v0.4.0-rc.1/omniplay"))
        _, out = quiet(self.r.link, self.r.rc_dir("v0.5.0-rc.1"), "")
        self.assertEqual(out, "")
        self.assertEqual(sorted(os.listdir(bindir)), ["omniplay", "omniplay-rc"])
        self.assertEqual(os.readlink(bindir / "omniplay"), str(dest / "omniplay"))
        self.assertTrue((self.root / "v0.4.0-rc.1/omniplay").is_file(), "old install kept")

    @LINUX_ONLY
    def test_old_links_removed(self):
        """nfview-rc, nfplay-rc as symlinks into the old install (v0.3.x): links removed, targets kept."""
        old = build(self.r.OLD_INSTALL / "v0.3.1-rc.1", ["nfview", "nfplay"])
        bindir = self.root / "bin"
        bindir.mkdir(parents=True)
        for n in ("nfview", "nfplay"):
            (bindir / f"{n}-rc").symlink_to(old / n)
        (bindir / "nfview").symlink_to(self.t / "gone/nfview")  # dangling link outside the old root
        dest = self.r.install("v0.5.0-rc.1", build(self.t / "b1", ["omniplay"]))
        _, out = quiet(self.r.link, dest, "-rc")
        self.assertEqual(sorted(os.listdir(bindir)), ["nfview", "omniplay-rc"])
        self.assertIn(f"WARN {bindir / 'nfview'} is not a compatibility shell", out)
        self.assertIn("removed old shells: nfview-rc nfplay-rc", out)
        for n in ("nfview", "nfplay"):
            self.assertEqual((old / n).read_text(), FAKE)

    @LINUX_ONLY
    def test_foreign_files_kept(self):
        """TD-ONEBIN-RMSHELL AC 2: same name, not written by release.py: kept, 1 warning line each."""
        bindir = self.put_040()
        mine = "#!/bin/sh\n# my own nfplay\nexec true\n"
        (bindir / "nfplay").write_text(mine)
        (bindir / "nfview-rc").unlink()
        (bindir / "nfview-rc").mkdir()
        dest = self.r.install("v0.5.0-rc.1", build(self.t / "b1", ["omniplay"]))
        _, out = quiet(self.r.link, dest, "-rc")
        warns = [l for l in out.splitlines() if "WARN" in l]
        self.assertEqual(len(warns), 2)
        self.assertIn(str(bindir / "nfview-rc"), warns[0])
        self.assertIn(str(bindir / "nfplay"), warns[1])
        self.assertIn("removed old shells: nfview nfplay-rc", out)
        self.assertEqual(sorted(os.listdir(bindir)), ["nfplay", "nfview-rc", "omniplay", "omniplay-rc"])
        self.assertEqual((bindir / "nfplay").read_text(), mine)


def tree(d):
    """{relative path: sha256} of every file and link under d."""
    return {str(p.relative_to(d)): hashlib.sha256(p.read_bytes()).hexdigest() if p.is_file() else "link"
            for p in sorted(d.rglob("*")) if p.is_file() or p.is_symlink()}


class Desktop(unittest.TestCase):
    """REQ-CLI-066 (2): the desktop entry and the 6 icons, installed twice from the repo files."""
    ICONS = [f"icons/hicolor/{n}x{n}/apps/omniplay.png" for n in (16, 32, 48, 64, 128, 256)]

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.t = Path(self.tmp.name)
        self.root = self.t / "root"
        self.data = self.t / "data"
        os.environ["XDG_DATA_HOME"] = str(self.data)
        self.r = load(self.root)
        self.calls = []

    def tearDown(self):
        os.environ.pop("XDG_DATA_HOME", None)
        self.tmp.cleanup()

    def read(self, rel):
        return (REPO / rel).read_bytes()

    def install(self, which=lambda _: None):
        with mock.patch.object(self.r.shutil, "which", which):
            return quiet(self.r.install_desktop, self.read)

    @LINUX_ONLY
    def test_seven_files_twice(self):
        (self.data / "applications").mkdir(parents=True)
        (self.data / "applications/other.desktop").write_text("keep")
        files, out = self.install()
        self.assertEqual(len(files), 7)
        self.assertEqual(out, f"  desktop entry: 7 files in {self.data}\n")
        first = tree(self.t)
        self.assertEqual(sorted(first), sorted(["data/applications/omniplay.desktop", "data/applications/other.desktop"]
                                               + [f"data/{i}" for i in self.ICONS]))
        self.assertEqual((self.data / "applications/other.desktop").read_text(), "keep")
        for n, rel in zip((16, 32, 48, 64, 128, 256), self.ICONS):
            self.assertEqual((self.data / rel).read_bytes(), self.read(f"assets/icons/omniplay-{n}.png"))
        entry = (self.data / "applications/omniplay.desktop").read_text()
        self.assertIn(f"\nExec={self.root}/bin/omniplay\n", entry)
        self.assertEqual(entry.replace(f"Exec={self.root}/bin/omniplay", "Exec=omniplay"), self.read("assets/omniplay.desktop").decode())
        self.install()
        self.assertEqual(tree(self.t), first)

    @unittest.skipUnless(shutil.which("desktop-file-validate"), "desktop-file-validate missing")
    def test_installed_entry_valid(self):
        self.install()
        r = subprocess.run(["desktop-file-validate", str(self.data / "applications/omniplay.desktop")], capture_output=True, text=True)
        self.assertEqual((r.returncode, r.stdout + r.stderr), (0, ""))

    def test_entry_fields(self):
        """REQ-CLI-066 fields; Name and Comment name no service."""
        lines = self.read("assets/omniplay.desktop").decode().splitlines()
        for want in ("Type=Application", "Name=omniplay", "Icon=omniplay", "Terminal=false",
                     "StartupWMClass=omniplay", "Categories=AudioVideo;Video;Player;"):
            self.assertIn(want, lines)
        for l in lines:
            if l.startswith(("Name", "Comment")):
                for svc in ("netflix", "disney", "youtube"):
                    self.assertNotIn(svc, l.lower())

    @LINUX_ONLY
    def test_cache_tools_run_when_present(self):
        def which(tool):
            return f"/fake/{tool}"
        with mock.patch.object(self.r.subprocess, "run", lambda a: self.calls.append(a) or subprocess.CompletedProcess(a, 0)):
            self.install(which)
        self.assertEqual(self.calls, [["/fake/gtk-update-icon-cache", "-q", "-t", "-f", str(self.data / "icons/hicolor")],
                                      ["/fake/update-desktop-database", "-q", str(self.data / "applications")]])

    @LINUX_ONLY
    def test_cache_tool_failure_is_warning(self):
        with mock.patch.object(self.r.subprocess, "run", lambda a: subprocess.CompletedProcess(a, 1)):
            files, out = self.install(lambda tool: f"/fake/{tool}")
        self.assertEqual(len(files), 7)
        self.assertIn("WARN gtk-update-icon-cache failed", out)

    def test_build_without_entry_skipped(self):
        def missing(rel):
            raise FileNotFoundError(rel)
        files, out = quiet(self.r.install_desktop, missing)
        self.assertEqual((files, out), ([], "  desktop entry: none in this build; skipped\n"))
        self.assertFalse(self.data.exists())

    def test_data_home_default(self):
        os.environ.pop("XDG_DATA_HOME")
        self.assertEqual(self.r.data_home(), self.root / "share")

    @LINUX_ONLY
    def test_exec_quoting(self):
        self.assertEqual(self.r.desktop_exec(Path("/a b/omniplay")), '"/a b/omniplay"')
        with self.assertRaises(SystemExit), contextlib.redirect_stdout(io.StringIO()):
            self.r.desktop_exec(Path("/a$b/omniplay"))


class PlanTasks(unittest.TestCase):
    """Lead decision 109: promote reads the task list of the version table in next.md."""

    def test_row_of_the_version(self):
        with tempfile.TemporaryDirectory() as d:
            r = load(Path(d) / "root")
            r.PLAN = Path(d) / "next.md"
            r.PLAN.write_text(
                "| 版本 | 切線 | 任務 | 狀態 |\n|---|---|---|---|\n"
                "| 0.3.1 | `hotfix/v0.3.1` | G6-SEEK-FIX2 TD-PSS-VULKAN | 正式版 |\n"
                "| 0.4.0 | `release/v0.4.0` @ `526e24b` | D1-HLS UX-BAR | 已切線 |\n", encoding="utf-8")
            self.assertEqual(r.plan_tasks("0.4.0"), ["D1-HLS", "UX-BAR"])
            self.assertEqual(r.plan_tasks("0.3.1"), ["G6-SEEK-FIX2", "TD-PSS-VULKAN"])
            self.assertIsNone(r.plan_tasks("0.5.0"), "no row: promote uses the rc report")
            r.PLAN = Path(d) / "missing.md"
            self.assertIsNone(r.plan_tasks("0.4.0"))


GIT_ENV = {"GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@example.invalid", "GIT_COMMITTER_NAME": "t",
           "GIT_COMMITTER_EMAIL": "t@example.invalid", "GIT_CONFIG_NOSYSTEM": "1"}
# Fake cargo: `build` writes target/release/omniplay; every call is recorded.
CARGO = ('#!/bin/sh\necho "cargo $*" >> "$CARGO_LOG"\n'
         'echo "   Compiling omniplay v0.5.0 ($PWD)"\necho "$HOME/.cargo/registry: fake warning" >&2\n'
         'echo "keep ${HOME}x/sibling"\n'
         'if [ "$1" = build ]; then mkdir -p target/release && printf "#!/bin/sh\\n" > target/release/omniplay '
         '&& chmod 755 target/release/omniplay; fi\n')


class Repo(unittest.TestCase):
    """A temporary repo with a copy of release.py, a local bare origin, fake cargo and gh and a
    temporary HOME. No network, nothing outside the temporary directory."""
    WORKFLOW = "# uploads omniplay-arch\n"

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.t = Path(self.tmp.name)
        self.home = self.t / "home"
        self.repo = self.home / "src/netflix-linux-poc"
        (self.repo / "tools").mkdir(parents=True)
        shutil.copy2(HERE / "release.py", self.repo / "tools/release.py")
        fakebin = self.t / "fakebin"
        fakebin.mkdir()
        (fakebin / "cargo").write_text(CARGO)
        (fakebin / "cargo").chmod(0o755)
        (fakebin / "gh").write_text(FAKE_RC_GH)
        (fakebin / "gh").chmod(0o755)
        self.cargo_log = self.t / "cargo.log"
        self.gh_log = self.t / "gh.log"
        self.root = self.home / "opt"
        self.env = {**os.environ, **GIT_ENV, "HOME": str(self.home), "XDG_DATA_HOME": str(self.home / "share"),
                    "OMNIPLAY_RELEASE_ROOT": str(self.root), "RELEASE_PUBLISH": "0",
                    "CARGO_LOG": str(self.cargo_log), "PATH": f"{fakebin}{os.pathsep}{os.environ['PATH']}",
                    "GH_LOG": str(self.gh_log), "GH_CI": "pass", "GH_BIN": "ok", "GH_SHA": ""}
        self.env.pop("NFPLAY_RELEASE_ROOT", None)
        self.git("init", "-q", "-b", "main")
        self.git("init", "-q", "--bare", str(self.t / "origin.git"))
        self.git("remote", "add", "origin", str(self.t / "origin.git"))
        (self.repo / ".github/workflows").mkdir(parents=True)
        (self.repo / ".github/workflows/build.yml").write_text(self.WORKFLOW)
        self.git("add", ".github")
        self.commit("start")
        self.merge("OLD-A")
        self.git("tag", "-a", "v0.4.0", "-m", "v0.4.0")
        self.merge("NEW-B")
        self.merge("NEW-C")

    def tearDown(self):
        self.tmp.cleanup()

    def git(self, *a):
        return subprocess.run(["git", *a], cwd=self.repo, env=self.env, check=True,
                              capture_output=True, text=True).stdout.strip()

    def commit(self, msg):
        self.git("commit", "-q", "--allow-empty", "-m", msg)

    def merge(self, task):
        self.git("switch", "-q", "-c", task)
        self.commit(f"{task}: work")
        self.git("switch", "-q", "main")
        self.git("merge", "-q", "--no-ff", "-m", f"Merge branch '{task}'", task)

    def push_line(self):
        """Cut release/v0.5.0 at main and put it on origin, as after the first rc run."""
        self.git("branch", "release/v0.5.0", "main")
        self.git("push", "-q", "origin", "release/v0.5.0")

    def release(self, *a):
        if sys.platform != "win32":  # never the real cargo or gh
            for tool in ("cargo", "gh"):
                self.assertEqual(Path(shutil.which(tool, path=self.env["PATH"])), self.t / "fakebin" / tool)
        return subprocess.run([sys.executable, "-I", "tools/release.py", *a], cwd=self.repo, env=self.env,
                              capture_output=True, text=True)

    def rc_leftovers(self):
        return {"tag": self.git("tag", "-l", "v0.5.0-rc.*"), "install": self.root.exists(),
                "report": (self.repo / "docs/releases/v0.5.0-rc.1.md").exists(),
                "log": (self.repo / "docs/releases/v0.5.0-rc.1.log").exists(),
                "cargo": self.cargo_log.exists()}


class Range(Repo):
    """DEF-RELEASE-RANGE: rc with the CI artifact of the fake gh. No push, no GitHub Release."""

    @LINUX_ONLY
    def test_stale_base_stops_before_build(self):
        """AC 1: base from another history (a stale local tag) -> rc stops before build; nothing left."""
        self.git("branch", "release/v0.5.0", "main")
        self.git("switch", "-q", "--orphan", "old-history")
        self.commit("old root")
        self.git("tag", "-f", "-a", "v0.4.0", "-m", "v0.4.0")   # stale tag, like before decision 116 addendum 9
        self.git("switch", "-q", "main")
        r = self.release("rc", "0.5.0")
        self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
        self.assertEqual(r.stdout.splitlines()[-1],
                         "RELEASE FAIL base v0.4.0 shares no history with "
                         f"{self.git('rev-parse', 'release/v0.5.0')}: local tags may be stale; "
                         "run git fetch --force --tags origin")
        self.assertEqual(self.rc_leftovers(), {"tag": "", "install": False, "report": False, "log": False, "cargo": False})
        for cmd in (["status"], ["cut", "0.6.0"]):
            r = self.release(*cmd)
            self.assertEqual(r.returncode, 1, cmd)
            self.assertIn("RELEASE FAIL base v0.4.0 shares no history with", r.stdout)
        self.assertEqual(self.git("branch", "-l", "release/v0.6.0"), "", "cut stops before the branch")

    @LINUX_ONLY
    def test_tasks_only_in_range_and_tilde_paths(self):
        """AC 1: base is an ancestor -> only the tasks after it; paths under HOME are written as ~/."""
        self.push_line()
        self.merge("NEXT-D")                                     # main after the cut: not in 0.5.0
        r = self.release("rc", "0.5.0")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        report = (self.repo / "docs/releases/v0.5.0-rc.1.md").read_text(encoding="utf-8")
        self.assertIn("\n- 任務（合併紀錄，相對 v0.4.0）：NEW-B NEW-C\n- 時間：", report)
        self.assertNotIn("合併紀錄（", report, "no next.md row: no reference lines")
        self.assertIn("\n- 安裝：`~/opt/v0.5.0-rc.1`，`~/opt/bin/omniplay-rc` 指向這版\n", report)
        self.assertIn("  tasks: NEW-B NEW-C  (qa: test with ~/opt/bin/omniplay-rc,", r.stdout)
        self.assertIn("installed ~/opt/v0.5.0-rc.1; report ~/src/netflix-linux-poc/docs/releases/v0.5.0-rc.1.md", r.stdout)
        for text in (report, r.stdout, r.stderr):
            self.assertNotIn(str(self.home), text)
        self.assertEqual(self.git("tag", "-l", "v0.5.0-rc.*"), "v0.5.0-rc.1")
        self.assertTrue((self.root / "v0.5.0-rc.1/omniplay").is_file())
        r = self.release("status")
        self.assertEqual(r.returncode, 0, r.stdout)
        self.assertIn("open line (main since v0.4.0): NEW-B NEW-C NEXT-D", r.stdout)

    def plan_row(self, tasks):
        (self.repo / "docs/releases").mkdir(parents=True, exist_ok=True)
        (self.repo / "docs/releases/next.md").write_text(
            "| 版本 | 切線 | 任務 | 狀態 |\n|---|---|---|---|\n"
            f"| 0.5.0 | `release/v0.5.0` | {tasks} | 已切線 |\n", encoding="utf-8")

    @LINUX_ONLY
    def test_tasks_from_next_md_row(self):
        """DEF-RELEASE-TASKMAP: a next.md row is the task line; merge log and differences for reference."""
        self.merge("NEW-B-redo")
        self.push_line()
        self.plan_row("NEW-B NEW-C PLAN-ONLY")
        r = self.release("rc", "0.5.0")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        report = (self.repo / "docs/releases/v0.5.0-rc.1.md").read_text(encoding="utf-8")
        self.assertIn("\n- 任務（next.md）：NEW-B NEW-C PLAN-ONLY\n"
                      "- 合併紀錄（相對 v0.4.0，只供參考）：NEW-B NEW-C NEW-B-redo\n"
                      "- 只在 next.md：PLAN-ONLY\n"
                      "- 只在合併紀錄：NEW-B-redo\n- 時間：", report)
        self.assertIn("  tasks: NEW-B NEW-C PLAN-ONLY  (qa:", r.stdout)

    @LINUX_ONLY
    def test_build_failure_without_handoff_dir(self):
        """The triage file is written also when the tree has no handoff/ yet."""
        (self.t / "fakebin/cargo").write_text("#!/bin/sh\nexit 1\n")
        self.env["GH_BIN"] = "broken"
        self.push_line()
        r = self.release("rc", "0.5.0", "--local-build")
        self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
        self.assertIn("RELEASE FAIL build/test failed", r.stdout)
        self.assertTrue((self.repo / "handoff/RELEASE-fail-v0.5.0-rc.1-triage.md").is_file())

    def test_task_report_without_base(self):
        r = load(self.t / "root")
        r.PLAN = self.t / "missing.md"
        with mock.patch.object(r, "tasks_in", return_value=[]) as m:
            self.assertEqual(r.task_report("0.5.0", "HEAD", None), ([], ["任務（合併紀錄，相對 開始）：-"]))
        m.assert_called_once_with("HEAD", None)

    @LINUX_ONLY
    def test_log_paths_written_as_tilde(self):
        """DEF-RELEASE-TASKMAP (B): build output with HOME paths (line start and mid-line) -> ~/ in the log."""
        self.env["GH_BIN"] = "broken"
        self.push_line()
        r = self.release("rc", "0.5.0", "--local-build")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        log = (self.repo / "docs/releases/v0.5.0-rc.1.log").read_text(encoding="utf-8")
        wt = "~/src/wt/release-v0.5.0/netflix-linux-poc"
        self.assertIn(f"   Compiling omniplay v0.5.0 ({wt})\n", log)
        self.assertIn("~/.cargo/registry: fake warning\n", log)
        self.assertIn(f"keep {self.home}x/sibling\n", log, "a sibling of HOME is not HOME")
        self.assertNotIn(str(self.home) + "/", log)

    @LINUX_ONLY
    def test_base_with_picks_is_valid(self):
        """A final with picks (or a hotfix final) is not an ancestor of main but shares its history."""
        self.git("switch", "-q", "-c", "release/v0.4.0", "v0.4.0")
        self.commit("pick of a fix")
        self.git("tag", "-f", "-a", "v0.4.0", "-m", "v0.4.0")
        self.git("switch", "-q", "main")
        self.push_line()
        r = self.release("rc", "0.5.0")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("  tasks: NEW-B NEW-C  (qa:", r.stdout)


class RcCi(Repo):
    """TD-CI-RELEASE-LINUX: rc tags only a commit that passed CI and does not wait for CI."""
    TRIAGE = "handoff/RELEASE-fail-v0.5.0-rc.1-triage.md"

    def setUp(self):
        super().setUp()
        self.env["RELEASE_PUBLISH"] = "1"   # origin is the local bare repo, gh is fake

    def head(self):
        return self.git("rev-parse", "release/v0.5.0")

    def remote(self):
        return self.git("ls-remote", "origin", "refs/heads/release/v0.5.0").split()[:1]

    def gh_calls(self):
        return self.gh_log.read_text() if self.gh_log.exists() else ""

    def report(self):
        return (self.repo / "docs/releases/v0.5.0-rc.1.md").read_text(encoding="utf-8")

    def assert_no_rc(self, triage=False):
        self.assertEqual(self.rc_leftovers(), {"tag": "", "install": False, "report": False, "log": False, "cargo": False})
        self.assertEqual((self.repo / self.TRIAGE).exists(), triage)
        self.assertNotIn("release create", self.gh_calls())

    def assert_wait(self, r):
        self.assertEqual(r.returncode, 2, r.stdout + r.stderr)
        self.assertIn(f"CI 在 {self.head()[:9]} 上執行，通過後再執行 rc\n", r.stdout)
        self.assert_no_rc()

    @LINUX_ONLY
    def test_not_pushed(self):
        self.git("branch", "release/v0.5.0", "main")
        self.assert_wait(self.release("rc", "0.5.0"))
        self.assertEqual(self.remote(), [self.head()])
        self.assertEqual(self.gh_calls(), "")

    @LINUX_ONLY
    def test_not_pushed_publish_off(self):
        self.env["RELEASE_PUBLISH"] = "0"
        self.git("branch", "release/v0.5.0", "main")
        self.assert_wait(self.release("rc", "0.5.0"))
        self.assertEqual(self.remote(), [])

    @LINUX_ONLY
    def test_ci_running_or_not_started(self):
        self.push_line()
        for ci, hint in (("running", "gh run watch 7"), ("none", "gh workflow run build.yml --ref release/v0.5.0")):
            with self.subTest(ci=ci):
                self.env["GH_CI"] = ci
                r = self.release("rc", "0.5.0")
                self.assert_wait(r)
                self.assertIn(hint, r.stdout)

    @LINUX_ONLY
    def test_ci_failed(self):
        self.push_line()
        self.env["GH_CI"] = "fail"
        r = self.release("rc", "0.5.0")
        self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
        self.assertIn("RELEASE FAIL CI failed", r.stdout)
        self.assertIn("(windows=failure)", r.stdout)
        self.assert_no_rc(triage=True)
        self.assertIn("**CI：** https://ci.example.invalid/runs/7（windows=failure）",
                      (self.repo / self.TRIAGE).read_text(encoding="utf-8"))

    @LINUX_ONLY
    def test_ci_passed(self):
        self.push_line()
        r = self.release("rc", "0.5.0")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("RELEASE RC v0.5.0-rc.1", r.stdout)
        self.assertEqual(self.git("rev-parse", "v0.5.0-rc.1^{commit}"), self.head())
        self.assertIn("v0.5.0-rc.1", self.git("ls-remote", "--tags", "origin"))
        self.assertIn("\n- build／test：PASS，CI（https://ci.example.invalid/runs/7）\n", self.report())
        self.assertIn(self.head()[:8], (self.root / "v0.5.0-rc.1/omniplay").read_text())
        self.assertFalse(self.cargo_log.exists(), "no local build or test")
        self.assertFalse((self.repo / self.TRIAGE).exists())
        self.assertIn("run download 7 -n omniplay-arch", self.gh_calls())
        self.assertIn("release create v0.5.0-rc.1", self.gh_calls())

    @LINUX_ONLY
    def test_other_commit_stops(self):
        self.push_line()
        self.env["GH_SHA"] = "f" * 8
        for args in (["rc", "0.5.0"], ["rc", "0.5.0", "--local-build"]):
            with self.subTest(args=args):
                r = self.release(*args)
                self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
                self.assertIn("RELEASE FAIL CI binary is not commit", r.stdout)
                self.assert_no_rc()

    @LINUX_ONLY
    def test_binary_does_not_run_then_local_build(self):
        self.push_line()
        self.env["GH_BIN"] = "broken"
        r = self.release("rc", "0.5.0")
        self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
        self.assertIn("libfake.so: cannot open", r.stdout)
        self.assertIn("rc 0.5.0 --local-build", r.stdout)
        self.assert_no_rc()
        r = self.release("rc", "0.5.0", "--local-build")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("cargo build --release", self.cargo_log.read_text())
        self.assertIn("cargo test --release", self.cargo_log.read_text())
        self.assertIn("本機建置（CI 執行檔在本機不能執行：exit 127: libfake.so: cannot open）", self.report())

    @LINUX_ONLY
    def test_local_build_refused_when_binary_runs(self):
        self.push_line()
        r = self.release("rc", "0.5.0", "--local-build")
        self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
        self.assertIn("--local-build refused", r.stdout)
        self.assert_no_rc()

    @LINUX_ONLY
    def test_commit_without_artifact_job(self):
        """A line cut before the arch job: only --local-build can release it."""
        (self.repo / ".github/workflows/build.yml").write_text("name: build\n")
        self.git("commit", "-q", "-am", "old workflow")
        self.git("branch", "release/v0.5.0", "main")
        r = self.release("rc", "0.5.0")
        self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
        self.assert_no_rc()
        r = self.release("rc", "0.5.0", "--local-build")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("的 build.yml 沒有 omniplay-arch）", self.report())


# Fake gh for rc. GH_CI: pass | running | fail | none; GH_BIN: ok | broken; GH_SHA: commit that
# --version names (empty: the commit of the last `run list`).
FAKE_RC_GH = r"""#!/bin/sh
echo "$*" >> "$GH_LOG"
job() { printf '{"name":"%s","status":"%s","conclusion":"%s"}' "$1" "$2" "$3"; }
case "$1 $2" in
"run list")
  while [ $# -gt 0 ]; do [ "$1" = --commit ] && c="$2"; shift; done
  echo "$c" > "$GH_LOG.sha"
  [ "$GH_CI" = none ] && { echo '[]'; exit 0; }
  s=completed; [ "$GH_CI" = running ] && s=in_progress
  printf '[{"databaseId":7,"headSha":"%s","event":"push","status":"%s","url":"https://ci.example.invalid/runs/7"}]' "$c" "$s";;
"run view")
  w=$(job windows completed success)
  [ "$GH_CI" = running ] && w=$(job windows in_progress "")
  [ "$GH_CI" = fail ] && w=$(job windows completed failure)
  printf '{"jobs":[%s,%s,%s]}' "$(job linux completed success)" "$(job arch completed success)" "$w";;
"run download")
  while [ $# -gt 0 ]; do [ "$1" = -D ] && d="$2"; shift; done
  s=${GH_SHA:-$(cut -c1-8 "$GH_LOG.sha")}
  if [ "$GH_BIN" = broken ]; then printf '#!/bin/sh\necho "libfake.so: cannot open" >&2\nexit 127\n' > "$d/omniplay"
  else printf '#!/bin/sh\necho "omniplay 0.5.0 (%s)"\n' "$s" > "$d/omniplay"; fi;;
esac
"""


# Runs a copy of release.py as if on Windows. Any child process is an error, so nothing is published.
WIN_RUNNER = """import os, re, runpy, shutil, subprocess, sys, tarfile, time
from pathlib import Path
def refuse(*a, **k):
    raise AssertionError(f"child process {a}")
subprocess.run = subprocess.Popen = refuse
sys.platform = "win32"
sys.argv = sys.argv[1:]
runpy.run_path(sys.argv[0], run_name="__main__")
"""


FAKE_GH = r"""#!/bin/sh
# Fake gh (no network). GH_MODE: ok | none | other_sha | expired
echo "$*" >> "$GH_LOG"
case "$1 $2" in
"run list")
  case "$GH_MODE" in
    none) echo '[]';;
    other_sha) echo '[{"databaseId":7,"headSha":"ffffffffffffffffffffffffffffffffffffffff"}]';;
    *) echo "[{\"databaseId\":7,\"headSha\":\"$GH_SHA\"}]";;
  esac;;
"run download")
  [ "$GH_MODE" = expired ] && { echo "artifact expired" >&2; exit 1; }
  while [ $# -gt 0 ]; do [ "$1" = -D ] && d="$2"; shift; done
  mkdir -p "$d/omniplay-windows" "$d/omniplay-windows-zip" "$d/omniplay-linux-tar"
  printf 'EXE' > "$d/omniplay-windows/omniplay.exe"
  printf 'ZIP' > "$d/omniplay-windows-zip/omniplay-windows-abcdef12.zip"
  printf 'TAR' > "$d/omniplay-linux-tar/omniplay-linux-x86_64-abcdef12.tar.gz";;
esac
"""


@LINUX_ONLY
class CiAssets(unittest.TestCase):
    """X1-WIN-RELEASE-EXE: promote fetches the CI exe, zip and tar.gz with a fake gh."""
    SHA = "a" * 40

    def setUp(self):
        self.t = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.t, True)
        (self.t / "bin").mkdir()
        (self.t / "bin/gh").write_text(FAKE_GH)
        (self.t / "bin/gh").chmod(0o755)
        self.env = {"PATH": f"{self.t / 'bin'}{os.pathsep}{os.environ['PATH']}", "GH_LOG": str(self.t / "gh.log"),
                    "GH_SHA": self.SHA, "RELEASE_PUBLISH": "1"}

    def fetch(self, mode, publish="1"):
        env = {**self.env, "GH_MODE": mode, "RELEASE_PUBLISH": publish}
        with mock.patch.dict(os.environ, env):
            r = load(self.t / "root")
            out = self.t / "out"
            out.mkdir(exist_ok=True)
            return r.ci_assets("0.5.0", self.SHA, out)

    def log(self):
        p = self.t / "gh.log"
        return p.read_text() if p.exists() else ""

    def test_artifact_found(self):
        files, problems = self.fetch("ok")
        self.assertEqual(problems, [])
        self.assertEqual([f.name for f in files], ["omniplay-windows-0.5.0.exe", "omniplay-windows-0.5.0.zip", "omniplay-linux-x86_64-ubuntu-0.5.0.tar.gz", "SHA256SUMS"])
        sums = files[3].read_text().splitlines()
        self.assertEqual(sums, [f"{hashlib.sha256(b'EXE').hexdigest()}  omniplay-windows-0.5.0.exe",
                                f"{hashlib.sha256(b'ZIP').hexdigest()}  omniplay-windows-0.5.0.zip",
                                f"{hashlib.sha256(b'TAR').hexdigest()}  omniplay-linux-x86_64-ubuntu-0.5.0.tar.gz"])
        self.assertEqual(len(sums), 3)
        self.assertIn("-n omniplay-linux-tar", self.log())
        self.assertIn(f"--commit {self.SHA} --workflow build.yml --status success", self.log())

    def test_artifact_missing(self):
        files, problems = self.fetch("none")
        self.assertEqual(files, [])
        self.assertIn("gh workflow run build.yml --ref", problems[0])

    def test_head_sha_mismatch(self):
        files, problems = self.fetch("other_sha")
        self.assertEqual(files, [])
        self.assertIn("tag commit", problems[0])
        self.assertNotIn("run download", self.log())

    def test_artifact_expired(self):
        files, problems = self.fetch("expired")
        self.assertEqual(files, [])
        self.assertIn("expired", problems[0])
        self.assertIn("gh workflow run build.yml --ref", problems[0])

    def test_publish_off_does_not_call_gh(self):
        files, problems = self.fetch("ok", publish="0")
        self.assertEqual(problems, [])
        self.assertEqual([f.name for f in files], ["omniplay-windows-0.5.0.exe", "omniplay-windows-0.5.0.zip", "omniplay-linux-x86_64-ubuntu-0.5.0.tar.gz", "SHA256SUMS"])
        self.assertEqual(self.log(), "")

    def test_finish_promote_attaches_local_and_ci_tarballs(self):
        """Local rc tarball stays; the CI Ubuntu tar.gz is attached next to it (lead decision, PR #648)."""
        files, _ = self.fetch("ok")
        dest = self.t / "inst/v0.5.0-rc.1"
        dest.mkdir(parents=True)
        (dest / "omniplay").write_text("BIN")
        with mock.patch.dict(os.environ, {"RELEASE_PUBLISH": "1"}):
            r = load(self.t / "root")
        attached = []
        with mock.patch.object(r, "git"), mock.patch.object(r, "rc_dir", return_value=dest), \
                mock.patch.object(r, "link", return_value=[]), mock.patch.object(r, "install_desktop"), \
                mock.patch.object(r, "git_bytes"), mock.patch.object(r, "publish"), \
                mock.patch.object(r, "changelog_section", return_value="x"), \
                mock.patch.object(r, "gh_release", side_effect=lambda t, n, fs, pre: attached.extend(f.name for f in fs)):
            r.finish_promote("0.5.0", "v0.5.0-rc.1", self.SHA, files)
        self.assertEqual(attached, ["omniplay-v0.5.0-x86_64-linux.tar.gz", "omniplay-windows-0.5.0.exe",
                                    "omniplay-windows-0.5.0.zip", "omniplay-linux-x86_64-ubuntu-0.5.0.tar.gz", "SHA256SUMS"])


class Windows(unittest.TestCase):
    def test_every_command_is_refused(self):
        with tempfile.TemporaryDirectory() as d:
            t = Path(d)
            (t / "tools").mkdir()
            shutil.copy2(HERE / "release.py", t / "tools/release.py")
            (t / "runner.py").write_text(WIN_RUNNER, encoding="utf-8")
            env = {**os.environ, "RELEASE_PUBLISH": "0", "OMNIPLAY_RELEASE_ROOT": str(t / "root")}
            before = tree(t)
            for cmd in (["status"], ["cut", "0.5.0"], ["hotfix", "0.4.0"], ["pick", "0.5.0", "abc"],
                        ["revert", "0.5.0", "abc"], ["rc", "0.5.0"], ["promote", "0.5.0"], ["abandon", "0.5.0", "x"]):
                with self.subTest(cmd=cmd[0]):
                    r = subprocess.run([sys.executable, "-I", "-B", str(t / "runner.py"), str(t / "tools/release.py"), *cmd],
                                       env=env, capture_output=True, encoding="utf-8", errors="replace", timeout=60)
                    self.assertEqual((r.returncode, r.stdout), (1, "RELEASE FAIL 出版只在 Linux 做\n"), r.stderr)
            self.assertEqual(tree(t), before)


class Tilde(unittest.TestCase):
    @LINUX_ONLY
    def test_paths(self):
        r = load(Path(tempfile.gettempdir()) / "root")
        home = Path.home()
        self.assertEqual(r.tilde(home / ".local/bin/omniplay-rc"), "~/.local/bin/omniplay-rc")
        self.assertEqual(r.tilde(home), "~")
        self.assertEqual(r.tilde(str(home) + "x/a"), str(home) + "x/a", "a sibling of home is not under home")
        self.assertEqual(r.tilde("/tmp/root/bin"), "/tmp/root/bin")

    def test_text(self):
        r = load(Path(tempfile.gettempdir()) / "root")
        home = str(Path.home())
        self.assertEqual(r.tilde_text(f"{home}/a b ({home}/c) {home}\n"), "~/a b (~/c) ~\n")
        self.assertEqual(r.tilde_text(f"{home}x/a /opt{home}/b"), f"{home}x/a /opt{home}/b")


if __name__ == "__main__":
    unittest.main(verbosity=1)
