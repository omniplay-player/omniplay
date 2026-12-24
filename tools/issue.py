#!/usr/bin/env python3
"""Work orders as GitHub issues and PRs (see docs/workflow/issues.md).

  issue.py open <TaskID> --title T --role R --body-file F|- [--flag X]   -> prints issue number
  issue.py comment <N> --role R --body-file F|- [--notify R2] [--status S] [--flag X] [--unflag X]
  flags (agent:X): hold = do not dispatch, urgent = jump the queue (+1 swe slot), await-user = needs the user
  issue.py view <N>
  issue.py find <TaskID>
  issue.py pr <N> --role swe --body-file F|- [--notify platform|lead]  (default platform; run inside the task worktree)
  issue.py review <PR> PASS|FAIL --body-file F|-                  (notifies lead)
  issue.py merge <PR> [--force|--update]                           (platform only; CI first, decision 191)
"""
import argparse
import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent           # main tree
REPO = os.environ.get("NF_REPO", "wusung/omniplay")
sys.path.insert(0, str(ROOT / "tools/hooks"))  # python -I leaves it out
from notify_roles import override

# $NF_ROLES_FILE only changes panes of the repo's roles; a bad file or value leaves the repo's pane.
ROLES = override(json.loads((ROOT / "tools/hooks/roles.json").read_text(encoding="utf-8")))
STATUSES = ("pending", "in-progress", "review", "merged", "done", "redo")
FLAGS = ("hold", "urgent", "await-user")
LABEL_COLORS = {"role": "1d76db", "status": "0e8a16", "agent": "d93f0b"}
SECRET = re.compile(r"(NetflixId|SecureNetflixId|nfvdid)\s*[=:]\s*\"?[A-Za-z0-9%._-]{16,}"
                    r"|-----BEGIN [A-Z ]*PRIVATE KEY-----", re.I)


# Decision 116 addendum 8: the repo is public, so no text sent to GitHub may hold a local home
# directory or a scratchpad path. One check for every send; no rewrite, no override flag.
# A path inside a URL or a relative path (example.com/home/x, ./home/x, ~/home/x) is not a local path.
# Windows (decision 150): C:\Users\<name> or C:/Users/<name>, any drive and case; it covers the Claude Code
# scratchpad under AppData\Local\Temp. Unexpanded %APPDATA%\x is not a local path.
UNIX_BEFORE = r"(?<![A-Za-z0-9_.~-])"
# After "/" only a URL path is let through (example.com/C:/Users/x); file:///C:/... and \\?\C:\... are blocked.
WIN_BEFORE = r"(?<![A-Za-z0-9_.~-])(?<![A-Za-z0-9_.~-]/)"
LOCAL_PATH = re.compile(UNIX_BEFORE + r"(?:/home/[^/\s]+|/tmp/claude-)"
                        + "|" + WIN_BEFORE + r"(?i:[A-Z]:[\\/]Users[\\/][^\\/\s]+)")


def own_path(name, before, flags=0):
    """The value of env var `name` as a pattern; \\ and / match each other. None when unset or a bare root."""
    value = os.environ.get(name, "").rstrip("/\\")
    if not re.search(r"[\\/][^\\/]", value):
        return None
    body = r"[\\/]".join(re.escape(p) for p in re.split(r"[\\/]", value))
    return re.compile(before + body + r"(?![A-Za-z0-9_.-])", flags)


def check_local_paths(text, what="body"):
    owns = [p for p in (own_path("HOME", UNIX_BEFORE), own_path("USERPROFILE", WIN_BEFORE, re.I)) if p]
    for i, line in enumerate(text.splitlines(), 1):
        if LOCAL_PATH.search(line) or any(p.search(line) for p in owns):
            print(f"issue.py: {what} has local path (line {i}): use ~/ or a file name", file=sys.stderr)
            sys.exit(1)
    return text


