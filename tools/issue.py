#!/usr/bin/env python3
"""Work orders as GitHub issues and PRs (see docs/workflow/issues.md).

  issue.py open <TaskID> --title T --role R --body-file F|- [--flag X]   -> prints issue number
  issue.py comment <N> --role R --body-file F|- [--notify R2] [--status S] [--flag X] [--unflag X]
  flags (agent:X): hold = do not dispatch, urgent = jump the queue (+1 swe slot), await-user = needs the user
  issue.py view <N>
  issue.py find <TaskID>
  issue.py pr <N> --role swe --body-file F|- [--notify platform|lead]  (default platform; run inside the task worktree)
  issue.py review <PR> PASS|FAIL --body-file F|-                  (notifies lead)
  issue.py merge <PR> [--force]                                    (platform-merge only; adds to the merge queue)
  issue.py merge <PR> --local --reason T [--force]                 (only when the GitHub queue is broken)
  issue.py merged <PR>                                             (after the queue merged it)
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


def linux_ci(pr, reviewed):
    """Decision 153: the merge needs the `linux` check (it runs the debug-build tests) to pass on the PR's
    current head. Read from one `gh pr view` call, so the checks belong to the head it returns.
    Returns None when it passed, else the reason. --force does not skip this."""
    info = json.loads(gh("pr", "view", str(pr), "--json", "headRefOid,statusCheckRollup"))
    if info["headRefOid"] != reviewed:
        return f"PR #{pr} head {info['headRefOid'][:9]} changed after review of {reviewed[:9]}; review again"
    head = reviewed[:9]
    runs = [c for c in info.get("statusCheckRollup") or [] if c.get("__typename") == "CheckRun" and c.get("name") == "linux"]
    if not runs:
        return f"PR #{pr} head {head} has no linux check; push the branch and wait for CI"
    running = [c.get("status") or "NONE" for c in runs if c.get("status") != "COMPLETED"]
    if running:
        return f"PR #{pr} head {head}: linux check is {running[0]}; 等 CI (wait for CI) and merge again"
    bad = [c.get("conclusion") or "NONE" for c in runs if c.get("conclusion") != "SUCCESS"]
    if bad:
        return f"PR #{pr} head {head}: linux check {bad[0]}; fix it and push again"
    return None


# Autoflow 4.4 point 4: a PR that touches play, decode or CDM code gets tools/regress.sh on this machine.
REGRESS_PATHS = ("src/engine", "src/cdm", "src/decode", "src/audio", "src/video", "src/testcontent.rs")


def git_try(*args):
    """git in the main tree; (passed, its message)."""
    r = subprocess.run(["git", *args], cwd=ROOT, capture_output=True, **UTF8)
    return r.returncode == 0, (r.stderr or r.stdout).strip()[:300]


def sync_main():
    """Bring the main tree's main level with origin/main (decision 193). Local commits that are not pushed yet
    are pushed (admin bypass). No --force and no reset: only those local commits are ever rebased."""
    if git_try("rev-parse", "-q", "--verify", "MERGE_HEAD")[0]:
        die("the main tree has MERGE_HEAD (a merge is not finished); not synced")
    branch = run(["git", "rev-parse", "--abbrev-ref", "HEAD"])
    if branch != "main":
        die(f"the main tree is on {branch!r}, not main; not synced")
    run(["git", "fetch", "-q", "origin", "main"])
    if run(["git", "rev-list", "--count", "origin/main..HEAD"]) == "0":
        run(["git", "merge", "-q", "--ff-only", "--no-autostash", "origin/main"])
        return
    if git_try("push", "-q", "origin", "main")[0]:
        return
    # =merges keeps a local merge commit; --no-autostash because the stash is shared with every worktree.
    ok, msg = git_try("pull", "-q", "--rebase=merges", "--no-autostash", "origin", "main")
    if not ok:
        git_try("rebase", "--abort")  # fails harmlessly when the rebase never started
        die(f"pull --rebase of the main tree failed: {msg}")
    run(["git", "push", "-q", "origin", "main"])


def close_issues(refs):
    """role:qa, status:merged and close. GitHub may already have closed them (`Closes #N`), so the labels
    are checked apart from the state. An issue that qa or pm has moved on (done, redo) is left alone."""
    for ref in refs or []:
        i = json.loads(gh("issue", "view", str(ref["number"]), "--json", "state,labels"))
        names = {l["name"] for l in i["labels"]}
        if names & {"status:done", "status:redo"}:
            continue
        if "status:merged" not in names:
            set_labels(ref["number"], role="qa", status="merged")
        if i["state"] != "CLOSED":
            gh("issue", "close", str(ref["number"]), "--reason", "completed")


def c_merged(a):
    info = json.loads(gh("pr", "view", str(a.pr), "--json", "state,mergeCommit,closingIssuesReferences,comments"))
    if info["state"] != "MERGED":
        die(f"PR #{a.pr} is {info['state']}, not merged; nothing done. If the merge queue removed it, "
            "comment on the issue and return it to the author")
    sha = info["mergeCommit"]["oid"][:9]
    if not any("merged into main as " in c["body"] for c in info["comments"]):
        gh("pr", "comment", str(a.pr), "--body", f"【platform-merge】\n\nmerged into main as {sha}")
    close_issues(info["closingIssuesReferences"])
    sync_main()
    print(f"MERGED PR #{a.pr} as {sha}; main tree synced")


def c_merge(a):
    if a.local and not (a.reason or "").strip():
        die("--local needs --reason (why the merge queue is not used)")
    if a.reason:
        check_local_paths(a.reason, "reason")  # goes into a public commit message and comment
    info = json.loads(gh("pr", "view", str(a.pr), "--json",
                         "headRefName,state,closingIssuesReferences,mergeable,url"))
    if info["state"] != "OPEN":
        die(f"PR #{a.pr} is {info['state']}")
    branch = info["headRefName"]
    verdict, reviewed, head = latest_review(a.pr)
    if verdict != "PASS":
        die(f"PR #{a.pr} has no PASS review (latest: {verdict})")
    if reviewed != head:
        die(f"PR #{a.pr} head {head[:9]} changed after review of {reviewed[:9]}; review again")
    ci = linux_ci(a.pr, head)
    if ci:
        die(ci)
    task = branch.split("-swe")[0]
    plan = ROOT / "docs/releases/next.md"
    if plan.exists() and not a.force:
        txt = plan.read_text(encoding="utf-8")
        ver = re.search(r"^\*\*版本：\*\*\s*(\S+)", txt, re.M)
        targets = (re.search(r"^\*\*目標任務：\*\*\s*(.*)$", txt, re.M) or [None, ""])[1].split()
        cut = ver and run(["git", "rev-parse", "--verify", "-q", f"refs/heads/release/v{ver.group(1)}"], check=False)
        if ver and not cut and not any(branch.startswith(t) for t in targets):
            die(f"{branch} is not a target of v{ver.group(1)} and the line is not cut yet; wait for the cut or --force (lead decides)")
    if not a.local:
        return enqueue(a.pr, head, info)
    merge_local(a, branch, info)


def enqueue(pr, head, info):
    """Decision 193: GitHub's merge queue tests the merge result and merges. Does not wait."""
    if info.get("mergeable") == "CONFLICTING":
        die(f"{info['headRefName']} conflicts with main; swe must merge main into the branch")
    if any(f.startswith(REGRESS_PATHS) for f in gh("pr", "diff", str(pr), "--name-only").splitlines()):
        print("  NOTE: the diff touches play, decode or CDM code; tools/regress.sh must pass before the merge")
    gh("pr", "merge", str(pr), "--merge", "--auto", "--match-head-commit", head)
    print(f"已送進 merge queue: PR #{pr} ({info['headRefName']}) @ {head[:9]}")
    print(f"  next: gh event listen --resource {info.get('url')} --event com.github.pull_request.state.changed.v1 "
          f"--timeout 30m ; then issue.py merged {pr}")


