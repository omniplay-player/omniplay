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
# Fake gh (no network). GH_MODE: ok | none | other_sha | expired | ci_fail | timeout | no_run
echo "$*" >> "$GH_LOG"
case "$1 $2" in
"run list")
  sha="$GH_SHA"
  while [ $# -gt 0 ]; do [ "$1" = --commit ] && sha="${GH_SHA:-$2}"; shift; done
  case "$GH_MODE" in
    none|no_run) echo '[]';;
    other_sha) echo '[{"databaseId":7,"headSha":"ffffffffffffffffffffffffffffffffffffffff"}]';;
    *) echo "[{\"databaseId\":7,\"headSha\":\"$sha\"}]";;
  esac;;
"run watch")
  [ "$GH_MODE" = ci_fail ] && { echo "run failed" >&2; exit 1; }
  [ "$GH_MODE" = timeout ] && exit 124
  exit 0;;
"run download")
  [ "$GH_MODE" = expired ] && { echo "artifact expired" >&2; exit 1; }
  while [ $# -gt 0 ]; do [ "$1" = -D ] && d="$2"; shift; done
  mkdir -p "$d/omniplay-windows" "$d/omniplay-windows-zip" "$d/omniplay-linux-tar" "$d/omniplay-arch-tar"
  printf 'EXE' > "$d/omniplay-windows/omniplay.exe"
  printf 'ZIP' > "$d/omniplay-windows-zip/omniplay-windows-abcdef12.zip"
  printf 'ARCH' > "$d/omniplay-arch-tar/omniplay-arch-x86_64-abcdef12.tar.gz"
  printf 'TAR' > "$d/omniplay-linux-tar/omniplay-ubuntu-x86_64-abcdef12.tar.gz";;
"release view")
  [ "$GH_RELEASE" = exists ] && exit 0
  exit 1;;
