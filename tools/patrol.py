#!/usr/bin/env python3
"""Coordinator patrol (fallback to the hooks; run every 30 min). Read-only; prints findings.
  BLOCKED <pane> <name>     agent waits on a dialog/permission
  STALL   lead idle, Pending=<n>, swe working=<n>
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
pending = [k for k, v in status.items() if v in ("Pending", "Redo")]
lead = next((a for a in mine if a["name"] == "nf-lead"), None)
swe = [a for a in mine if "swe" in a["name"] and a["agent_status"] == "working"]
busy = [a for a in mine if a["agent_status"] == "working"]
CAP = 3
swe_alive = [a for a in mine if "swe" in a["name"] and a["agent_status"] in ("working", "blocked")]
if lead and lead["agent_status"] in ("idle", "done") and pending and len(swe_alive) < CAP:
    found.append(f"UNDERUSED swe {len(swe_alive)}/{CAP} working, Pending/Redo={len(pending)}: lead should dispatch next tasks")
if lead and lead["agent_status"] in ("idle", "done") and pending and not busy:
    found.append(f"STALL lead {lead['agent_status']}, Pending/Redo={len(pending)} ({' '.join(pending[:6])}), nobody working")
print("\n".join(found) or f"OK agents={len(mine)} working={len(busy)} pending={len(pending)}")