def merge_local(a, branch, info):
    """merge --local: test merge, build, test, clippy, then merge and push from this machine."""
    sync_main()  # the queue merges on GitHub, so the main tree is often behind
    wt = ROOT.parent / "wt/platform-merge/netflix-linux-poc"
    run(["git", "fetch", "-q", "origin", "main", branch])
    if not wt.exists():
        wt.parent.mkdir(parents=True, exist_ok=True)
        run(["git", "worktree", "add", "-q", "--detach", str(wt), "origin/main"])
    run(["git", "checkout", "-q", "--detach", "origin/main"], cwd=wt)
    r = subprocess.run(["git", "merge", "--no-ff", "-q", "-m", f"test merge {branch}", f"origin/{branch}"], cwd=wt, capture_output=True, **UTF8)
    if r.returncode != 0:
        run(["git", "merge", "--abort"], cwd=wt, check=False)
        die(f"{branch} conflicts with main; swe must merge main into the branch")
    log = ROOT / f"docs/test-reports/.merge-PR-{a.pr}.log"
    with open(log, "w", encoding="utf-8") as f:
        # lead decision 50: clippy warnings fail the merge.
        for cmd in (["cargo", "build", "--release", "--locked", "--bins"], ["cargo", "test", "--release", "--locked"],
                    ["cargo", "clippy", "--release", "--locked", "--all-targets", "--", "-D", "warnings"]):
            f.write(f"$ {' '.join(cmd)}\n")
            f.flush()
            if subprocess.run(cmd, cwd=wt, stdout=f, stderr=subprocess.STDOUT).returncode != 0:
                die(f"{' '.join(cmd)} failed on main+{branch}; log {log}")
    # Merge locally (keeps the "Merge branch '<task>'" subject that tools/release.py reads), then push.
    # GitHub marks the PR merged once its head is in main; linked issues are closed explicitly.
    r = subprocess.run(["git", "merge", "--no-ff", "-q", "-m", f"Merge branch '{branch}'", "-m", f"PR #{a.pr}\nlocal merge: {a.reason}",
                        f"origin/{branch}"], cwd=ROOT, capture_output=True, **UTF8)
    if r.returncode != 0:
        run(["git", "merge", "--abort"], check=False)
        die(f"merging {branch} into the main tree failed: {(r.stderr or r.stdout).strip()[:300]}")
    sha = run(["git", "rev-parse", "--short", "HEAD"])
    run(["git", "push", "-q", "origin", "main"])
    gh("pr", "comment", str(a.pr), "--body",
       f"【platform-merge】\n\nmerged into main as {sha}（build／test／clippy PASS）。\n\n"
       f"本機合併（未經 merge queue）：{a.reason}")
    close_issues(info.get("closingIssuesReferences"))
    print(f"MERGED PR #{a.pr} ({branch}) as {sha}; pushed main; build/test/clippy log {log}")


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
    m = s.add_parser("merge"); m.add_argument("pr", type=int); m.add_argument("--force", action="store_true")
    m.add_argument("--local", action="store_true"); m.add_argument("--reason")
    md = s.add_parser("merged"); md.add_argument("pr", type=int)
    return p


def main():
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8", errors=stream.errors)  # errors would reset to strict
    a = build_parser().parse_args()
    {"open": c_open, "comment": c_comment, "view": c_view, "find": c_find, "pr": c_pr, "review": c_review, "merge": c_merge,
     "merged": c_merged}[a.cmd](a)


if __name__ == "__main__":
    main()
