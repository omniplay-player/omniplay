#!/usr/bin/env python3
"""Continuous release for omniplay (decision 203): tag on main, files built by CI.

Usage (run from anywhere; operates on the main tree that contains this file):
  release.py status                      read-only: the final tags
  release.py publish X.Y.Z [<commit>]    tag vX.Y.Z on main, no line, no rc.
                                         <commit> (default main tip) must be the tip of main with all CI checks green;
                                         X.Y.Z must be greater than every v* final tag. Sets Cargo.toml version,
                                         commits it to main, tags, pushes main and the tag. It does not build:
                                         it waits (gh run watch, 60 minutes at most) for build.yml on the version
                                         commit, downloads the 2 Linux tar.gz (Ubuntu, Arch) and the Windows exe and zip,
                                         and attaches them with SHA256SUMS to the GitHub Release (5 files).
                                         Run by platform-merge only.
  release.py attach vX.Y.Z               download the CI files of an existing tag and attach them to its Release
                                         (recovery after a publish that timed out or failed to download)

Releases are made on Linux only: on Windows every command is RELEASE FAIL before anything is done.

Env: RELEASE_PUBLISH=0 skips push and GitHub Release (for dry runs on a clone).

Release files (names of the Release, not of the CI artifacts):
  omniplay-<tag>-x86_64-ubuntu.tar.gz  Linux binary and README.txt (CI artifact omniplay-linux-tar, Ubuntu libav)
  omniplay-<tag>-x86_64-arch.tar.gz    Linux binary and README.txt (CI artifact omniplay-arch-tar, Arch libav)
  omniplay-windows-<version>.exe       CI artifact omniplay-windows
  omniplay-windows-<version>.zip       CI artifact omniplay-windows-zip
  SHA256SUMS                           the 4 files above
"""
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent          # main tree
CHANGELOG = ROOT / "docs/changelog.md"
PUBLISH = os.environ.get("RELEASE_PUBLISH", "1") != "0"
WATCH_MINUTES = 60
VER = re.compile(r"^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$")
# UTF-8 for files and child processes on every system.
UTF8 = {"encoding": "utf-8", "errors": "replace"}


def git(*a, cwd=None, check=True):
    r = subprocess.run(["git", *a], cwd=cwd or ROOT, capture_output=True, **UTF8)
    if check and r.returncode != 0:
        die(f"git {' '.join(a)}: {r.stderr.strip()}")
    return r.stdout.strip()


def die(msg):
    print(f"RELEASE FAIL {msg}")
    sys.exit(1)


def ver(s):
    s = s.removeprefix("v")
    if not VER.match(s):
        die(f"bad version {s!r} (X.Y.Z)")
    return s


def tags(pattern="v*"):
    return [t for t in git("tag", "-l", pattern).splitlines() if t]


def vkey(t):
    m = re.match(r"v(\d+)\.(\d+)\.(\d+)$", t)
    return (int(m[1]), int(m[2]), int(m[3])) if m else (-1,)


def finals():
    return sorted((t for t in tags() if re.fullmatch(r"v\d+\.\d+\.\d+", t)), key=vkey)


def tilde_text(text):
    """Text with every home directory path written as ~ (start of line or mid-line, e.g. cargo's
    `Compiling omniplay v0.5.0 (<path>)`). Only a whole path component: a sibling such as <home>x stays."""
    home = str(Path.home()).rstrip("/")
    if not home:
        return text
    return re.sub(rf"(?<![\w.-]){re.escape(home)}(?![\w.-])", "~", text)


def tilde(path):
    """Path as text for reports and messages: a path under the home directory starts with ~/.
    Every path that release.py prints or writes into a report goes through this."""
    return tilde_text(str(path))



def changelog_section(tag):
    if not CHANGELOG.exists():
        return None
    m = re.search(rf"^## {re.escape(tag)}\s*$(.*?)(?=^## |\Z)", CHANGELOG.read_text(encoding="utf-8"), re.M | re.S)
    return m.group(1).strip() if m else None


def set_version(tree, v, who="release.py"):
    """Write `version = "<v>"` into Cargo.toml of `tree`, refresh Cargo.lock (cargo update -w) and commit
    both. Does nothing when the tree has no Cargo.toml or already has the version. Return True when it committed."""
    toml = tree / "Cargo.toml"
    if not toml.is_file():
        return False
    text = toml.read_text(encoding="utf-8")
    new, n = re.subn(r'(?m)^version = "[^"]*"', f'version = "{v}"', text, count=1)
    if n == 0:
        die(f"{tilde(toml)} has no version line")
    if new == text:
        return False
    toml.write_text(new, encoding="utf-8")
    r = subprocess.run(["cargo", "update", "-w", "--offline"], cwd=tree, capture_output=True, **UTF8)
    if r.returncode != 0:
        git("checkout", "--", "Cargo.toml", cwd=tree)
        die(f"cargo update -w failed in {tilde(tree)}: {tilde_text(r.stderr.strip())}")
    files = ["Cargo.toml"] + (["Cargo.lock"] if (tree / "Cargo.lock").is_file() else [])
    git("add", "--", *files, cwd=tree)
    git("commit", "-q", "-m", f"{who}: version {v}", "--", *files, cwd=tree)
    print(f"  version {v} committed in {tilde(tree)}")
    return True



