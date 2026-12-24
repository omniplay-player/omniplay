#!/usr/bin/env python3
"""Release lines for omniplay (modeled on oh-my-moda release.sh, local build).

Usage (run from anywhere; operates on the main tree that contains this file):
  release.py status                      read-only: lines, rc/final tags, plan
  release.py cut X.Y.0                   cut release/vX.Y.0 from main once (freezes the line),
                                         revert merges of tasks listed in **排除：** of docs/releases/next.md
  release.py hotfix X.Y.Z                open hotfix/vX.Y.(Z+1) from final tag vX.Y.Z
  release.py pick X.Y.Z <sha>...         cherry-pick -x -m 1 main merges onto the line
  release.py revert X.Y.Z <sha>...       revert commits on the line (exclusion after cut)
  release.py rc X.Y.Z [--local-build]    does not wait: pushes the line head and stops while CI runs on it (exit 2);
                                         CI jobs linux, arch, windows all success -> download omniplay-arch, check
                                         its --version, install, tag vX.Y.Z-rc.N, report. Run again after CI.
                                         --local-build: build and test here, only when the CI binary does not run
                                         here (or build.yml of the commit has no omniplay-arch)
  release.py promote X.Y.Z [--check]     final tag on the latest rc commit when every task is judged and CI built the
                                         Windows exe and zip and the Linux tar.gz for that commit (attached with SHA256SUMS; rc has none);
                                         links ~/.local/bin/omniplay to it.
                                         Tasks: the X.Y.Z row of the version table in next.md (else the rc report)
  release.py abandon X.Y.Z <reason>      give up a line without a final (a newer line ships its tasks);
                                         recorded in docs/releases/abandoned.md, promote skips it

Releases are made on Linux only: on Windows every command is RELEASE FAIL before anything is done.

Env: RELEASE_PUBLISH=0 skips push and GitHub Release (for dry runs on a clone; gh still reads CI).
     OMNIPLAY_RELEASE_ROOT (old name NFPLAY_RELEASE_ROOT) overrides the install root
     (default ~/.local/opt/omniplay) and puts the links in <root>/bin instead of ~/.local/bin.

Install (REQ-CLI-013, 056): omniplay of the CI artifact (--local-build: target/release/omniplay) goes to ~/.local/opt/omniplay/<tag>/omniplay;
rc links ~/.local/bin/omniplay-rc, promote ~/.local/bin/omniplay. nfpoc is not installed.
A build without omniplay (v0.3.x) is refused. Old installs in ~/.local/opt/nfplay/ are not moved or deleted.
The 0.4.0 compatibility shells (nfview, nfview-rc, nfplay, nfplay-rc in ~/.local/bin; TD-ONEBIN-RMSHELL)
are removed at every install: only files with the shell marker line, or links into ~/.local/opt/nfplay/.
Any other file with one of these names is kept, with a warning.

Desktop entry (REQ-CLI-066): rc and promote also install assets/omniplay.desktop to
$XDG_DATA_HOME/applications/ and the 6 PNG icons to $XDG_DATA_HOME/icons/hicolor/<n>x<n>/apps/omniplay.png
(XDG_DATA_HOME unset: <root>/share when the root is overridden, else ~/.local/share). Exec is the
absolute path of the omniplay link. Only these 7 files are written; the caches are updated when
gtk-update-icon-cache or update-desktop-database exists. A build without these files skips this step.
"""
import os
import re
import hashlib
import json
import shutil
import subprocess
import sys
import tarfile
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent          # main tree
WT = ROOT.parent / "wt"                                  # worktrees live next to the main tree
PLAN = ROOT / "docs/releases/next.md"
BACKLOG = ROOT / "tasks/backlog.md"
CHANGELOG = ROOT / "docs/changelog.md"
_ROOT_ENV = os.environ.get("OMNIPLAY_RELEASE_ROOT") or os.environ.get("NFPLAY_RELEASE_ROOT")
INSTALL = Path(_ROOT_ENV) if _ROOT_ENV else Path.home() / ".local/opt/omniplay"
# old install root (v0.3.x and older): links into it are old nfview/nfplay links (removed at install)
OLD_INSTALL = Path(_ROOT_ENV) if _ROOT_ENV else Path.home() / ".local/opt/nfplay"
# links: ~/.local/bin normally, <root>/bin when the root is overridden (dry runs)
LINKS = INSTALL / "bin" if _ROOT_ENV else Path.home() / ".local/bin"
BIN = "omniplay"
OLD_SHELLS = ("nfview", "nfview-rc", "nfplay", "nfplay-rc")
SHELL_MARK = b"\n# Compatibility shell for omniplay"   # 2nd line of the 0.4.0 shells
DESKTOP = "assets/omniplay.desktop"
ICON_SIZES = (16, 32, 48, 64, 128, 256)
EXEC_LINE = "Exec=omniplay\n"                         # placeholder in the repo file
CI_JOBS = ("linux", "arch", "windows")                # build.yml jobs an rc needs (decision 191)
CI_ARTIFACT = "omniplay-arch"
PUBLISH = os.environ.get("RELEASE_PUBLISH", "1") != "0"
VER = re.compile(r"^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$")
TASK = re.compile(r"Merge branch '([A-Za-z0-9][A-Za-z0-9_.-]*)'")
# UTF-8 for files and child processes on every system: reports and the plan are Chinese.
UTF8 = {"encoding": "utf-8", "errors": "replace"}