# UTF-8 on every OS for files, child processes and std streams: the Windows default code page is not
# UTF-8 (#461, #481). A stray non-UTF-8 byte from a child is replaced, not fatal.
UTF8 = {"encoding": "utf-8", "errors": "replace"}


def die(msg):
    print(f"ISSUE FAIL {msg}")
    sys.exit(1)


def run(cmd, cwd=None, check=True, inp=None):
    r = subprocess.run(cmd, cwd=cwd or ROOT, capture_output=True, input=inp, **UTF8)
    if check and r.returncode != 0:
        die(f"{' '.join(cmd[:4])}: {(r.stderr or r.stdout).strip()[:500]}")
    return r.stdout.strip()


def gh(*a, **kw):
    for flag, what in (("--body", "body"), ("--title", "title")):
        for i, x in enumerate(a[:-1]):
            if x == flag:
                check_local_paths(a[i + 1], what)
    return run(["gh", *a, "-R", REPO], **kw)


def body_of(path):
    if path == "-":
        if hasattr(sys.stdin, "reconfigure"):
            sys.stdin.reconfigure(encoding="utf-8")
        text = sys.stdin.read()
    else:
        text = Path(path).read_text(encoding="utf-8")
    if not text.strip():
        die("empty body")
    if SECRET.search(text):
        die("body looks like it contains a credential or private key; not sent")
    return check_local_paths(text)


def ensure_label(name):
    kind = name.split(":")[0]
    run(["gh", "label", "create", name, "-R", REPO, "--color", LABEL_COLORS.get(kind, "cccccc"), "--force"], check=False)


def set_labels(n, role=None, status=None, pr=False):
    cur = json.loads(gh("pr" if pr else "issue", "view", str(n), "--json", "labels"))["labels"]
    rm = [l["name"] for l in cur if (role and l["name"].startswith("role:")) or (status and l["name"].startswith("status:"))]
    add = ([f"role:{role}"] if role else []) + ([f"status:{status}"] if status else [])
    for a in add:
        ensure_label(a)
    args = ["issue", "edit", str(n)]
    for a in add:
        args += ["--add-label", a]
    for r in rm:
        if r not in add:
            args += ["--remove-label", r]
    if len(args) > 3:
        gh(*args)


def set_flags(n, add=(), rm=()):
    for f in list(add) + list(rm):
        if f not in FLAGS:
            die(f"flag must be one of {FLAGS}")
    args = ["issue", "edit", str(n)]
    for f in add:
        ensure_label(f"agent:{f}")
        args += ["--add-label", f"agent:{f}"]
    for f in rm:
        args += ["--remove-label", f"agent:{f}"]
    if len(args) > 3:
        gh(*args)


def notify(role, text):
    pane = ROLES.get(role)
    if not pane:
        die(f"unknown role to notify: {role} (roles.json: {', '.join(ROLES)})")
    subprocess.run(["herdr", "agent", "prompt", pane, text], capture_output=True, timeout=15)
    print(f"  notified {role} ({pane})")


def task_of(n):
    title = json.loads(gh("issue", "view", str(n), "--json", "title"))["title"]
    m = re.match(r"\[([^\]]+)\]", title)
    return m.group(1) if m else None


# ---- commands -------------------------------------------------------------

def c_open(a):
    if a.status not in STATUSES:
        die(f"status must be one of {STATUSES}")
    title = check_local_paths(f"[{a.task}] {a.title}", "title")
    body = body_of(a.body_file)
    if c_find_num(a.task):
        die(f"issue for {a.task} already exists: #{c_find_num(a.task)}")
    if bad := [f for f in a.flag if f not in FLAGS]:
        die(f"flag must be one of {FLAGS}: {bad}")
    for l in (f"role:{a.role}", f"status:{a.status}"):
        ensure_label(l)
    url = gh("issue", "create", "--title", title, "--body", body,
             "--label", f"role:{a.role}", "--label", f"status:{a.status}")
    n = url.rsplit("/", 1)[1]
    set_flags(n, add=a.flag)
    print(n)


