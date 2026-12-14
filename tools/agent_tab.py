#!/usr/bin/env python3
"""Open a herdr tab running Claude Code and hand it a work order.

  agent_tab.py <tab-label> <agent-name> <cwd> [handoff.md | issue:<N>] [-- claude args...]

Handles the first-run "trust this folder" dialog of new worktrees, waits until the agent is
ready, then sends "請執行 <handoff>". Prints the pane id. Workspace: $NF_WORKSPACE (default w1A).
"""
import json
import os
import subprocess
import sys
import time

WS = os.environ.get("NF_WORKSPACE", "w1A")


def herdr(*a, check=True):
    r = subprocess.run(["herdr", *a], capture_output=True, text=True)
    try:
        out = json.loads(r.stdout or r.stderr or "{}")
    except json.JSONDecodeError:
        out = {"raw": r.stdout + r.stderr}
    if check and "error" in out:
        sys.exit(f"AGENT_TAB FAIL herdr {' '.join(a[:2])}: {out['error']}")
    return out


def find_pane(o):
    if isinstance(o, dict):
        if isinstance(o.get("pane_id"), str):
            return o["pane_id"]
        o = list(o.values())
    if isinstance(o, list):
        for v in o:
            if (p := find_pane(v)):
                return p
    return None


def main():
    argv = sys.argv[1:]
    extra = argv[argv.index("--") + 1:] if "--" in argv else []
    argv = argv[:argv.index("--")] if "--" in argv else argv
    if len(argv) < 3:
        sys.exit(__doc__)
    label, name, cwd = argv[:3]
    handoff = argv[3] if len(argv) > 3 else None
    issue = handoff[len("issue:"):] if handoff and handoff.startswith("issue:") else None
    if issue:
        handoff = None
    if handoff and not os.path.isabs(handoff):
        sys.exit("AGENT_TAB FAIL handoff path must be absolute")
    if handoff and not os.path.exists(handoff):
        sys.exit(f"AGENT_TAB FAIL no such handoff: {handoff}")
    tab = herdr("tab", "create", "--workspace", WS, "--label", label, "--cwd", cwd)
    pane = find_pane(tab)
    if not pane:
        sys.exit(f"AGENT_TAB FAIL no pane id in {tab}")
    time.sleep(1)
    st = herdr("agent", "start", name, "--kind", "claude", "--pane", pane, "--timeout", "60000", "--", *extra, check=False)
    if st.get("error", {}).get("code") == "agent_name_taken":
        sys.exit(f"AGENT_TAB FAIL agent name {name} taken; pick another (e.g. nf-{name}). pane {pane} left at shell")
    if "error" in st:
        screen = herdr("pane", "read", pane, "--source", "visible", check=False)
        text = json.dumps(screen, ensure_ascii=False)
        if "trust" in text:
            herdr("pane", "send-keys", pane, "down")
            herdr("pane", "send-keys", pane, "enter")
        r = herdr("agent", "wait", pane, "--until", "idle", "--timeout", "60000", check=False)
        if "error" in r:
            sys.exit(f"AGENT_TAB FAIL agent not ready in {pane}: {st['error']}")
    if issue:
        herdr("agent", "prompt", pane, f"請執行 issue #{issue}（先執行 {os.path.dirname(os.path.realpath(__file__))}/issue.py view {issue}）")
    elif handoff:
        herdr("agent", "prompt", pane, f"請執行 {handoff}")
    print(f"AGENT_TAB OK {label} {name} {pane}" + (f" <- issue #{issue}" if issue else f" <- {handoff}" if handoff else ""))


main()