def git(*a, cwd=ROOT, check=True):
    r = subprocess.run(["git", *a], cwd=cwd, capture_output=True, **UTF8)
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
    m = re.match(r"v(\d+)\.(\d+)\.(\d+)(?:-rc\.(\d+))?$", t)
    if not m:
        return (-1,)
    a, b, c, rc = m.groups()
    return (int(a), int(b), int(c), int(rc) if rc else 1 << 30)


def finals():
    return sorted((t for t in tags() if re.fullmatch(r"v\d+\.\d+\.\d+", t)), key=vkey)


def rcs(v):
    return sorted(tags(f"v{v}-rc.*"), key=vkey)


def branch(v):
    for b in (f"release/v{v}", f"hotfix/v{v}"):
        if git("rev-parse", "--verify", "-q", f"refs/heads/{b}", check=False):
            return b
    return None


def worktree(v, b):
    p = WT / f"{b.replace('/', '-')}" / "netflix-linux-poc"
    if not p.exists():
        p.parent.mkdir(parents=True, exist_ok=True)
        git("worktree", "add", "-q", str(p), b)
    return p


def plan_field(name):
    if not PLAN.exists():
        return []
    m = re.search(rf"^\*\*{name}：\*\*\s*(.*)$", PLAN.read_text(encoding="utf-8"), re.M)
    return m.group(1).split() if m and m.group(1).strip() not in ("", "—", "-") else []


def plan_tasks(v):
    """Tasks of version `v` in the version table of next.md (3rd column), or None without a row.
    Lead decision 109: promote checks only these, not research or tool merges."""
    if not PLAN.exists():
        return None
    for line in PLAN.read_text(encoding="utf-8").splitlines():
        cells = [c.strip() for c in line.split("|")]
        if len(cells) > 4 and cells[1] == v:
            return [t for t in cells[3].split() if t not in ("-", "—")]
    return None


def task_merges(rev, task):
    """Merge commits of `task` on the first-parent chain of rev."""
    out = git("log", "--first-parent", "--merges", "--format=%H %s", rev)
    return [l.split()[0] for l in out.splitlines() if (m := TASK.search(l)) and m.group(1) == task]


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


def check_base(rev, base):
    """Stop before a range is computed when base and rev share no history (decision 116 addendum 9:
    local tags left over from the rewritten history). A base that is not an ancestor but shares
    history (a final with picks, a hotfix final) is valid: the range is still since..rev."""
    if base and subprocess.run(["git", "merge-base", base, rev], cwd=ROOT, capture_output=True).returncode != 0:
        die(f"base {base} shares no history with {rev}: local tags may be stale; "
            "run git fetch --force --tags origin")


def tasks_in(rev, since=None):
    """Task IDs whose merge (or cherry-picked merge) is in rev and not in since."""
    rng = f"{since}..{rev}" if since else rev
    found = []
    for s in git("log", "--first-parent", "--reverse", "--format=%s", rng).splitlines():
        if not (m := TASK.search(s)):
            continue
        if s.startswith('Revert "'):
            if m.group(1) in found:
                found.remove(m.group(1))
        elif m.group(1) not in found:
            found.append(m.group(1))
    return found


def task_report(v, rev, base):
    """(tasks, report lines) of an rc. With a row of v in next.md: the row's tasks (lead decision 109),
    then the merge log and the 2 differences for reference. Without a row: the merge log since base."""
    merged = tasks_in(rev, base)
    since = base or "開始"
    plan = plan_tasks(v)
    j = lambda ts: " ".join(ts) or "-"
    if plan is None:
        return merged, [f"任務（合併紀錄，相對 {since}）：{j(merged)}"]
    return plan, [f"任務（next.md）：{j(plan)}",
                  f"合併紀錄（相對 {since}，只供參考）：{j(merged)}",
                  f"只在 next.md：{j([t for t in plan if t not in merged])}",
                  f"只在合併紀錄：{j([t for t in merged if t not in plan])}"]