def c_comment(a):
    body = body_of(a.body_file)
    if bad := [f for f in a.flag + a.unflag if f not in FLAGS]:
        die(f"flag must be one of {FLAGS}: {bad}")
    gh("issue", "comment", str(a.n), "--body", f"【{a.role}】\n\n{body}")
    if a.status:
        if a.status not in STATUSES:
            die(f"status must be one of {STATUSES}")
        set_labels(a.n, status=a.status)
    set_flags(a.n, add=a.flag, rm=a.unflag)
    print(f"commented on #{a.n}")
    if a.notify:
        notify(a.notify, f"issue #{a.n}（{task_of(a.n)}）{a.role} 更新：{body.strip().splitlines()[0][:120]}。請執行 issue #{a.n}")


def c_view(a):
    """The issue body and every comment. Read as JSON: `gh issue view --comments` prints only the comments
    when its output is not a terminal (#486)."""
    i = json.loads(gh("issue", "view", str(a.n), "--json", "number,title,state,author,labels,body,comments"))
    login = lambda x: (x.get("author") or {}).get("login") or "?"
    text = lambda x: (x.get("body") or "").replace("\r\n", "\n").rstrip()
    out = [f"title:\t{i['title']}", f"state:\t{i['state']}", f"author:\t{login(i)}",
           f"labels:\t{', '.join(l['name'] for l in i['labels'])}", f"number:\t{i['number']}", "--", text(i)]
    for c in i["comments"]:
        out += ["", f"comment:\t{login(c)}\t{c.get('createdAt', '')}", "--", text(c)]
    print("\n".join(out))


def c_find_num(task):
    out = json.loads(gh("issue", "list", "--state", "all", "--search", f"\"[{task}]\" in:title", "--json", "number,title"))
    for i in out:
        if i["title"].startswith(f"[{task}]"):
            return i["number"]
    return None


def c_find(a):
    n = c_find_num(a.task)
    if not n:
        die(f"no issue for {a.task}")
    print(n)


def c_pr(a):
    body = body_of(a.body_file)
    task = task_of(a.n)
    cwd = Path.cwd()
    branch = run(["git", "rev-parse", "--abbrev-ref", "HEAD"], cwd=cwd)
    if branch in ("main", "HEAD") or not branch.startswith(task or "\0"):
        die(f"run inside the task worktree (branch {branch!r}, task {task})")
    if run(["git", "status", "--porcelain", "--untracked-files=no"], cwd=cwd):
        die("uncommitted changes in the worktree; commit first")
    run(["git", "push", "-q", "-u", "origin", branch], cwd=cwd)
    existing = json.loads(gh("pr", "list", "--head", branch, "--state", "open", "--json", "number,url"))
    if existing:
        pr = existing[0]["number"]
        gh("pr", "comment", str(pr), "--body", f"【{a.role}】更新\n\n{body}")
    else:
        url = gh("pr", "create", "--base", "main", "--head", branch, "--title", f"[{task}] " +
                 json.loads(gh("issue", "view", str(a.n), "--json", "title"))["title"].split("] ", 1)[-1],
                 "--body", f"【{a.role}】\n\n{body}\n\nCloses #{a.n}")
        pr = int(url.rsplit("/", 1)[1])
    set_labels(a.n, role="review", status="review")
    print(f"PR #{pr} for issue #{a.n} ({branch})")
    if a.notify:
        notify(a.notify, f"issue #{a.n}（{task}）PR #{pr} 已送審。" + ("請安排 review" if a.notify == "lead" else "請處理（重審比對或合併）"))


def c_review(a):
    body = body_of(a.body_file)
    if a.verdict not in ("PASS", "FAIL"):
        die("verdict must be PASS or FAIL")
    head = json.loads(gh("pr", "view", str(a.pr), "--json", "headRefOid"))["headRefOid"]
    gh("pr", "comment", str(a.pr), "--body", f"【review】\n\n**Review：** {a.verdict}\n**Head：** {head}\n\n{body}")
    print(f"review {a.verdict} on PR #{a.pr} @ {head[:9]}")
    notify("lead", f"PR #{a.pr} review {a.verdict}（head {head[:9]}）。見 gh pr view {a.pr} --comments")


