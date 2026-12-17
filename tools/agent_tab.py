#!/usr/bin/env python3
"""Open a herdr tab running Claude Code and hand it a work order.

  agent_tab.py <tab-label> <agent-name> <cwd> [handoff.md | issue:<N>] [-- claude args...]

Handles the first-run "trust this folder" dialog of new worktrees, waits until the agent is
ready, then sends "請執行 <handoff>". Prints the pane id. Workspace: $NF_WORKSPACE (default w1A).

herdr starts an agent only in an "available shell": the foreground process group of the pane is
the shell's own and has no other process in it. A new fish pane runs its startup and prompt jobs
(title hooks, async prompt workers) in that group for about 2 s, so the script waits for the
shell, retries `agent start` on agent_pane_busy, and closes the tab it created when it fails.
"""
import json
import os
import subprocess
import sys
import time

WS = os.environ.get("NF_WORKSPACE", "w1A")
SHELL_WAIT = 30.0  # s, upper limit to wait for the shell after tab create
POLL = 0.2  # s, between process-info samples
STABLE = 3  # consecutive available samples (>= 0.4 s) before agent start
START_TRIES = 10  # agent start attempts on agent_pane_busy
START_GAP = 1.0  # s, between those attempts


class Fail(Exception):
    pass


def herdr(*a, check=True):
    r = subprocess.run(["herdr", *a], capture_output=True, text=True)
    try:
        out = json.loads(r.stdout or r.stderr or "{}")
    except json.JSONDecodeError:
        out = {"raw": r.stdout + r.stderr}
    if check and "error" in out:
        raise Fail(f"herdr {' '.join(a[:2])}: {out['error']}")
    return out


def find_key(o, key):
    if isinstance(o, dict):
        if isinstance(o.get(key), str):
            return o[key]
        o = list(o.values())
    if isinstance(o, list):
        for v in o:
            if (p := find_key(v, key)):
                return p
    return None


def find_pane(o):
    return find_key(o, "pane_id")


def shell_available(pane):
    """Same test as herdr's agent start: the foreground group is the shell's and holds only it."""
    info = herdr("pane", "process-info", "--pane", pane, check=False)
    p = (info.get("result") or {}).get("process_info") or {}
    sh = p.get("shell_pid")
    procs = p.get("foreground_processes") or []
    return bool(sh) and p.get("foreground_process_group_id") == sh and procs and all(x.get("pid") == sh for x in procs)


def wait_shell(pane):
    end = time.monotonic() + SHELL_WAIT
    ok = 0
    while time.monotonic() < end:
        ok = ok + 1 if shell_available(pane) else 0
        if ok >= STABLE:
            return True
        time.sleep(POLL)
    return False


def start_agent(name, pane, extra):
    for i in range(START_TRIES):
        st = herdr("agent", "start", name, "--kind", "claude", "--pane", pane, "--timeout", "60000", "--", *extra, check=False)
        if st.get("error", {}).get("code") != "agent_pane_busy" or i == START_TRIES - 1:
            return st
        time.sleep(START_GAP)
    return st


def run(label, name, cwd, handoff, issue, extra, created):
    tab = herdr("tab", "create", "--workspace", WS, "--label", label, "--cwd", cwd)
    created["tab"] = find_key(tab, "tab_id")
    pane = find_pane(tab)
    if not pane:
        raise Fail(f"no pane id in {tab}")
    wait_shell(pane)
    st = start_agent(name, pane, extra)
    code = st.get("error", {}).get("code")
    if code == "agent_name_taken":
        raise Fail(f"agent name {name} taken; pick another (e.g. nf-{name})")
    if code == "agent_pane_busy":
        raise Fail(f"agent not ready in {pane}: {st['error']} ({START_TRIES} tries)")
    if "error" in st:
        screen = herdr("pane", "read", pane, "--source", "visible", check=False)
        text = json.dumps(screen, ensure_ascii=False)
        if "trust" in text:
            herdr("pane", "send-keys", pane, "down")
            herdr("pane", "send-keys", pane, "enter")
        r = herdr("agent", "wait", pane, "--until", "idle", "--timeout", "60000", check=False)
        if "error" in r:
            raise Fail(f"agent not ready in {pane}: {st['error']}")
    if issue:
        herdr("agent", "prompt", pane, f"請執行 issue #{issue}（先執行 {os.path.dirname(os.path.realpath(__file__))}/issue.py view {issue}）")
    elif handoff:
        herdr("agent", "prompt", pane, f"請執行 {handoff}")
    return pane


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
    created = {}
    try:
        pane = run(label, name, cwd, handoff, issue, extra, created)
    except Fail as e:
        msg = f"AGENT_TAB FAIL {e}"
        if created.get("tab"):
            closed = herdr("tab", "close", created["tab"], check=False)
            msg += f"; closed tab {created['tab']}" if "error" not in closed else f"; tab {created['tab']} NOT closed: {closed['error']}"
        sys.exit(msg)
    print(f"AGENT_TAB OK {label} {name} {pane}" + (f" <- issue #{issue}" if issue else f" <- {handoff}" if handoff else ""))


if __name__ == "__main__":
    main()