def backlog_status(task):
    for line in BACKLOG.read_text(encoding="utf-8").splitlines():
        cells = [c.strip() for c in line.split("|")]
        if len(cells) > 3 and cells[1] == task:
            return cells[3]
    return None


def changelog_section(tag):
    if not CHANGELOG.exists():
        return None
    m = re.search(rf"^## {re.escape(tag)}\s*$(.*?)(?=^## |\Z)", CHANGELOG.read_text(encoding="utf-8"), re.M | re.S)
    return m.group(1).strip() if m else None


def run(cmd, cwd, log):
    """Run cmd, append its output to log line by line; every line goes through tilde_text()
    (the log is committed to the public repo)."""
    with open(log, "a", encoding="utf-8") as f:
        f.write(tilde_text(f"$ {' '.join(cmd)}\n"))
        f.flush()
        p = subprocess.Popen(cmd, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, **UTF8)
        for line in p.stdout:
            f.write(tilde_text(line))
            f.flush()
        return p.wait() == 0


def publish(*refs):
    if not PUBLISH:
        print(f"  (RELEASE_PUBLISH=0: not pushing {' '.join(refs)})")
        return
    git("push", "-q", "origin", *refs)


def gh_release(tag, notes, assets, prerelease):
    if not PUBLISH:
        print(f"  (RELEASE_PUBLISH=0: no GitHub Release for {tag})")
        return
    if not isinstance(assets, (list, tuple)):
        assets = [assets]
    cmd = ["gh", "release", "create", tag, *map(str, assets), "--title", tag, "--notes", notes, "--verify-tag"]
    if prerelease:
        cmd.append("--prerelease")
    r = subprocess.run(cmd, cwd=ROOT, capture_output=True, **UTF8)
    print(f"  GitHub Release: {(r.stdout or r.stderr).strip()}")


# ---- commands -------------------------------------------------------------

def cmd_status(_):
    print(f"finals: {' '.join(finals()) or '-'}")
    lines = sorted({b.split('/v')[1] for b in git("branch", "--format=%(refname:short)", "-l", "release/v*", "hotfix/v*").splitlines() if b}, key=lambda v: vkey('v' + v))
    for v in lines:
        b = branch(v)
        r = rcs(v)
        final = f"v{v}" in tags()
        state = "final" if final else ("rc" if r else "frozen, no rc")
        print(f"line v{v} ({b}) {state}; rcs: {' '.join(r) or '-'}; tip {git('rev-parse', '--short', b)}")
    print(f"plan: version={' '.join(plan_field('版本')) or '-'} exclude={' '.join(plan_field('排除')) or '-'}")
    base = finals()[-1] if finals() else None
    check_base("main", base)
    print(f"open line (main since {base or 'start'}): {' '.join(tasks_in('main', base)) or '-'}")


def cmd_cut(a):
    v = ver(a[0])
    if not v.endswith(".0"):
        die("feature lines are X.Y.0; PATCH is only for hotfix")
    if branch(v):
        die(f"line v{v} already cut (frozen); fixes go in with pick")
    if any(vkey(t) >= vkey(f"v{v}") for t in tags()):
        die(f"v{v} is not newer than existing tags")
    b = f"release/v{v}"
    main = git("rev-parse", "main")
    base = finals()[-1] if finals() else None
    check_base(main, base)
    git("branch", b, main)
    p = worktree(v, b)
    excluded = plan_field("排除")
    for task in excluded:
        for sha in task_merges("main", task):
            git("revert", "--no-edit", "-m", "1", sha, cwd=p)
            print(f"  revert {task} {sha[:9]} (排除)")
    print(f"RELEASE CUT v{v} at main {main[:9]}; worktree {tilde(p)}")
    print(f"  tasks: {' '.join(t for t in tasks_in(b, base) if t not in excluded) or '-'}")


def cmd_hotfix(a):
    v = ver(a[0])
    if f"v{v}" not in tags():
        die(f"no final tag v{v}")
    x, y, z = map(int, v.split("."))
    nv = f"{x}.{y}.{z + 1}"
    if branch(nv) or f"v{nv}" in tags():
        die(f"v{nv} exists")
    b = f"hotfix/v{nv}"
    git("branch", b, f"v{v}")
    print(f"RELEASE HOTFIX v{nv} from v{v}; worktree {tilde(worktree(nv, b))}; next: pick {nv} <main merge sha>")


