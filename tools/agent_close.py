#!/usr/bin/env python3
"""Close finished swe / review tabs (user rule 2026-12-14: close them when their work is done).

  agent_close.py <name>... [--force]
  agent_close.py --candidates          list tabs that can be closed (read-only)

A tab can be closed when it is not working, it is a review tab, or it is a swe/design tab
whose branch has a PR (open or merged; lead decision 184, docs/process/autoflow.md section 5:
close after the PR is opened, reopen with --resume on FAIL; a FAIL review stays refused
until the PR head differs from the reviewed head). --force skips the PR check (not the
working check). Before closing, the session id is appended to handoff/closed-agents.md so
the conversation can be resumed (the file is local state, git-ignored, not committed;
paths under the home directory are written as ~/...):
  herdr agent start <name> --kind claude --pane <new pane> -- --resume <session id>
The worktree is kept; a swe/design tab's target/ is removed (decision 185). Workspace: $NF_WORKSPACE (default w1A).
"""
import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WS = os.environ.get("NF_WORKSPACE", "w1A")
REPO = "omniplay-player/omniplay"
LOG = ROOT / "handoff/closed-agents.md"
HERDR = os.environ.get("HERDR_BIN_PATH") or "herdr"


def sh(*a):
    r = subprocess.run(a, capture_output=True, encoding="utf-8", errors="replace")
    return r.stdout if r.returncode == 0 else ""


def agents():
    out = json.loads(sh(HERDR, "agent", "list") or '{"result":{"agents":[]}}')
    return [a for a in out["result"]["agents"] if a.get("workspace_id") == WS and a.get("name")]


def kind(a):
    n = a["name"]
    return "review" if "review" in n else "swe" if re.search(r"(swe|design)-\d+", n) else None  # design-N closes like swe


def pr_done(a):
    """(ok, why) for a swe tab: its branch's PR is merged or PASS on the current head."""
    m = re.search(r"[\\/]wt[\\/]([^\\/]+)[\\/]", a.get("cwd", "") + "/")
    if not m:
        return False, "no worktree"
    branch = re.sub(r"-(swe|design)-\d+$", "", m.group(1))
    prs = json.loads(sh("gh", "pr", "list", "-R", REPO, "--state", "all", "--head", branch,
                        "--json", "number,state,headRefOid,comments") or "[]")
    if not prs:
        return False, f"{branch}: no PR"
    p = prs[0]
    if p["state"] == "MERGED":
        return True, f"PR #{p['number']} merged"
    for c in reversed(p["comments"]):
        v = re.search(r"\*\*Review：\*\* (PASS|FAIL)(?:\s*\n\*\*Head：\*\* ([0-9a-f]{40}))?", c["body"])
        if v:
            verdict, head = v.group(1), v.group(2)
            n = p["number"]
            if not head or not p.get("headRefOid"):
                return False, f"PR #{n} latest review {verdict}, head unreadable"
            if verdict == "PASS" and head == p["headRefOid"]:
                return True, f"PR #{n} PASS"
            if verdict == "FAIL" and head != p["headRefOid"]:
                return True, f"FAIL on {head[:8]}, PR head now {p['headRefOid'][:8]}"
            return False, f"PR #{n} latest review {verdict}"
    return True, f"PR #{p['number']} open"  # decision 184: close once the PR exists


def closeable(a):
    k = kind(a)
    if not k:
        return False, "not a swe/review tab"
    if a["agent_status"] == "working":
        return False, "working"
    screen = sh(HERDR, "pane", "read", a["pane_id"], "--source", "visible")
    if re.search(r"\b\d+ shells? (still )?running|· \d+ shells?\b", screen):
        return False, "background shell running"
    return (True, "review done") if k == "review" else pr_done(a)


def close(a, force):
    ok, why = closeable(a)
    if not ok and not (force and why not in ("working", "background shell running", "not a swe/review tab")):
        print(f"SKIP {a['name']} ({a['pane_id']}): {why}")
        return
    sid = (a.get("agent_session") or {}).get("value", "?")
    if not LOG.exists():
        LOG.write_text("# 已關閉的 agent tab\n\n要接續時：`herdr agent start <名稱> --kind claude --pane <pane> -- --resume <session id>`。worktree 保留。\n\n"
                       "| 時間 | 名稱 | cwd | session id | 原因 |\n|---|---|---|---|---|\n", encoding="utf-8")
    with open(LOG, "a", encoding="utf-8") as f:
        f.write(f"| {time.strftime('%Y-%m-%d %H:%M')} | {a['name']} | {tilde(a.get('cwd', ''))} | {sid} | {why} |\n")
    sh(HERDR, "tab", "close", a["tab_id"])
    print(f"CLOSED {a['name']} ({a['tab_id']}): {why}")
    drop_target(a)


def tilde(path):
    """Write a path under the home directory as ~/... (the log must not hold the full home path)."""
    home = str(Path.home()).rstrip("/\\")
    if home and path[:len(home)] == home and path[len(home):len(home) + 1] in ("", "/", "\\"):
        return "~" + path[len(home):].replace("\\", "/")
    return path


def drop_target(a):
    """Decision 185: a closed swe/design tab's worktree keeps its source but not target/ (disk)."""
    cwd = a.get("cwd", "")
    if kind(a) != "swe" or not re.search(r"[\\/]wt[\\/][^\\/]+[\\/]", cwd + "/"):
        return
    t = Path(cwd) / "target"
    if t.is_dir() and not t.is_symlink():
        shutil.rmtree(t, ignore_errors=True)
        print(f"  removed {t}")


for stream in (sys.stdout, sys.stderr):
    stream.reconfigure(encoding="utf-8", errors=stream.errors)  # errors would reset to strict
args = sys.argv[1:]
if not args:
    print(__doc__)
    sys.exit(1)
all_ = agents()
if args == ["--candidates"]:
    for a in all_:
        if kind(a):
            ok, why = closeable(a)
            print(f"{'CLOSEABLE' if ok else 'keep     '} {a['name']} {a['pane_id']}: {why}")
    sys.exit(0)
force = "--force" in args
for n in [x for x in args if x != "--force"]:
    a = next((x for x in all_ if x["name"] == n), None)
    if not a:
        print(f"SKIP {n}: no such agent in {WS}")
        continue
    close(a, force)
