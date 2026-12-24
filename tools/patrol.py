#!/usr/bin/env python3
"""Coordinator patrol (fallback to the hooks; run every 30 min). Read-only; prints findings.
  BLOCKED <pane> <name>     agent waits on a dialog/permission
  NO-LEAD <pane>            no agent in the lead pane of tools/hooks/roles.json (lead tab closed or moved)
  STALL   lead idle, Pending=<n>, swe working=<n>
  UNDERUSED  fewer local swe than CAP (local 2 of 4, lead decision 168; agent:urgent adds no slot) with Pending tasks
  AWAIT-USER #N [TaskID]   open issues labelled agent:await-user (relay to the user)
  agent:hold issues are not counted as Pending.
  HUNG <pid> <min> <cmd>   a player test on the headless display ran > 20 min (likely stuck; tell its owner)
                            not checked on Windows (needs ps and /proc); says so on stderr
  OK      nothing to do
The lead is the agent in the pane that tools/hooks/roles.json names, in this workspace; its name
does not matter (herdr names can be null). A swe tab is an agent whose name has swe-<N> or whose
working directory is a swe worktree (../wt/<TaskID>-swe-<N>/). Each pane counts once. An open swe
tab holds a slot also while its PR waits for review. Panes without an agent (a plain shell) are
not agents and do not count.
Workspace: $NF_WORKSPACE (default w1A). Roles: $NF_ROLES_FILE (default tools/hooks/roles.json).
"""
import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WS = os.environ.get("NF_WORKSPACE", "w1A")
CAP = 2  # local slots, lead decision 168 (90ec0aec): local 2 + home 2; patrol sees only local agents; an agent:urgent issue adds no slot (issue #212)
SWE_NAME = re.compile(r"(^|[^a-z])(swe|design)-\d+$")  # design-N shares the swe slots (coordinator, 2026-12-17)
SWE_CWD = re.compile(r"[\\/]wt[\\/][^\\/]+-(swe|design)-\d+([\\/]|$)")
UTF8 = {"encoding": "utf-8", "errors": "replace"}


def load_roles(path=Path(os.environ.get("NF_ROLES_FILE") or ROOT / "tools/hooks/roles.json")):
    try:
        return json.loads(Path(path).read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}


def is_swe(a):
    if SWE_NAME.search(a.get("name") or ""):
        return True
    return any(SWE_CWD.search(a.get(k) or "") for k in ("cwd", "foreground_cwd"))


def classify(agents, roles, ws=WS):
    """Agent rows of workspace `ws`, one per pane; the lead row (None when the lead pane has no
    agent or is in another workspace); the swe rows."""
    panes = {}
    for a in agents:
        if a.get("workspace_id") == ws and a.get("agent") and a.get("pane_id"):
            panes.setdefault(a["pane_id"], a)
    mine = list(panes.values())
    lead_pane = roles.get("lead") or ""
    lead = panes.get(lead_pane) if lead_pane.split(":")[0] == ws else None
    swe = [a for a in mine if a is not lead and is_swe(a)]
    return mine, lead, swe


def label(a, roles):
    by_pane = {v: k for k, v in roles.items()}
    return a.get("name") or by_pane.get(a["pane_id"]) or ("swe" if is_swe(a) else "-")


def evaluate(mine, lead, swe, pending, roles, ws=WS):
    """Findings about agents and the swe slots. Statuses must already count background shells."""
    found = [f"BLOCKED {a['pane_id']} {label(a, roles)}" for a in mine if a["agent_status"] == "blocked"]
    lead_pane = roles.get("lead") or "?"
    if lead is None:
        where = "" if lead_pane.split(":")[0] == ws else f" (not in workspace {ws})"
        found.append(f"NO-LEAD {lead_pane}{where}: no agent in the lead pane of tools/hooks/roles.json")
    busy = [a for a in mine if a["agent_status"] == "working"]
    lead_free = lead is not None and lead["agent_status"] in ("idle", "done")
    if lead_free and pending and len(swe) < CAP:
        found.append(f"UNDERUSED swe {len(swe)}/{CAP} working, Pending/Redo={len(pending)}: lead should dispatch next tasks")
    if lead_free and pending and not busy:
        found.append(f"STALL lead {lead['agent_status']}, Pending/Redo={len(pending)} ({' '.join(pending[:6])}), nobody working")
    return found, busy


def bg_busy(a):
    """idle/done agents with a background shell (tests, lowload-queued measurements) are still busy."""
    if a["agent_status"] == "working":
        return True
    scr = subprocess.run(["herdr", "pane", "read", a["pane_id"], "--source", "visible"], capture_output=True, **UTF8).stdout
    return bool(re.search(r"\b\d+ shells? (still )?running|· \d+ shells?\b", scr))