def cmd_pick(a):
    v = ver(a[0])
    b = branch(v) or die(f"no line v{v}")
    p = worktree(v, b)
    for sha in a[1:]:
        full = git("rev-parse", sha)
        r = subprocess.run(["git", "merge-base", "--is-ancestor", full, "main"], cwd=ROOT)
        if r.returncode != 0:
            die(f"{sha} is not on main (fix main first, then pick)")
        parents = git("rev-list", "--parents", "-n1", full).split()[1:]
        args = ["cherry-pick", "-x"] + (["-m", "1"] if len(parents) > 1 else []) + [full]
        r = subprocess.run(["git", *args], cwd=p, capture_output=True, **UTF8)
        if r.returncode != 0:
            subprocess.run(["git", "cherry-pick", "--abort"], cwd=p)
            die(f"cherry-pick {sha} conflicts on {b}; write handoff/RELEASE-fail-v{v}-pick-triage.md")
        print(f"  picked {sha[:9]} -> {git('rev-parse', '--short', 'HEAD', cwd=p)}")


def cmd_revert(a):
    v = ver(a[0])
    b = branch(v) or die(f"no line v{v}")
    p = worktree(v, b)
    for sha in a[1:]:
        full = git("rev-parse", sha)
        parents = git("rev-list", "--parents", "-n1", full).split()[1:]
        git("revert", "--no-edit", *(["-m", "1"] if len(parents) > 1 else []), full, cwd=p)
        print(f"  reverted {sha[:9]}")


def gh_json(*a):
    r = subprocess.run(["gh", *a], cwd=ROOT, capture_output=True, **UTF8)
    try:
        if r.returncode == 0:
            return json.loads(r.stdout)
    except ValueError:
        pass
    die(f"gh {' '.join(a[:2])} failed (exit {r.returncode}): {tilde_text(r.stderr.strip())}")


def ci_state(commit):
    """("pass" | "wait" | "fail" | "none", run, jobs that are not success) of build.yml on `commit`.
    pull_request runs are left out: they build a merge commit, not `commit`."""
    runs = gh_json("run", "list", "--commit", commit, "--workflow", "build.yml",
                   "--json", "databaseId,headSha,event,status,url", "--limit", "20")
    found = {}
    for x in runs:
        if x["headSha"] != commit or x["event"] == "pull_request":
            continue
        jobs = {j["name"]: j for j in gh_json("run", "view", str(x["databaseId"]), "--json", "jobs")["jobs"]}
        bad, pending = [], False
        for name in CI_JOBS:
            j = jobs.get(name)
            if j and j["status"] == "completed":
                if j["conclusion"] != "success":
                    bad.append(f"{name}={j['conclusion']}")
            elif x["status"] == "completed":
                bad.append(f"{name}=missing")
            else:
                pending = True
        found.setdefault("fail" if bad else "wait" if pending else "pass", (x, bad))
    for state in ("pass", "wait", "fail"):
        if state in found:
            return (state, *found[state])
    return "none", None, []


def rc_wait(commit, hint):
    print(f"CI 在 {commit[:9]} 上執行，通過後再執行 rc")
    print(f"  {hint}")
    sys.exit(2)


def ci_gate(b, tag, head):
    """The CI run of `head` with every job of CI_JOBS success. Else: push `b` or wait (exit 2),
    or write the triage file (failed CI). Never waits for CI itself."""
    # only release/v* (and main) pushes start build.yml; a hotfix line needs a dispatch
    start = f"gh workflow run build.yml --ref {b}"
    watch = f"gh run list --commit {head}; gh run watch <run id>" if b.startswith("release/") else start
    remote = git("ls-remote", "origin", f"refs/heads/{b}").split()
    if remote[:1] != [head]:
        publish(b)
        rc_wait(head, watch)
    state, ci, bad = ci_state(head)
    if state == "none":
        rc_wait(head, f"no run yet; if `gh run list --commit {head}` stays empty: {start}")
    if state == "wait":
        rc_wait(head, f"gh run watch {ci['databaseId']}")
    if state == "fail":
        triage(tag, b, head, f"**CI：** {ci['url']}（{' '.join(bad)}）", "CI 失敗")
        die(f"CI failed on {b} @ {head[:9]} ({' '.join(bad)}): {ci['url']}; triage {tilde(triage_path(tag))}")
    return ci