"release create")
  for f in "$@"; do case "$f" in /*) echo "ATTACH $(basename "$f") $(cat "$f")" >> "$GH_LOG";; esac; done;;
"release upload")
  for f in "$@"; do case "$f" in /*) echo "ATTACH $(basename "$f") $(cat "$f")" >> "$GH_LOG";; esac; done;;
esac
"""

FILES = ["omniplay-v0.5.0-x86_64-ubuntu.tar.gz", "omniplay-v0.5.0-x86_64-arch.tar.gz", "omniplay-windows-0.5.0.exe", "omniplay-windows-0.5.0.zip", "SHA256SUMS"]


@LINUX_ONLY
class CiFiles(unittest.TestCase):
    """ci_files, wait_ci, attach and publish with a fake gh (no network)."""
    WORKFLOW = "on:\n  push:\n    branches: [main]\n    tags: ['v*']\n  pull_request:\n"

    def repo(self, workflow):
        """Temp git repo with one commit holding build.yml and a Cargo.toml; return the commit sha."""
        d = self.t / "repo"
        (d / ".github/workflows").mkdir(parents=True)
        (d / ".github/workflows/build.yml").write_text(workflow)
        (d / "Cargo.toml").write_text('[package]\nname = "x"\nversion = "0.4.0"\n')
        for c in (["init", "-q", "-b", "main"], ["config", "tag.gpgsign", "false"], ["config", "commit.gpgsign", "false"], ["add", "."], ["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "-m", "x"]):
            subprocess.run(["git", *c], cwd=d, check=True, capture_output=True)
        return subprocess.run(["git", "rev-parse", "HEAD"], cwd=d, check=True, capture_output=True, text=True).stdout.strip()

    def setUp(self):
        self.t = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.t, True)
        self.SHA = self.repo(self.WORKFLOW)
        (self.t / "bin").mkdir()
        (self.t / "bin/gh").write_text(FAKE_GH)
        (self.t / "bin/gh").chmod(0o755)
        self.env = {"PATH": f"{self.t / 'bin'}{os.pathsep}{os.environ['PATH']}", "GH_LOG": str(self.t / "gh.log"),
                    "GH_SHA": self.SHA, "RELEASE_PUBLISH": "1", "GH_RELEASE": "none"}

    def load(self, mode, publish="1", **extra):
        self.patch = mock.patch.dict(os.environ, {**self.env, "GH_MODE": mode, "RELEASE_PUBLISH": publish, **extra})
        self.patch.start()
        self.addCleanup(self.patch.stop)
        r = load(self.t / "root")
        r.ROOT = self.t / "repo"
        return r

    def fetch(self, mode, publish="1"):
        r = self.load(mode, publish)
        out = self.t / "out"
        out.mkdir(exist_ok=True)
        return r.ci_files("0.5.0", self.SHA, out)

    def log(self):
        p = self.t / "gh.log"
        return p.read_text() if p.exists() else ""

    def test_files_found(self):
        files, problems = self.fetch("ok")
        self.assertEqual(problems, [])
        self.assertEqual([f.name for f in files], FILES)
        sums = files[4].read_text().splitlines()
        self.assertEqual(len(sums), 4)
        self.assertEqual(sums, [f"{hashlib.sha256(b'TAR').hexdigest()}  {FILES[0]}",
                                f"{hashlib.sha256(b'ARCH').hexdigest()}  {FILES[1]}",
                                f"{hashlib.sha256(b'EXE').hexdigest()}  {FILES[2]}",
                                f"{hashlib.sha256(b'ZIP').hexdigest()}  {FILES[3]}"])
        self.assertIn(f"--commit {self.SHA} --workflow build.yml --status success", self.log())
        self.assertIn("-n omniplay-linux-tar -n omniplay-arch-tar", self.log())

    def test_artifact_missing(self):
        files, problems = self.fetch("none")
        self.assertEqual(files, [])
        self.assertIn("release.py attach v0.5.0", problems[0])

    def test_head_sha_mismatch(self):
        files, problems = self.fetch("other_sha")
        self.assertEqual(files, [])
        self.assertIn("tag commit", problems[0])
        self.assertNotIn("run download", self.log())

    def test_artifact_expired(self):
        files, problems = self.fetch("expired")
        self.assertEqual(files, [])
        self.assertIn("expired", problems[0])
        self.assertIn("release.py attach v0.5.0", problems[0])

    def test_publish_off_does_not_call_gh(self):
        files, problems = self.fetch("ok", publish="0")
        self.assertEqual(problems, [])
        self.assertEqual([f.name for f in files], FILES)
        self.assertEqual(self.log(), "")

    def test_no_tag_trigger_skips_attach(self):
        shutil.rmtree(self.t / "repo")
        self.SHA = self.repo("on:\n  push:\n    branches: [main]\n  pull_request:\n")
        self.env["GH_SHA"] = self.SHA
        r = self.load("none")
        subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", "tag", "-a", "-m", "v", "v0.5.0"], cwd=self.t / "repo", check=True)
        (_, out) = quiet(r.cmd_attach, ["0.5.0"])
        self.assertIn("predates tag-triggered CI", out)
        self.assertEqual(self.log(), "")

    def test_attach_ok(self):
        r = self.load("ok")
        subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", "tag", "-a", "-m", "v", "v0.5.0"], cwd=self.t / "repo", check=True)
        _, out = quiet(r.cmd_attach, ["0.5.0"])
        self.assertIn("RELEASE ATTACHED v0.5.0", out)
        log = self.log()
        self.assertIn("release create v0.5.0", log)
        for n, body in zip(FILES[:4], ("TAR", "ARCH", "EXE", "ZIP")):
            self.assertIn(f"ATTACH {n} {body}", log)
        self.assertIn(f"ATTACH SHA256SUMS {hashlib.sha256(b'TAR').hexdigest()}  {FILES[0]}", log)

    def test_attach_uploads_to_existing_release(self):
        r = self.load("ok", GH_RELEASE="exists")
        subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", "tag", "-a", "-m", "v", "v0.5.0"], cwd=self.t / "repo", check=True)
        quiet(r.cmd_attach, ["0.5.0"])
        self.assertIn("release upload v0.5.0", self.log())
        self.assertIn("--clobber", self.log())
        self.assertNotIn("release create", self.log())

    def test_attach_without_tag_stops(self):
        r = self.load("ok")
        with self.assertRaises(SystemExit):
            quiet(r.cmd_attach, ["0.5.0"])

    def publish(self, mode):
        """Run publish 0.5.0 on the temp repo (push is mocked); return (exit code, stdout)."""
        (self.t / "bin/cargo").write_text("#!/bin/sh\nexit 0\n")   # cargo update -w only
        (self.t / "bin/cargo").chmod(0o755)
        r = self.load(mode, GH_SHA="")   # empty: the fake answers with the sha it was asked for
        for c in (["config", "user.email", "t@t"], ["config", "user.name", "t"]):
            subprocess.run(["git", *c], cwd=self.t / "repo", check=True)
        try:
            with mock.patch.object(r, "ci_state", return_value=(True, "")), mock.patch.object(r, "publish"), \
                    mock.patch.object(r.time, "sleep"), contextlib.redirect_stdout(io.StringIO()) as out:
                r.cmd_publish(["0.5.0"])
        except SystemExit as e:
            return e.code, out.getvalue()
        return 0, out.getvalue()

    def test_publish_attaches_five_files(self):
        rc, out = self.publish("ok")
        self.assertEqual(rc, 0, out)
        log = self.log()
        self.assertIn("run watch 7 --exit-status", log)
        self.assertEqual(sum(1 for l in log.splitlines() if l.startswith("ATTACH ")), 5)
        self.assertIn("RELEASE PUBLISHED v0.5.0", out)

    def test_ci_failure_attaches_nothing(self):
        rc, out = self.publish("ci_fail")
        self.assertEqual(rc, 1)
        self.assertIn("RELEASE STATE v0.5.0 is tagged and pushed", out)
        self.assertIn("release.py attach v0.5.0", out)
        self.assertNotIn("run download", self.log())
        self.assertNotIn("ATTACH", self.log())

    def test_ci_timeout_attaches_nothing(self):
        r = self.load("ok")
        real = r.gh

        def slow(*a, timeout=None):
            if a[:2] == ("run", "watch"):
                self.assertEqual(timeout, 3600)
                raise subprocess.TimeoutExpired(a, timeout)
            return real(*a, timeout=timeout)
        with mock.patch.object(r, "gh", side_effect=slow), mock.patch.object(r.time, "sleep"):
            run_id, problem = r.wait_ci(self.SHA, "v0.5.0")
        self.assertIsNone(run_id)
        self.assertIn("60 minutes", problem)
        self.assertIn("release.py attach v0.5.0", problem)

    def test_no_run_appears(self):
        r = self.load("no_run")
        with mock.patch.object(r.time, "sleep"):
            run_id, problem = r.wait_ci(self.SHA, "v0.5.0")
        self.assertIsNone(run_id)
        self.assertIn("appeared", problem)

    def test_no_local_build_in_source(self):
        self.assertNotIn("cargo build", (HERE / "release.py").read_text(encoding="utf-8"))


def tree(d):
    """Sorted list of every path under d (to see that nothing was written)."""
    return sorted(str(p.relative_to(d)) for p in Path(d).rglob("*"))


class Windows(unittest.TestCase):
    def test_every_command_is_refused(self):
        with tempfile.TemporaryDirectory() as d:
            t = Path(d)
            (t / "tools").mkdir()
            shutil.copy2(HERE / "release.py", t / "tools/release.py")
            (t / "runner.py").write_text(WIN_RUNNER, encoding="utf-8")
            env = {**os.environ, "RELEASE_PUBLISH": "0", "OMNIPLAY_RELEASE_ROOT": str(t / "root")}
            before = tree(t)
            for cmd in (["status"], ["publish", "0.5.0"], ["attach", "0.5.0"]):
                with self.subTest(cmd=cmd[0]):
                    r = subprocess.run([sys.executable, "-I", "-B", str(t / "runner.py"), str(t / "tools/release.py"), *cmd],
                                       env=env, capture_output=True, encoding="utf-8", errors="replace", timeout=60)
                    self.assertEqual((r.returncode, r.stdout), (1, "RELEASE FAIL 出版只在 Linux 做\n"), r.stderr)
            self.assertEqual(tree(t), before)


class CiState(unittest.TestCase):
    """ci_state: no -R for gh api; docs-only commits after a green commit pass (DEF-RELEASE-GH-R)."""
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.t = Path(self.tmp.name)
        self.repo = self.t / "repo"
        self.repo.mkdir()
        self.g("init", "-q", "-b", "main")
        self.g("config", "user.email", "t@example.invalid"), self.g("config", "user.name", "t")
        self.g("config", "commit.gpgsign", "false")
        self.r = load(self.t / "root")
        self.r.ROOT = self.repo
        self.green = set()

    def tearDown(self):
        self.tmp.cleanup()

    def g(self, *a):
        return subprocess.run(["git", *a], cwd=self.repo, check=True, capture_output=True, text=True).stdout.strip()

    def commit(self, path, green=False):
        f = self.repo / path
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_text(path + str(len(self.green)) + os.urandom(4).hex())
        self.g("add", "."), self.g("commit", "-q", "-m", path)
        sha = self.g("rev-parse", "HEAD")
        if green:
            self.green.add(sha)
        return sha

    def state(self):
        def fake(c):
            return (True, "") if c in self.green else (False, "not green: build (in_progress/-)")
        with mock.patch.object(self.r, "check_runs", side_effect=fake):
            return self.r.ci_state(self.g("rev-parse", "HEAD"))

    def test_gh_api_without_dash_r(self):
        calls = []
        def fake_run(cmd, **k):
            calls.append(cmd)
            bad = "-R" in cmd
            return subprocess.CompletedProcess(cmd, 1 if bad else 0, "build\tcompleted\tsuccess\n",
                                               "unknown shorthand flag 'R'" if bad else "")
        with mock.patch.object(self.r.subprocess, "run", side_effect=fake_run):
            ok, why = self.r.check_runs("abc")
        self.assertTrue(ok, why)
        self.assertNotIn("-R", calls[0])

    def test_head_green(self):
        self.commit("src/a.rs", green=True)
        self.assertEqual(self.state(), (True, ""))

    def test_docs_only_after_green_passes(self):
        self.commit("src/a.rs", green=True)
        self.commit("docs/x.md"), self.commit("tasks/y.md"), self.commit("handoff/z.md")
        ok, why = self.state()
        self.assertTrue(ok, why)

    def test_code_after_green_fails(self):
        self.commit("src/a.rs", green=True)
        self.commit("docs/x.md")
        self.commit("src/b.rs")
        ok, why = self.state()
        self.assertFalse(ok)
        self.assertIn("src/b.rs", why)


class Publish(unittest.TestCase):
    """publish X.Y.Z (decision 203) in a temporary repo; no remote, no GitHub (ci_state is mocked)."""
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.t = Path(self.tmp.name)
        self.repo = self.t / "repo"
        self.repo.mkdir()
        self.g("init", "-q", "-b", "main")
        self.g("config", "user.email", "t@example.invalid")
        self.g("config", "user.name", "t")
        self.g("config", "commit.gpgsign", "false"), self.g("config", "tag.gpgsign", "false")
        (self.repo / "Cargo.toml").write_text('[package]\nname = "x"\nversion = "0.9.0"\n')
        self.g("add", "."), self.g("commit", "-q", "-m", "base")
        bindir = self.t / "bin"
        bindir.mkdir()
        (bindir / "cargo").write_text("#!/bin/sh\nexit 0\n")
        (bindir / "cargo").chmod(0o755)
        self.env = mock.patch.dict(os.environ, {"PATH": f"{bindir}:{os.environ['PATH']}", "RELEASE_PUBLISH": "0"})
        self.env.start()
        self.r = load(self.t / "root")
        self.r.ROOT = self.repo

    def tearDown(self):
        self.env.stop()
        self.tmp.cleanup()

    def g(self, *a):
        return subprocess.run(["git", *a], cwd=self.repo, check=True, capture_output=True, text=True).stdout.strip()

    def go(self, v, ci=(True, "")):
        with mock.patch.object(self.r, "ci_state", return_value=ci), contextlib.redirect_stdout(io.StringIO()) as out:
            try:
                self.r.cmd_publish([v])
            except SystemExit:
                return 1, out.getvalue()
        return 0, out.getvalue()

    def test_ci_red_stops(self):
        rc, out = self.go("1.0.0", (False, "not green: build"))
        self.assertEqual(rc, 1)
        self.assertIn("CI of", out)
        self.assertEqual(self.g("tag", "-l"), "")
        self.assertIn('"0.9.0"', (self.repo / "Cargo.toml").read_text())

    def test_not_greater_stops(self):
        self.g("tag", "v1.2.0")
        for v in ("1.2.0", "1.1.9"):
            rc, _ = self.go(v)
            self.assertEqual(rc, 1)
        self.assertEqual(self.g("tag", "-l"), "v1.2.0")

    def test_publish(self):
        self.g("tag", "v0.9.0")
        rc, out = self.go("1.0.0")
        self.assertEqual(rc, 0, out)
        self.assertIn('version = "1.0.0"', (self.repo / "Cargo.toml").read_text())
        self.assertEqual(self.g("rev-list", "-n1", "v1.0.0"), self.g("rev-parse", "HEAD"))
        self.assertEqual(self.g("log", "-1", "--format=%s"), "release.py: version 1.0.0")
        self.assertIn("RELEASE PUBLISHED v1.0.0", out)

    def set_toml(self, v):
        (self.repo / "Cargo.toml").write_text(f'[package]\nname = "x"\nversion = "{v}"\n')
        self.g("commit", "-q", "-am", "ver")

    def test_below_cargo_toml_stops(self):
        self.set_toml("1.5.0")
        rc, out = self.go("1.4.0")
        self.assertEqual(rc, 1)
        self.assertIn("not greater than Cargo.toml", out)
        self.assertEqual(self.g("tag", "-l"), "")
        rc, _ = self.go("1.5.0")
        self.assertEqual(rc, 1)

    def test_dev_version(self):
        self.set_toml("0.20.0-dev")
        rc, _ = self.go("0.19.1")
        self.assertEqual(rc, 1)
        self.assertEqual(self.g("tag", "-l"), "")
        rc, out = self.go("0.20.0")
        self.assertEqual(rc, 0, out)
        self.assertEqual(self.g("tag", "-l"), "v0.20.0")

    def push_fails(self, fail_on):
        def pub(*refs):
            if fail_on in refs:
                raise SystemExit(1)
        with mock.patch.object(self.r, "ci_state", return_value=(True, "")), \
                mock.patch.object(self.r, "publish", side_effect=pub), \
                contextlib.redirect_stdout(io.StringIO()) as out:
            with self.assertRaises(SystemExit):
                self.r.cmd_publish(["1.0.0"])
        self.assertIn("RELEASE STATE", out.getvalue())
        return out.getvalue()

    def test_main_push_failure_prints_recovery(self):
        out = self.push_fails("main")
        self.assertIn("git push origin main", out)
        self.assertIn("git tag -a v1.0.0", out)
        self.assertEqual(self.g("tag", "-l"), "")

    def test_tag_push_failure_prints_recovery(self):
        out = self.push_fails("v1.0.0")
        self.assertIn("git push origin v1.0.0", out)
        self.assertEqual(self.g("tag", "-l"), "v1.0.0")

    def test_not_tip_stops(self):
        old = self.g("rev-parse", "HEAD")
        (self.repo / "f").write_text("x")
        self.g("add", "f"), self.g("commit", "-q", "-m", "more")
        with mock.patch.object(self.r, "ci_state", return_value=(True, "")), contextlib.redirect_stdout(io.StringIO()):
            with self.assertRaises(SystemExit):
                self.r.cmd_publish(["1.0.0", old])
        self.assertEqual(self.g("tag", "-l"), "")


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
