#!/usr/bin/env python3
"""Tests of the install steps of release.py (REQ-CLI-013, 030, 053, 056) in a temporary root.
Run: python3 -I -B tools/test_release.py
Never touches ~/.local: OMNIPLAY_RELEASE_ROOT points every install and link into a temporary directory."""
import importlib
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
        self.assertEqual(self.r.LEGACY_INSTALL, self.root)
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
        self.assertEqual((r.INSTALL, r.LEGACY_INSTALL, r.LINKS),
                         (home / ".local/opt/omniplay", home / ".local/opt/nfplay", home / ".local/bin"))
        load(self.root)  # back to the temporary root

    def test_rc_new_layout(self):
        b = build(self.t / "b1", ["omniplay", "nfpoc"])
        dest = self.r.install("v0.4.0-rc.1", b)
        self.assertEqual(dest, self.root / "v0.4.0-rc.1")
        self.assertEqual(sorted(os.listdir(dest)), ["omniplay"])
        links = self.r.link(dest, "-rc")
        self.assertEqual(links, ["omniplay-rc", "nfview-rc", "nfplay-rc"])
        bindir = self.root / "bin"
        self.assertEqual(sorted(os.listdir(bindir)), ["nfplay-rc", "nfview-rc", "omniplay-rc"])
        self.assertEqual(os.readlink(bindir / "omniplay-rc"), str(dest / "omniplay"))
        for n in ("nfview-rc", "nfplay-rc"):
            self.assertFalse((bindir / n).is_symlink())
            self.assertTrue((bindir / n).read_text().startswith("#!/bin/sh\n"))
            self.assertTrue(os.access(bindir / n, os.X_OK))
        self.assertEqual(list(self.root.rglob("nfpoc")), [])
        with tarfile.open(self.r.tarball("v0.4.0-rc.1", dest)) as t:
            self.assertEqual(t.getnames(), ["omniplay"])

    def test_next_rc_keeps_old_install(self):
        d1 = self.r.install("v0.4.0-rc.1", build(self.t / "b1", ["omniplay"]))
        self.r.link(d1, "-rc")
        before = (d1 / "omniplay").read_text()
        d2 = self.r.install("v0.4.0-rc.2", build(self.t / "b2", ["omniplay"]))
        self.r.link(d2, "-rc")
        self.assertEqual(os.readlink(self.root / "bin/omniplay-rc"), str(d2 / "omniplay"))
        self.assertEqual((d1 / "omniplay").read_text(), before)

    def test_shell_never_writes_through_old_link(self):
        """nfview-rc was a symlink into an old install (v0.3.0); the new shell must replace the link."""
        old = build(self.t / "old/v0.3.0-rc.1", ["nfview", "nfplay"])
        bindir = self.root / "bin"
        bindir.mkdir(parents=True)
        for n in ("nfview", "nfplay"):
            (bindir / f"{n}-rc").symlink_to(old / n)
        dest = self.r.install("v0.4.0-rc.1", build(self.t / "b1", ["omniplay"]))
        self.r.link(dest, "-rc")
        for n in ("nfview", "nfplay"):
            self.assertEqual((old / n).read_text(), FAKE)
            self.assertFalse((bindir / f"{n}-rc").is_symlink())

    def test_final_links(self):
        dest = self.r.install("v0.4.0-rc.1", build(self.t / "b1", ["omniplay"]))
        self.r.link(dest, "-rc")
        self.assertEqual(self.r.rc_dir("v0.4.0-rc.1"), dest)
        self.assertEqual(self.r.link(dest, ""), ["omniplay", "nfview", "nfplay"])
        bindir = self.root / "bin"
        self.assertEqual(os.readlink(bindir / "omniplay"), str(dest / "omniplay"))
        self.assertIn(str(bindir / "omniplay"), (bindir / "nfview").read_text())
        self.assertNotIn("omniplay-rc", (bindir / "nfview").read_text())

    def test_nfview_shell(self):
        dest = self.r.install("v0.4.0-rc.1", build(self.t / "b1", ["omniplay"]))
        self.r.link(dest, "-rc")
        r = self.run_bin("nfview-rc", "play", "https://example.com/x", "a b", FAKE_EXIT="2")
        self.assertEqual(r.returncode, 2)
        err = r.stderr.splitlines()
        self.assertEqual(len(err), 2)
        self.assertIn("omniplay-rc", err[0])
        self.assertEqual(err[1], "fake stderr line")
        self.assertEqual(self.calls(), [f"{self.root}/bin/omniplay-rc play https://example.com/x a b"])
        self.assertEqual(self.run_bin("nfview-rc").returncode, 0)

    def test_nfplay_shell(self):
        dest = self.r.install("v0.4.0-rc.1", build(self.t / "b1", ["omniplay"]))
        self.r.link(dest, "-rc")
        r = self.run_bin("nfplay-rc", "login")
        self.assertEqual(r.returncode, 0)
        self.assertIn("omniplay-rc login netflix", r.stderr.splitlines()[0])
        self.assertEqual(self.calls(), [f"{self.root}/bin/omniplay-rc login netflix"])
        for args in (["play", "123"], ["test-play"], []):
            r = self.run_bin("nfplay-rc", *args)
            self.assertEqual(r.returncode, 2)
            self.assertEqual(len(r.stderr.splitlines()), 1)
            self.assertIn(" ".join(["omniplay-rc", *args]), r.stderr)
        self.assertEqual(len(self.calls()), 1)  # only login ran omniplay

    def test_legacy_layout(self):
        """A v0.3.x hotfix build (nfview, nfplay, nfpoc; no omniplay): the old install."""
        b = build(self.t / "b03", ["nfview", "nfplay", "nfpoc"])
        dest = self.r.install("v0.3.1-rc.1", b)
        self.assertEqual(dest, self.r.LEGACY_INSTALL / "v0.3.1-rc.1")
        self.assertEqual(sorted(os.listdir(dest)), ["nfplay", "nfview"])
        self.assertEqual(self.r.link(dest, "-rc"), ["nfview-rc", "nfplay-rc"])
        bindir = self.root / "bin"
        self.assertEqual(sorted(os.listdir(bindir)), ["nfplay-rc", "nfview-rc"])
        self.assertEqual(os.readlink(bindir / "nfview-rc"), str(dest / "nfview"))
        self.assertEqual(os.readlink(bindir / "nfplay-rc"), str(dest / "nfplay"))
        self.assertEqual(self.r.link(dest, ""), [])
        self.assertEqual(sorted(os.listdir(bindir)), ["nfplay-rc", "nfview-rc"])
        with tarfile.open(self.r.tarball("v0.3.1-rc.1", dest)) as t:
            self.assertEqual(sorted(t.getnames()), ["nfplay", "nfview"])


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