def latest_review(pr):
    comments = json.loads(gh("pr", "view", str(pr), "--json", "comments,headRefOid"))
    head = comments["headRefOid"]
    for c in reversed(comments["comments"]):
        m = re.search(r"\*\*Review：\*\* (PASS|FAIL)\s*\n\*\*Head：\*\* ([0-9a-f]{40})", c["body"])
        if m:
            return m.group(1), m.group(2), head
    return None, None, head


def ci_failure(pr, head, windows=False):
    """Decision 153 and 191 (autoflow 4.4): the merge needs the `linux` check, and the `windows` check when the
    diff touches WINDOWS_PATHS, to pass on the PR's current head. Read from one `gh pr view` call, so the checks
    belong to the head it returns. Returns None when it passed, else the reason. --force does not skip this."""
    info = json.loads(gh("pr", "view", str(pr), "--json", "headRefOid,statusCheckRollup"))
    if info["headRefOid"] != head:
        return f"PR #{pr} head {info['headRefOid'][:9]} changed while checking {head[:9]}; run merge again"
    for name in ("linux", "windows") if windows else ("linux",):
        runs = [c for c in info.get("statusCheckRollup") or [] if c.get("__typename") == "CheckRun" and c.get("name") == name]
        if not runs:
            return f"PR #{pr} head {head[:9]} has no {name} check; push the branch and wait for CI"
        running = [c.get("status") or "NONE" for c in runs if c.get("status") != "COMPLETED"]
        if running:
            return f"PR #{pr} head {head[:9]}: {name} check is {running[0]}; 等 CI (wait for CI) and merge again"
        bad = [c.get("conclusion") or "NONE" for c in runs if c.get("conclusion") != "SUCCESS"]
        if bad:
            return f"PR #{pr} head {head[:9]}: {name} check {bad[0]}; fix it and push again"
    return None


EXTRA_OK_DIRS = ("docs/", "tasks/", "handoff/")
WINDOWS_PATHS = ("src/platform/windows/", ".github/workflows/")
# Autoflow 4.4 point 4: a PR that touches play, decode or CDM code gets tools/regress.sh on this machine.
REGRESS_PATHS = ("src/engine", "src/cdm", "src/decode", "src/audio", "src/video", "src/testcontent.rs")


def git_ok(*args, cwd=None):
    return subprocess.run(["git", *args], cwd=cwd or ROOT, capture_output=True, **UTF8).returncode == 0


def head_ok_after_review(reviewed, head):
    """Autoflow 4.4: the head is the reviewed head, or the reviewed head plus one merge of origin/main whose tree is
    exactly the clean merge (no conflict resolution, nothing else added)."""
    if head == reviewed:
        return True
    parts = run(["git", "rev-list", "--parents", "-n", "1", head], check=False).split()
    if len(parts) != 3 or parts[1] != reviewed or not git_ok("merge-base", "--is-ancestor", parts[2], "origin/main"):
        return False
    r = subprocess.run(["git", "merge-tree", "--write-tree", parts[1], parts[2]], cwd=ROOT, capture_output=True, **UTF8)
    if r.returncode != 0:
        return False
    return r.stdout.split()[0] == run(["git", "rev-parse", f"{head}^{{tree}}"], check=False)


def cargo_check(wt):
    return subprocess.run(["cargo", "check", "--locked", "--all-targets"], cwd=wt).returncode == 0


def prepare_wt(branch):
    wt = ROOT.parent / "wt/platform-merge/netflix-linux-poc"
    if not wt.exists():
        wt.parent.mkdir(parents=True, exist_ok=True)
        run(["git", "worktree", "add", "-q", "--detach", str(wt), "origin/main"])
    run(["git", "checkout", "-q", "--detach", f"origin/{branch}"], cwd=wt)
    return wt