def triage_path(tag):
    return ROOT / f"handoff/RELEASE-fail-{tag}-triage.md"


def triage(tag, b, head, evidence, what):
    fail = triage_path(tag)
    fail.parent.mkdir(parents=True, exist_ok=True)
    fail.write_text(
        f"**Task ID:** RELEASE-fail-{tag}\n**Assignee:** triage\n**Line:** {b} @ {head}\n"
        f"{evidence}\n**Background:** release.py rc 的 {what}。修正先進 main，再由 platform pick 到本線重出 rc。\n\n## Reply\n", encoding="utf-8")


def ci_binary(ci, out):
    """omniplay of the CI artifact of run `ci`, downloaded into `out` and made executable."""
    run_id = str(ci["databaseId"])
    r = subprocess.run(["gh", "run", "download", run_id, "-n", CI_ARTIFACT, "-D", str(out)],
                       cwd=ROOT, capture_output=True, **UTF8)
    found = [f for f in out.rglob(BIN) if f.is_file()]
    if r.returncode != 0 or len(found) != 1:
        die(f"no {CI_ARTIFACT} from run {run_id} (expired after 7 days?): {tilde_text(r.stderr.strip())}; "
            f"fix: gh run rerun {run_id}, wait for success, run rc again")
    found[0].chmod(0o755)   # artifacts do not keep the mode
    return found[0]


def version_error(binary, head):
    """None when `binary --version` runs here and names `head`; the error text when it does not run.
    Another commit stops the release."""
    try:
        r = subprocess.run([str(binary), "--version"], capture_output=True, timeout=60, **UTF8)
    except (OSError, subprocess.TimeoutExpired) as e:
        return " ".join(str(e).split())
    if r.returncode != 0:
        return f"exit {r.returncode}: {' '.join(r.stderr.split())}"
    m = re.search(r"\(([0-9a-f]{8,})\)", r.stdout)
    if not m or not head.startswith(m.group(1)):
        die(f"CI binary is not commit {head[:9]}: --version printed {r.stdout.strip()!r}")
    return None


def local_build(p, b, head, tag, reason):
    """Build and test on the line here; return (build dir, the build／test text of the report)."""
    reason = tilde_text(reason)
    log = ROOT / f"docs/releases/{tag}.log"
    log.parent.mkdir(parents=True, exist_ok=True)
    log.write_text(f"# {tag} build log, {b} @ {head}\n# 本機建置：{reason}\n", encoding="utf-8")
    ok = run(["cargo", "build", "--release", "--locked", "--bins"], p, log) and run(["cargo", "test", "--release", "--locked", "--no-fail-fast"], p, log)
    if not ok:
        triage(tag, b, head, f"**Log:** {tilde(log)}", "build 或 test 失敗")
        die(f"build/test failed on {b} @ {head[:9]}; log {tilde(log)}; triage {tilde(triage_path(tag))}")
    return p / "target/release", f"本機建置（{reason}），log `docs/releases/{tag}.log`"


def rc_build(p, b, head, tag, local, out):
    """(dir with omniplay, build／test text): the CI artifact, or a local build with --local-build."""
    v = tag[1:].split("-")[0]
    if CI_ARTIFACT not in git("show", f"{head}:.github/workflows/build.yml", check=False):
        reason = f"commit {head[:9]} 的 build.yml 沒有 {CI_ARTIFACT}"
        if not local:
            die(f"build.yml at {head[:9]} has no {CI_ARTIFACT}; use: rc {v} --local-build")
        return local_build(p, b, head, tag, reason)
    ci = ci_gate(b, tag, head)
    binary = ci_binary(ci, out)
    error = version_error(binary, head)
    if local:
        if not error:
            die("--local-build refused: the CI binary runs here; run rc without it")
        return local_build(p, b, head, tag, f"CI 執行檔在本機不能執行：{error}")
    if error:
        die(f"CI binary does not run here: {tilde_text(error)}; only in this case: rc {v} --local-build")
    return binary.parent, f"CI（{ci['url']}）"


