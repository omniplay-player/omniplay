#!/usr/bin/env python3
"""Coordinator patrol (fallback to the hooks; run every 30 min). Read-only; prints findings.
  BLOCKED <pane> <name>     agent waits on a dialog/permission
  STALL   lead idle, Pending=<n>, swe working=<n>
  UNDERUSED  fewer swe than CAP (2, +1 while an agent:urgent issue is open) with Pending tasks
  AWAIT-USER #N [TaskID]   open issues labelled agent:await-user (relay to the user)
  agent:hold issues are not counted as Pending.
  HUNG <pid> <min> <cmd>   a player test on the headless display ran > 20 min (likely stuck; tell its owner)
  OK      nothing to do
"""
import json
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WS = "w1A"
agents = json.loads(subprocess.run(["herdr", "agent", "list"], capture_output=True, text=True).stdout)["result"]["agents"]
mine = [a for a in agents if a.get("workspace_id") == WS and a.get("name")]
found = []
for a in mine:
    if a["agent_status"] == "blocked":
        found.append(f"BLOCKED {a['pane_id']} {a['name']}")
status = {}
for line in (ROOT / "tasks/backlog.md").read_text().splitlines():
    c = [x.strip() for x in line.split("|")]
    if len(c) > 3 and re.match(r"^[A-Z]+[0-9]*-?[A-Z0-9-]*$", c[1]) and c[1] != "ID":
        status[c[1]] = c[3]
flags = {}  # label -> [(number, TaskID)]
r = subprocess.run(["gh", "issue", "list", "-R", "wusung/omniplay", "--state", "open", "--limit", "200",
                    "--json", "number,title,labels"], capture_output=True, text=True)
for i in (json.loads(r.stdout) if r.returncode == 0 else []):
    m = re.match(r"\[([^\]]+)\]", i["title"])
    for l in i["labels"]:
        flags.setdefault(l["name"], []).append((i["number"], m.group(1) if m else "?"))
held = {t for _, t in flags.get("agent:hold", [])}
pending = [k for k, v in status.items() if v in ("Pending", "Redo") and k not in held]
for n, t in flags.get("agent:await-user", []):
    found.append(f"AWAIT-USER #{n} {t}")
def bg_busy(a):
    """idle/done agents with a background shell (tests, lowload-queued measurements) are still busy."""
    if a["agent_status"] == "working":
        return True
    scr = subprocess.run(["herdr", "pane", "read", a["pane_id"], "--source", "visible"], capture_output=True, text=True).stdout
    return bool(re.search(r"\b\d+ shells? (still )?running|· \d+ shells?\b", scr))


for a in mine:
    if a["agent_status"] != "working" and bg_busy(a):
        a["agent_status"] = "working"
lead = next((a for a in mine if a["name"] == "nf-lead"), None)
swe = [a for a in mine if "swe" in a["name"] and a["agent_status"] == "working"]
busy = [a for a in mine if a["agent_status"] == "working"]
CAP = 2 + (1 if flags.get("agent:urgent") else 0)
swe_alive = [a for a in mine if "swe" in a["name"]]  # every open swe tab holds a slot (also while its PR waits for review)
if lead and lead["agent_status"] in ("idle", "done") and pending and len(swe_alive) < CAP:
    found.append(f"UNDERUSED swe {len(swe_alive)}/{CAP} working, Pending/Redo={len(pending)}: lead should dispatch next tasks")
if lead and lead["agent_status"] in ("idle", "done") and pending and not busy:
    found.append(f"STALL lead {lead['agent_status']}, Pending/Redo={len(pending)} ({' '.join(pending[:6])}), nobody working")
ls = subprocess.run(["python3", "-I", str(ROOT / "tools/nflease.py"), "status"], capture_output=True, text=True).stdout
# Netflix lines as before M4; other services' lines start with the service name ("disney UNRELEASED: ...").
found += [f"LEASE {l}" for l in ls.splitlines() if "EXPIRED" in l or re.match(r"([a-z]+ )?UNRELEASED", l)]
cl = subprocess.run(["python3", "-I", str(ROOT / "tools/agent_close.py"), "--candidates"], capture_output=True, text=True).stdout
found += [l.replace("CLOSEABLE", "CLOSEABLE-TAB", 1) for l in cl.splitlines() if l.startswith("CLOSEABLE")]
# Player tests on the headless display end in seconds; > 20 min means stuck (2026-12-15: two hung
# tests held the lowload queue for 2.5 h while every agent looked "working").
ps = subprocess.run(["ps", "-u", str(__import__("os").getuid()), "-o", "pid=,etimes=,args="], capture_output=True, text=True).stdout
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
print("\n".join(found) or f"OK agents={len(mine)} working={len(busy)} pending={len(pending)}")