def update_branch(a, branch):
    """merge --update: merge origin/main into the PR branch, cargo check, push the branch. No merge into main."""
    wt = prepare_wt(branch)
    r = subprocess.run(["git", "merge", "--no-ff", "-q", "-m", f"{branch}: merge main", "origin/main"],
                       cwd=wt, capture_output=True, **UTF8)
    if r.returncode != 0:
        run(["git", "merge", "--abort"], cwd=wt, check=False)
        die(f"{branch} conflicts with main; swe must merge main into the branch")
    if not cargo_check(wt):
        die(f"cargo check --locked --all-targets failed on main+{branch}; the branch was not pushed")
    run(["git", "push", "-q", "origin", f"HEAD:refs/heads/{branch}"], cwd=wt)
    print(f"UPDATED {branch} with origin/main and pushed it; 等 CI 通過後再執行 merge ({sys.argv[0]} merge {a.pr})")


def c_merge(a):
    info = json.loads(gh("pr", "view", str(a.pr), "--json", "headRefName,state,closingIssuesReferences"))
    if info["state"] != "OPEN":
        die(f"PR #{a.pr} is {info['state']}")
    branch = info["headRefName"]
    verdict, reviewed, head = latest_review(a.pr)
    if verdict != "PASS":
        die(f"PR #{a.pr} has no PASS review (latest: {verdict})")
    run(["git", "fetch", "-q", "origin", "main", branch])
    if not head_ok_after_review(reviewed, head):
        die(f"PR #{a.pr} head {head[:9]} changed after review of {reviewed[:9]}; review again")
    task = branch.split("-swe")[0]
    plan = ROOT / "docs/releases/next.md"
    if plan.exists() and not a.force:
        txt = plan.read_text(encoding="utf-8")
        ver = re.search(r"^\*\*版本：\*\*\s*(\S+)", txt, re.M)
        targets = (re.search(r"^\*\*目標任務：\*\*\s*(.*)$", txt, re.M) or [None, ""])[1].split()
        cut = ver and run(["git", "rev-parse", "--verify", "-q", f"refs/heads/release/v{ver.group(1)}"], check=False)
        if ver and not cut and not any(branch.startswith(t) for t in targets):
            die(f"{branch} is not a target of v{ver.group(1)} and the line is not cut yet; wait for the cut or --force (lead decides)")
    if not git_ok("merge-base", "--is-ancestor", "origin/main", head):
        if not a.update:
            die(f"PR #{a.pr} head {head[:9]} does not contain the latest origin/main; run: {sys.argv[0]} merge {a.pr} --update")
        return update_branch(a, branch)
    if a.update:
        die(f"PR #{a.pr} head already contains origin/main; run merge without --update")
    files = run(["git", "diff", "--name-only", f"origin/main...{head}"]).splitlines()
    ci = ci_failure(a.pr, head, any(f.startswith(WINDOWS_PATHS) for f in files))
    if ci:
        die(ci)
    if any(f.startswith(REGRESS_PATHS) for f in files):
        print(f"NOTE PR #{a.pr} touches play, decode or CDM code: platform, run tools/regress.sh on this machine before the merge")
    # Re-check right before the merge (main may have moved since the checks above). Local main may be ahead of
    # origin/main only by commits that touch EXTRA_OK_DIRS (pm and lead notes); anything else stops the merge.
    run(["git", "fetch", "-q", "origin", "main"])
    if run(["git", "symbolic-ref", "--short", "HEAD"], check=False) != "main":
        die("the main tree is not on branch main. Nothing was merged")
    main_before = run(["git", "rev-parse", "refs/heads/main"])
    extra = []
    if main_before != run(["git", "rev-parse", "origin/main"]):
        extra = run(["git", "diff", "--name-only", "origin/main", "main"]).splitlines()
        if not git_ok("merge-base", "--is-ancestor", "origin/main", "main") or not all(f.startswith(EXTRA_OK_DIRS) for f in extra):
            die("local main differs from origin/main by more than docs/, tasks/, handoff/ notes (behind, diverged or other paths); "
                "update the main tree, then run merge again. Nothing was merged")
    if not git_ok("merge-base", "--is-ancestor", "origin/main", head):
        die(f"origin/main moved after the checks; PR #{a.pr} head {head[:9]} lacks it. Run merge again. Nothing was merged")
    # Merge locally (keeps the "Merge branch '<task>'" subject that tools/release.py reads), then push.
    # GitHub marks the PR merged once its head is in main; linked issues are closed explicitly.
    r = subprocess.run(["git", "merge", "--no-ff", "-q", "-m", f"Merge branch '{branch}'", "-m", f"PR #{a.pr}",
                        head], cwd=ROOT, capture_output=True, **UTF8)
    if r.returncode != 0:
        run(["git", "merge", "--abort"], check=False)
        die(f"{branch} conflicts with main; swe must merge main into the branch" if "onflict" in (r.stdout + r.stderr)
            else f"merging {branch} into the main tree failed: {(r.stderr or r.stdout).strip()[:300]}")
    # The merged tree is head's tree plus the allowed local notes, byte for byte as local main had them.
    changed = run(["git", "diff", "--name-only", head, "HEAD"]).splitlines()
    if any(f not in extra or run(["git", "rev-parse", "-q", f"HEAD:{f}"], check=False) != run(["git", "rev-parse", "-q", f"{main_before}:{f}"], check=False)
           for f in changed):
        # No automatic undo: lead handles it by hand.
        notify("lead", f"PR #{a.pr}（{branch}）合併後的 tree 和預期不同，未 push。主 tree 的 main 要人工處理")
        die(f"merged tree of PR #{a.pr} differs from head {head[:9]} beyond the local notes; NOT pushed, nothing reverted. Lead was notified")
    sha = run(["git", "rev-parse", "--short", "HEAD"])
    run(["git", "push", "-q", "origin", "main"])
    gh("pr", "comment", str(a.pr), "--body", f"【platform】\n\nmerged into main as {sha}（head {head[:9]} 含最新 main，CI 通過；本機未 build）。")
    for ref in info.get("closingIssuesReferences") or []:
        set_labels(ref["number"], role="qa", status="merged")
        gh("issue", "close", str(ref["number"]), "--reason", "completed")
    print(f"MERGED PR #{a.pr} ({branch}) as {sha}; pushed main")