def cmd_rc(a):
    v = ver(a[0])
    if a[1:] not in ([], ["--local-build"]):
        die(f"unknown rc argument: {' '.join(a[1:])}")
    b = branch(v) or die(f"no line v{v}; cut it first")
    if f"v{v}" in tags():
        die(f"v{v} is already final")
    p = worktree(v, b)
    head = git("rev-parse", "HEAD", cwd=p)
    prev = rcs(v)
    if prev and git("rev-parse", f"{prev[-1]}^{{commit}}") == head:
        die(f"nothing new on {b} since {prev[-1]}")
    n = int(prev[-1].rsplit(".", 1)[1]) + 1 if prev else 1
    tag = f"v{v}-rc.{n}"
    base = finals()[-1] if finals() else None
    check_base(head, base)   # before push, install and tag: a failed check leaves no half rc
    tasks, task_lines = task_report(v, head, base)
    with tempfile.TemporaryDirectory(prefix="omniplay-rc-") as tmp:
        build_dir, built = rc_build(p, b, head, tag, "--local-build" in a, Path(tmp))
        dest = install(tag, build_dir)
    links = link(dest, "-rc")
    install_desktop(lambda rel: (p / rel).read_bytes())
    git("tag", "-a", tag, "-m", f"{tag}", head)
    report = ROOT / f"docs/releases/{tag}.md"
    report.parent.mkdir(parents=True, exist_ok=True)
    report.write_text(
        f"# {tag}\n\n- 線：{b}\n- commit：{head}\n- build／test：PASS，{built}\n"
        f"- 安裝：`{tilde(dest)}`，{'、'.join(f'`{tilde(LINKS / n)}`' for n in links)} 指向這版\n"
        + "".join(f"- {line}\n" for line in task_lines) + f"- 時間：{time.strftime('%Y-%m-%d %H:%M:%S %z')}\n", encoding="utf-8")
    asset = tarball(tag, dest)
    publish(b, tag)
    notes = f"Release candidate {tag}.\n\n" + "".join(f"- {line}\n" for line in task_lines)
    gh_release(tag, changelog_section(tag) or notes, asset, True)
    print(f"RELEASE RC {tag} @ {head[:9]}; installed {tilde(dest)}; report {tilde(report)}")
    print(f"  tasks: {' '.join(tasks) or '-'}  (qa: test with {tilde(LINKS / links[0])}, write **版本：** {tag} in docs/qa/<ID>.md)")


def install(tag, build):
    """Copy omniplay of `build` (a target/release dir) to <root>/<tag>/; return that dir."""
    if not (build / BIN).is_file():
        die(f"{tilde(build / BIN)} missing (builds without omniplay, v0.3.x, are no longer installed)")
    dest = INSTALL / tag
    dest.mkdir(parents=True, exist_ok=True)
    shutil.copy2(build / BIN, dest / BIN)
    return dest


def replace(path):
    """Remove path (a link or file) so a write never goes through an old symlink into an install dir."""
    if path.is_symlink() or path.exists():
        path.unlink()


def old_shell(path):
    """True when path is a 0.4.0 compatibility shell or a link into the old install root."""
    if path.is_symlink():
        return Path(os.readlink(path)).is_relative_to(OLD_INSTALL)
    if not path.is_file():
        return False
    with open(path, "rb") as f:
        return SHELL_MARK in f.read(4096)


def remove_old_shells():
    """Remove the 0.4.0 compatibility shells (TD-ONEBIN-RMSHELL); return the removed names.
    A file of the same name that release.py did not write is kept, with a warning."""
    removed = []
    for n in OLD_SHELLS:
        p = LINKS / n
        if not (p.is_symlink() or p.exists()):
            continue
        if old_shell(p):
            p.unlink()
            removed.append(n)
        else:
            print(f"  WARN {tilde(p)} is not a compatibility shell of release.py; kept")
    return removed


def link(dest, suffix):
    """Point omniplay<suffix> ("-rc", or "" for a final) at dest/omniplay; return the link names.
    Also removes the old compatibility shells."""
    LINKS.mkdir(parents=True, exist_ok=True)
    replace(LINKS / f"{BIN}{suffix}")
    (LINKS / f"{BIN}{suffix}").symlink_to(dest / BIN)
    removed = remove_old_shells()
    if removed:
        print(f"  removed old shells: {' '.join(removed)}")
    return [f"{BIN}{suffix}"]


def git_bytes(obj):
    """Content of a git object (`<rev>:<path>`) of the main tree; FileNotFoundError when missing."""
    r = subprocess.run(["git", "cat-file", "blob", obj], cwd=ROOT, capture_output=True)
    if r.returncode:
        raise FileNotFoundError(obj)
    return r.stdout


def data_home():
    """$XDG_DATA_HOME; unset: <root>/share when the root is overridden (dry runs), else ~/.local/share."""
    x = os.environ.get("XDG_DATA_HOME")
    if x:
        return Path(x)
    return INSTALL / "share" if _ROOT_ENV else Path.home() / ".local/share"