def publish(*refs):
    if not PUBLISH:
        print(f"  (RELEASE_PUBLISH=0: not pushing {' '.join(refs)})")
        return
    git("push", "-q", "origin", *refs)



def gh(*a, timeout=None):
    return subprocess.run(["gh", *a], cwd=ROOT, capture_output=True, timeout=timeout, **UTF8)


def gh_release(tag, notes, assets):
    """Create the GitHub Release with `assets`, or add them (--clobber) when it exists. True on success."""
    if not PUBLISH:
        print(f"  (RELEASE_PUBLISH=0: no GitHub Release for {tag})")
        return True
    files = [str(f) for f in assets]
    if gh("release", "view", tag).returncode == 0:
        r = gh("release", "upload", tag, *files, "--clobber")
    else:
        r = gh("release", "create", tag, *files, "--title", tag, "--notes", notes, "--verify-tag")
    print(f"  GitHub Release: {(r.stdout or r.stderr).strip()}")
    return r.returncode == 0


def tag_triggered(commit):
    """True when build.yml at `commit` runs on a push of v* tags (on: push: tags). A commit that
    predates it never gets a CI artifact, and `gh workflow run --ref <tag>` cannot help."""
    r = subprocess.run(["git", "show", f"{commit}:.github/workflows/build.yml"], cwd=ROOT, capture_output=True, **UTF8)
    if r.returncode != 0:
        return False
    lines = [l.split("#")[0].rstrip() for l in r.stdout.splitlines()]

    def indent(l):
        return len(l) - len(l.lstrip())

    def block(name, start, end, base):
        """Range of the lines under key `name` (indent >= base) inside lines[start:end]."""
        for i in range(start, end):
            if lines[i].strip().startswith(name + ":") and indent(lines[i]) >= base:
                k = i + 1
                while k < end and (not lines[k].strip() or indent(lines[k]) > indent(lines[i])):
                    k += 1
                return i, k
        return None
    top = block("on", 0, len(lines), 0)
    if not top or indent(lines[top[0]]) != 0:
        return False
    push = block("push", top[0] + 1, top[1], 1)
    if not push:
        return False
    body = "\n".join(lines[push[0] + 1:push[1]])
    return re.search(r"^\s*tags:", body, re.M) is not None and re.search(r"""['"]?v\*['"]?""", body) is not None



def recover(tag):
    return f"recover: python3 tools/release.py attach {tag} (after build.yml of the tag commit succeeded)"


def ci_files(v, commit, out, run_id=None):
    """Download the files built by CI for `commit` (the artifacts omniplay-linux-tar, omniplay-arch-tar,
    omniplay-windows, omniplay-windows-zip of one run) and write omniplay-v<v>-x86_64-ubuntu.tar.gz,
    omniplay-v<v>-x86_64-arch.tar.gz, omniplay-windows-<v>.exe,
    omniplay-windows-<v>.zip and SHA256SUMS into `out`. Return (file paths, problems). Only downloads."""
    names = [f"omniplay-v{v}-x86_64-ubuntu.tar.gz", f"omniplay-v{v}-x86_64-arch.tar.gz", f"omniplay-windows-{v}.exe", f"omniplay-windows-{v}.zip"]
    fix = recover(f"v{v}")
    if not PUBLISH:
        return [out / n for n in names] + [out / "SHA256SUMS"], []
    if run_id is None:
        r = gh("run", "list", "--commit", commit, "--workflow", "build.yml", "--status", "success",
               "--json", "databaseId,headSha", "--limit", "10")
        try:
            runs = json.loads(r.stdout) if r.returncode == 0 else None
        except ValueError:
            runs = None
        if runs is None:
            return [], [f"gh run list failed (exit {r.returncode}); {fix}"]
        if not runs:
            return [], [f"no successful build.yml run for commit {commit[:9]}; {fix}"]
        bad = [x for x in runs if x.get("headSha") != commit]
        if bad:
            return [], [f"CI run {bad[0].get('databaseId')} is for {str(bad[0].get('headSha'))[:9]}, tag commit is {commit[:9]}"]
        run_id = str(runs[0]["databaseId"])
    dl = out / "dl"
    dl.mkdir(parents=True, exist_ok=True)
    r = gh("run", "download", run_id, "-n", "omniplay-linux-tar", "-n", "omniplay-arch-tar", "-n", "omniplay-windows", "-n", "omniplay-windows-zip", "-D", str(dl))
    if r.returncode != 0:
        return [], [f"artifact download from run {run_id} failed (expired after 7 days?); {fix}"]
    tars = list((dl / "omniplay-linux-tar").glob("*.tar.gz"))
    arch = list((dl / "omniplay-arch-tar").glob("*.tar.gz"))
    exe = dl / "omniplay-windows" / "omniplay.exe"
    zips = list((dl / "omniplay-windows-zip").glob("*.zip"))
    if len(tars) != 1 or len(arch) != 1 or not exe.is_file() or len(zips) != 1:
        return [], [f"run {run_id}: expected 1 Ubuntu tar.gz, 1 Arch tar.gz, omniplay.exe and 1 zip in the artifacts; {fix}"]
    files = [out / n for n in names]
    for src, dst in zip((tars[0], arch[0], exe, zips[0]), files):
        shutil.copy2(src, dst)
    sums = out / "SHA256SUMS"
    sums.write_text("".join(f"{hashlib.sha256(f.read_bytes()).hexdigest()}  {f.name}\n" for f in files), encoding="utf-8")
    return files + [sums], []