def build_parser():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    s = p.add_subparsers(dest="cmd", required=True)
    o = s.add_parser("open"); o.add_argument("task"); o.add_argument("--title", required=True)
    o.add_argument("--role", required=True); o.add_argument("--status", default="pending"); o.add_argument("--body-file", required=True)
    o.add_argument("--flag", action="append", default=[])
    c = s.add_parser("comment"); c.add_argument("n", type=int); c.add_argument("--role", required=True)
    c.add_argument("--body-file", required=True); c.add_argument("--notify"); c.add_argument("--status")
    c.add_argument("--flag", action="append", default=[]); c.add_argument("--unflag", action="append", default=[])
    v = s.add_parser("view"); v.add_argument("n", type=int)
    f = s.add_parser("find"); f.add_argument("task")
    r = s.add_parser("pr"); r.add_argument("n", type=int); r.add_argument("--role", default="swe")
    r.add_argument("--body-file", required=True); r.add_argument("--notify", default="platform")
    rv = s.add_parser("review"); rv.add_argument("pr", type=int); rv.add_argument("verdict"); rv.add_argument("--body-file", required=True)
    m = s.add_parser("merge"); m.add_argument("pr", type=int); m.add_argument("--force", action="store_true"); m.add_argument("--update", action="store_true")
    return p


def main():
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8", errors=stream.errors)  # errors would reset to strict
    a = build_parser().parse_args()
    {"open": c_open, "comment": c_comment, "view": c_view, "find": c_find, "pr": c_pr, "review": c_review, "merge": c_merge}[a.cmd](a)


if __name__ == "__main__":
    main()