def desktop_exec(path):
    """Exec value for path (Desktop Entry spec: quote when it has a space; no other reserved characters)."""
    s = str(path)
    if any(c in s for c in '"`$\\\t\n'):
        die(f"install path {tilde(s)} has a character the desktop entry cannot quote")
    return f'"{s}"' if " " in s else s


def install_desktop(read):
    """Install the desktop entry and the 6 icons (REQ-CLI-066) from `read(<repo path>) -> bytes`.
    Writes only these 7 files; return their paths ([] when the build has no desktop entry)."""
    try:
        entry = read(DESKTOP).decode()
        icons = {n: read(f"assets/icons/omniplay-{n}.png") for n in ICON_SIZES}
    except FileNotFoundError:
        print("  desktop entry: none in this build; skipped")
        return []
    if entry.count(EXEC_LINE) != 1:
        die(f"{DESKTOP}: needs exactly one line {EXEC_LINE.strip()}")
    entry = entry.replace(EXEC_LINE, f"Exec={desktop_exec(LINKS / BIN)}\n")
    data = data_home()
    files = {data / "applications/omniplay.desktop": entry.encode()}
    files |= {data / f"icons/hicolor/{n}x{n}/apps/omniplay.png": b for n, b in icons.items()}
    for path, b in files.items():
        path.parent.mkdir(parents=True, exist_ok=True)
        replace(path)
        path.write_bytes(b)
    for tool, args in (("gtk-update-icon-cache", ["-q", "-t", "-f", data / "icons/hicolor"]),
                       ("update-desktop-database", ["-q", data / "applications"])):
        exe = shutil.which(tool)
        if exe and subprocess.run([exe, *map(str, args)]).returncode:
            print(f"  WARN {tool} failed (not an install error)")
    print(f"  desktop entry: {len(files)} files in {tilde(data)}")
    return list(files)


def rc_dir(rc):
    """Install dir of an rc tag."""
    if (INSTALL / rc / BIN).is_file():
        return INSTALL / rc
    die(f"rc {rc} is not installed in {tilde(INSTALL)}")


def ci_assets(v, commit, out):
    """Fetch the Windows exe and zip and the Linux tar.gz built by CI for `commit`; write
    omniplay-windows-<v>.exe/.zip, omniplay-linux-x86_64-ubuntu-<v>.tar.gz and SHA256SUMS into `out`.
    Return (file paths, problems). Only downloads (X1-WIN-RELEASE-EXE, TD-LINUX-PKG)."""
    fix = f"fix: gh workflow run build.yml --ref v{v}-rc.N (rc tag), wait for success, run promote again"
    names = [f"omniplay-windows-{v}.exe", f"omniplay-windows-{v}.zip", f"omniplay-linux-x86_64-ubuntu-{v}.tar.gz"]
    if not PUBLISH:
        return [out / n for n in names] + [out / "SHA256SUMS"], []

    def gh(*a):
        return subprocess.run(["gh", *a], cwd=ROOT, capture_output=True, **UTF8)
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
    r = gh("run", "download", run_id, "-n", "omniplay-windows", "-n", "omniplay-windows-zip", "-n", "omniplay-linux-tar", "-D", str(dl))
    if r.returncode != 0:
        return [], [f"artifact download from run {run_id} failed (expired after 7 days?); {fix}"]
    exe = dl / "omniplay-windows" / "omniplay.exe"
    zips = list((dl / "omniplay-windows-zip").glob("*.zip"))
    tars = list((dl / "omniplay-linux-tar").glob("*.tar.gz"))
    if not exe.is_file() or len(zips) != 1 or len(tars) != 1:
        return [], [f"run {run_id}: expected omniplay.exe, 1 zip and 1 tar.gz in the artifacts; {fix}"]
    files = [out / n for n in names]
    for src, dst in zip((exe, zips[0], tars[0]), files):
        shutil.copy2(src, dst)
    sums = out / "SHA256SUMS"
    sums.write_text("".join(f"{hashlib.sha256(f.read_bytes()).hexdigest()}  {f.name}\n" for f in files), encoding="utf-8")
    return files + [sums], []


def tarball(tag, dest):
    out = dest.parent / f"omniplay-{tag}-x86_64-linux.tar.gz"
    with tarfile.open(out, "w:gz") as t:
        t.add(dest / BIN, arcname=BIN)
    return out


ABANDONED = ROOT / "docs/releases/abandoned.md"


def abandoned():
    return set(re.findall(r"^\| (v\d+\.\d+\.\d+) \|", ABANDONED.read_text(encoding="utf-8"), re.M)) if ABANDONED.exists() else set()