def wait_ci(commit, tag):
    """Wait for build.yml of `commit` with gh run watch (WATCH_MINUTES at most). Return (run id, problem)."""
    run_id = None
    for _ in range(12):   # the run appears a few seconds after the push
        r = gh("run", "list", "--commit", commit, "--workflow", "build.yml", "--json", "databaseId,headSha", "--limit", "5")
        try:
            runs = json.loads(r.stdout) if r.returncode == 0 else []
        except ValueError:
            runs = []
        runs = [x for x in runs if x.get("headSha") == commit]
        if runs:
            run_id = str(runs[0]["databaseId"])
            break
        time.sleep(5)
    if run_id is None:
        return None, f"no build.yml run for {commit[:9]} appeared; {recover(tag)}"
    try:
        r = gh("run", "watch", run_id, "--exit-status", timeout=WATCH_MINUTES * 60)
    except subprocess.TimeoutExpired:
        return None, f"build.yml run {run_id} did not finish in {WATCH_MINUTES} minutes; {recover(tag)}"
    if r.returncode != 0:
        return None, f"build.yml run {run_id} failed; fix main, then {recover(tag)}"
    return run_id, None


def release_notes(tag, commit):
    return changelog_section(tag) or f"{tag}: continuous release from main @ {commit[:9]}"


def release_url(tag):
    repo = os.environ.get("NF_REPO", "omniplay-player/omniplay")
    return f"https://github.com/{repo}/releases/tag/{tag}"


def check_runs(commit):
    """(ok, why) for the check runs of `commit`: at least 1, all completed, none failed."""
    repo = os.environ.get("NF_REPO", "omniplay-player/omniplay")
    r = subprocess.run(["gh", "api", "--paginate", f"repos/{repo}/commits/{commit}/check-runs",
                        "--jq", ".check_runs[] | [.name, .status, (.conclusion // \"\")] | @tsv"],
                       cwd=ROOT, capture_output=True, **UTF8)
    if r.returncode != 0:
        return False, f"gh api failed: {r.stderr.strip()}"
    rows = [l.split("\t") for l in r.stdout.splitlines() if l.strip()]
    if not rows:
        return False, "no check runs"
    bad = [f"{n} ({st}/{c or '-'})" for n, st, c in rows if st != "completed" or c not in ("success", "neutral", "skipped")]
    return (not bad), ("not green: " + ", ".join(bad)) if bad else ""


DOC_DIRS = ("docs/", "tasks/", "handoff/")
CI_LOOKBACK = 50


def ci_state(commit):
    """(ok, why): walk back from `commit` to the nearest commit whose check runs are all green.
    Commits after it may change only docs/, tasks/ and handoff/ files. Otherwise `commit` itself needs green CI."""
    revs = git("rev-list", f"--max-count={CI_LOOKBACK}", commit, check=False).split()
    first = ""
    for i, c in enumerate(revs):
        ok, why = check_runs(c)
        if i == 0:
            first = why
        if ok:
            if i == 0:
                return True, ""
            files = git("diff", "--name-only", f"{c}..{commit}", check=False).splitlines()
            code = [f for f in files if not f.startswith(DOC_DIRS)]
            if code:
                return False, f"HEAD not green ({first}); {c[:9]} is green but code changed after it: {', '.join(code[:5])}"
            return True, f"CI-green base {c[:9]}; only docs/tasks/handoff changed after it"
        if not why.startswith("not green") and not why.startswith("no check runs"):
            return False, why   # gh failed: stop, do not guess
    return False, first or "no commit with green CI"


