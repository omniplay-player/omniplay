#!/usr/bin/env python3
"""Tests of the install steps of release.py (REQ-CLI-013, 056; TD-ONEBIN-RMSHELL) in a temporary root.
Run: python3 -I -B tools/test_release.py
Never touches ~/.local: OMNIPLAY_RELEASE_ROOT points every install and link into a temporary directory."""
import contextlib
import importlib
import io
import os
import subprocess
import sys
import tarfile
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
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

    def test_next_rc_keeps_old_install(self):
        d1 = self.r.install("v0.5.0-rc.1", build(self.t / "b1", ["omniplay"]))
        self.r.link(d1, "-rc")
        before = (d1 / "omniplay").read_text()
        d2 = self.r.install("v0.5.0-rc.2", build(self.t / "b2", ["omniplay"]))
        self.r.link(d2, "-rc")
        self.assertEqual(os.readlink(self.root / "bin/omniplay-rc"), str(d2 / "omniplay"))
        self.assertEqual((d1 / "omniplay").read_text(), before)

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


class PlanTasks(unittest.TestCase):
    """Lead decision 109: promote reads the task list of the version table in next.md."""

    def test_row_of_the_version(self):
        with tempfile.TemporaryDirectory() as d:
            r = load(Path(d) / "root")
            r.PLAN = Path(d) / "next.md"
            r.PLAN.write_text(
                "| 版本 | 切線 | 任務 | 狀態 |\n|---|---|---|---|\n"
                "| 0.3.1 | `hotfix/v0.3.1` | G6-SEEK-FIX2 TD-PSS-VULKAN | 正式版 |\n"
                "| 0.4.0 | `release/v0.4.0` @ `526e24b` | D1-HLS UX-BAR | 已切線 |\n")
            self.assertEqual(r.plan_tasks("0.4.0"), ["D1-HLS", "UX-BAR"])
            self.assertEqual(r.plan_tasks("0.3.1"), ["G6-SEEK-FIX2", "TD-PSS-VULKAN"])
            self.assertIsNone(r.plan_tasks("0.5.0"), "no row: promote uses the rc report")
            r.PLAN = Path(d) / "missing.md"
            self.assertIsNone(r.plan_tasks("0.4.0"))


if __name__ == "__main__":
    unittest.main(verbosity=1)