def cmd_abandon(a):
    v = ver(a[0])
    reason = " ".join(a[1:]).strip()
    if not reason:
        die("abandon needs a reason")
    if f"v{v}" in tags():
        die(f"v{v} is already final")
    if f"v{v}" in abandoned():
        die(f"v{v} already abandoned")
    if not ABANDONED.exists():
        ABANDONED.write_text("# 放棄的版號線\n\n不出正式版的版號線。任務由較新的版號線出貨。\n\n| 版號 | 時間 | 原因 |\n|---|---|---|\n", encoding="utf-8")
    with open(ABANDONED, "a", encoding="utf-8") as f:
        f.write(f"| v{v} | {time.strftime('%Y-%m-%d %H:%M')} | {reason} |\n")
    print(f"RELEASE ABANDONED v{v}; commit {ABANDONED.relative_to(ROOT)}")


def cmd_promote(a):
    v = ver(a[0])
    check = "--check" in a
    if f"v{v}" in tags():
        die(f"v{v} already final")
    r = rcs(v)
    if not r:
        die(f"no rc for v{v}")
    rc = r[-1]
    older = [x for x in git("branch", "--format=%(refname:short)", "-l", "release/v*").splitlines()
             if vkey("v" + x.split("/v")[1]) < vkey(f"v{v}") and f"v{x.split('/v')[1]}" not in tags()
             and f"v{x.split('/v')[1]}" not in abandoned()]
    if older:
        die(f"older line not final yet: {' '.join(older)} (promote in order, or abandon it)")
    tasks = plan_tasks(v)
    if tasks is None:
        report = (ROOT / f"docs/releases/{rc}.md")
        tasks = re.search(r"^- 任務（.*?）：(.*)$", report.read_text(encoding="utf-8"), re.M).group(1).split() if report.exists() else []
        tasks = [t for t in tasks if t != "-"]
    waits = []
    for t in tasks:
        st = backlog_status(t)
        qa = ROOT / f"docs/qa/{t}.md"
        if st not in ("Done", "Redo"):
            waits.append(f"{t} backlog={st}")
        elif not qa.exists() or f"**版本：** {rc}" not in qa.read_text(encoding="utf-8"):
            waits.append(f"{t} qa report has no **版本：** {rc}")
    if not changelog_section(f"v{v}"):
        waits.append(f"docs/changelog.md has no ## v{v}")
    commit = git("rev-parse", f"{rc}^{{commit}}")
    out = Path(tempfile.mkdtemp(prefix="omniplay-promote-"))
    try:
        win, problems = ci_assets(v, commit, out)
        waits += problems
        if waits:
            print(f"PROMOTE WAIT v{v} ({rc}):")
            for w in waits:
                print(f"  WAIT {w}")
            sys.exit(2)
        if check:
            print(f"PROMOTE READY v{v} on {rc}")
            if not PUBLISH:
                print(f"  (RELEASE_PUBLISH=0) would attach: {' '.join(f.name for f in win)}")
            return
        finish_promote(v, rc, commit, win)
    finally:
        shutil.rmtree(out, ignore_errors=True)


def finish_promote(v, rc, commit, win):
    dest = rc_dir(rc)
    git("tag", "-a", f"v{v}", "-m", f"v{v}", commit)
    asset = tarball(f"v{v}", dest)
    links = link(dest, "")
    install_desktop(lambda rel: git_bytes(f"{commit}:{rel}"))
    publish(f"v{v}")
    if not PUBLISH:
        print(f"  (RELEASE_PUBLISH=0) would attach: {asset.name} {' '.join(f.name for f in win)}")
    gh_release(f"v{v}", changelog_section(f"v{v}"), [asset, *win], False)
    print(f"RELEASE FINAL v{v} @ {commit[:9]} (same commit as {rc})" + (f"; links {' '.join(links)} -> {tilde(dest)}" if links else ""))


CMDS = {"status": cmd_status, "cut": cmd_cut, "hotfix": cmd_hotfix, "pick": cmd_pick,
        "revert": cmd_revert, "rc": cmd_rc, "promote": cmd_promote,
        "abandon": cmd_abandon}

if __name__ == "__main__":
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8", errors=stream.errors)  # errors would reset to strict
    if sys.platform == "win32":
        die("出版只在 Linux 做")
    if len(sys.argv) < 2 or sys.argv[1] not in CMDS or (sys.argv[1] != "status" and len(sys.argv) < 3):
        print(__doc__)
        sys.exit(1)
    CMDS[sys.argv[1]](sys.argv[2:])