def cmd_status(_):
    print(f"finals: {' '.join(finals()) or '-'}")


def cmd_publish(a):
    v = ver(a[0])
    tag = f"v{v}"
    if git("rev-parse", "--abbrev-ref", "HEAD") != "main":
        die("publish runs on the main tree with main checked out")
    if git("status", "--porcelain", "--untracked-files=no"):
        die("main tree has uncommitted changes")
    commit = git("rev-parse", "--verify", f"{a[1] if len(a) > 1 else 'HEAD'}^{{commit}}")
    if commit != git("rev-parse", "HEAD"):
        die(f"{commit[:9]} is not the tip of main (the version commit goes on the tip)")
    if tag in tags():
        die(f"{tag} already exists")
    last = finals()
    if last and vkey(tag) <= vkey(last[-1]):
        die(f"{tag} is not greater than the latest tag {last[-1]}")
    toml = ROOT / "Cargo.toml"
    cur = re.search(r'(?m)^version = "([^"]*)"', toml.read_text(encoding="utf-8")) if toml.is_file() else None
    if cur:
        core = cur.group(1).removesuffix("-dev")
        if not VER.match(core):
            die(f"Cargo.toml version {cur.group(1)!r} is not X.Y.Z or X.Y.Z-dev")
        # X.Y.Z-dev: X.Y.Z itself may ship (>=). A plain version: the new one must be greater.
        if vkey("v" + v) < vkey("v" + core) or (vkey("v" + v) == vkey("v" + core) and core == cur.group(1)):
            die(f"{v} is not greater than Cargo.toml version {cur.group(1)}" if core == cur.group(1)
                else f"{v} is below Cargo.toml version {cur.group(1)}")
    ok, why = ci_state(commit)
    if not ok:
        die(f"CI of {commit[:9]}: {why}")
    set_version(ROOT, v, "release.py")
    new = git("rev-parse", "HEAD")
    try:
        publish("main")
    except SystemExit:
        print(f"RELEASE STATE version commit {new[:9]} is on local main only, no tag yet. Recover:\n"
              f"  git push origin main\n  git tag -a {tag} -m {tag} {new}\n  git push origin {tag}\n"
              f"  then attach the files: gh release create {tag} ...")
        raise
    git("tag", "-a", tag, "-m", tag, new)
    try:
        publish(tag)
    except SystemExit:
        print(f"RELEASE STATE main is pushed, tag {tag} is local only. Recover: git push origin {tag}\n"
              f"  then attach the files: gh release create {tag} ...")
        raise
    if not PUBLISH:
        print(f"RELEASE PUBLISHED {tag} @ {new[:9]} (CI-checked base {commit[:9]}); (RELEASE_PUBLISH=0: no files)")
        return
    run_id, problem = wait_ci(new, tag)
    if problem:
        print(f"RELEASE STATE {tag} is tagged and pushed, no files attached.")
        die(problem)
    attach_files(v, tag, new, run_id)
    print(f"RELEASE PUBLISHED {tag} @ {new[:9]} (CI-checked base {commit[:9]}); release {release_url(tag)}")


def attach_files(v, tag, commit, run_id=None):
    out = Path(tempfile.mkdtemp(prefix="omniplay-publish-"))
    try:
        files, problems = ci_files(v, commit, out, run_id)
        if problems:
            die("; ".join(problems))
        if not gh_release(tag, release_notes(tag, commit), files):
            die(f"GitHub Release of {tag} failed; {recover(tag)}")
    finally:
        shutil.rmtree(out, ignore_errors=True)


def cmd_attach(a):
    v = ver(a[0])
    tag = f"v{v}"
    if tag not in tags():
        die(f"no tag {tag}")
    commit = git("rev-parse", f"{tag}^{{commit}}")
    if PUBLISH and not tag_triggered(commit):
        print(f"files skipped: {tag} predates tag-triggered CI")
        return
    attach_files(v, tag, commit)
    print(f"RELEASE ATTACHED {tag} @ {commit[:9]}; release {release_url(tag)}")


CMDS = {"status": cmd_status, "publish": cmd_publish, "attach": cmd_attach}

if __name__ == "__main__":
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8", errors=stream.errors)  # errors would reset to strict
    if sys.platform == "win32":
        die("出版只在 Linux 做")
    if len(sys.argv) < 2 or sys.argv[1] not in CMDS or (sys.argv[1] != "status" and len(sys.argv) < 3):
        print(__doc__)
        sys.exit(1)
    CMDS[sys.argv[1]](sys.argv[2:])