def backlog_pending(held):
    status = {}
    for line in (ROOT / "tasks/backlog.md").read_text(encoding="utf-8").splitlines():
        c = [x.strip() for x in line.split("|")]
        if len(c) > 3 and re.match(r"^[A-Z]+[0-9]*-?[A-Z0-9-]*$", c[1]) and c[1] != "ID":
            status[c[1]] = c[3]
    return [k for k, v in status.items() if v in ("Pending", "Redo") and k not in held]


def issue_flags():
    flags = {}  # label -> [(number, TaskID)]
    r = subprocess.run(["gh", "issue", "list", "-R", "omniplay-player/omniplay", "--state", "open", "--limit", "200",
                        "--json", "number,title,labels"], capture_output=True, **UTF8)
    for i in (json.loads(r.stdout) if r.returncode == 0 else []):
        m = re.match(r"\[([^\]]+)\]", i["title"])
        for l in i["labels"]:
            flags.setdefault(l["name"], []).append((i["number"], m.group(1) if m else "?"))
    return flags


def hung_tests():
    # Player tests on the headless display end in seconds; > 20 min means stuck (2026-12-15: two hung
    # tests held the lowload queue for 2.5 h while every agent looked "working").
    if sys.platform == "win32":  # no ps, no /proc, and no headless display to look for
        print("patrol: HUNG check is off on Windows (it needs ps and /proc)", file=sys.stderr)
        return []
    found = []
    ps = subprocess.run(["ps", "-u", str(__import__("os").getuid()), "-o", "pid=,etimes=,args="], capture_output=True, **UTF8).stdout
    for line in ps.splitlines():
        pid, secs, cmd = line.split(None, 2)
        if int(secs) < 1200 or not re.search(r"\b(omniplay|nfview|nfplay)(-rc)?\s+test-", cmd):
            continue
        try:
            env = Path(f"/proc/{pid}/environ").read_bytes().split(b"\0")
        except OSError:
            continue
        if any(e in (b"WAYLAND_DISPLAY=nftest", b"WAYLAND_DISPLAY=nftest-x11") for e in env) or b"PIPEWIRE_NODE=nfnull" in env:
            try:
                cwd = Path(f"/proc/{pid}/cwd").resolve()
            except OSError:
                cwd = "?"
            found.append(f"HUNG {pid} {int(secs) // 60} min {cmd[:80]} (cwd {cwd})")
    return found


def main():
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8", errors=stream.errors)  # errors would reset to strict
    roles = load_roles()
    agents = json.loads(subprocess.run(["herdr", "agent", "list"], capture_output=True, **UTF8).stdout)["result"]["agents"]
    mine, lead, swe = classify(agents, roles)
    flags = issue_flags()
    held = {t for _, t in flags.get("agent:hold", [])}
    pending = backlog_pending(held)
    for a in mine:
        if a["agent_status"] != "working" and bg_busy(a):
            a["agent_status"] = "working"
    found, busy = evaluate(mine, lead, swe, pending, roles)
    found += [f"AWAIT-USER #{n} {t}" for n, t in flags.get("agent:await-user", [])]
    found += lease_alerts(subprocess.run([sys.executable, "-I", str(ROOT / "tools/nflease.py"), "status"], capture_output=True, **UTF8).stdout)
    cl = subprocess.run([sys.executable, "-I", str(ROOT / "tools/agent_close.py"), "--candidates"], capture_output=True, **UTF8).stdout
    found += [l.replace("CLOSEABLE", "CLOSEABLE-TAB", 1) for l in cl.splitlines() if l.startswith("CLOSEABLE")]
    found += hung_tests()
    print("\n".join(found) or f"OK agents={len(mine)} working={len(busy)} swe={len(swe)}/{CAP} pending={len(pending)}")


def lease_alerts(status):
    """LEASE lines of `nflease.py status`. Netflix lines as before M4; other services' lines start with
    the service name ("disney UNRELEASED: ..."), the trial slot's lines with "trial " ("trial BLOCKED:
    E123 ...", NF-LEASE-TRIAL; "disney trial BLOCKED: Quota ...", LEASE-2WAY)."""
    return [f"LEASE {l}" for l in status.splitlines() if "EXPIRED" in l or re.match(r"([a-z]+ ){0,2}(UNRELEASED|BLOCKED)", l)]


if __name__ == "__main__":
    main()
