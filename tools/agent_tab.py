#!/usr/bin/env python3
"""Open a herdr tab running Claude Code and hand it a work order.

  agent_tab.py <tab-label> <agent-name> <cwd> [handoff.md | issue:<N>] [-- claude args...]

Handles the first-run "trust this folder" dialog of new worktrees, waits until the agent is
ready, then sends "請執行 <handoff>". Prints the pane id. Workspace: $NF_WORKSPACE (default w1A).

herdr starts an agent only in an "available shell": the foreground process group of the pane is
the shell's own and has no other process in it. A new fish pane runs its startup and prompt jobs
(title hooks, async prompt workers) in that group for about 2 s, so the script waits for the
shell, retries `agent start` on agent_pane_busy, and closes the tab it created when it fails.
The wait and the retries share one time limit (READY_WAIT); on failure the last line names the
foreground processes (names only, no arguments).
"""
import json
import os
import subprocess
import sys
import time

WS = os.environ.get("NF_WORKSPACE", "w1A")
# READY_WAIT: total time from tab create for the shell to become available and for agent start
# to stop returning agent_pane_busy. A normal fish pane is ready in 0.5-2.5 s (startup title jobs
# plus the tide async prompt, 18 probe tabs at load 6-31 on 16 cores). The 2 failures of 2026-12-18
# each ran about 50 s: the old 30 s shell wait ran out and all 10 tries (about 10 s) were busy.
# 90 s is about 2 times that, and the agent readiness wait after it is 60 s.
READY_WAIT = 90.0  # s
POLL = 0.2  # s, between process-info samples
STABLE = 3  # consecutive available samples (>= 0.4 s) before agent start
START_GAP = 1.0  # s, after agent_pane_busy before checking the shell again
clock = time.monotonic  # replaced in tests
sleep = time.sleep
# UTF-8 for herdr output and the std streams on every OS: the Windows default code page is not UTF-8.
# A stray non-UTF-8 byte from herdr is replaced, not fatal.
UTF8 = {"encoding": "utf-8", "errors": "replace"}


class Fail(Exception):
    pass


def herdr(*a, check=True):
    r = subprocess.run(["herdr", *a], capture_output=True, **UTF8)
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


def process_info(pane):
    info = herdr("pane", "process-info", "--pane", pane, check=False)
    return (info.get("result") or {}).get("process_info") or {}, info.get("error")


def shell_available(pane):
    """Same test as herdr's agent start: the foreground group is the shell's and holds only it."""
    p, _ = process_info(pane)
    sh = p.get("shell_pid")
    procs = p.get("foreground_processes") or []
    return bool(sh) and p.get("foreground_process_group_id") == sh and procs and all(x.get("pid") == sh for x in procs)


def foreground(pane):
    """One line for a failure: shell pid, foreground group, process names (no arguments)."""
    p, err = process_info(pane)
    if err:
        return f"process-info error {err.get('code') if isinstance(err, dict) else err}"
    names = [(str(x.get("name") or "?").split() or ["?"])[0][:32] for x in p.get("foreground_processes") or []]
    return (f"shell_pid={p.get('shell_pid')} foreground_process_group_id={p.get('foreground_process_group_id')}"
            f" foreground={','.join(names) or '-'}")


def wait_shell(pane, deadline):
    ok = 0
    while clock() < deadline:
        ok = ok + 1 if shell_available(pane) else 0
        if ok >= STABLE:
            return True
        sleep(POLL)
    return False


def start_agent(name, pane, extra, deadline):
    """Wait for the shell, then agent start; on agent_pane_busy wait again until the deadline.

    Never sends agent start while the shell is not available. Raises Fail with the foreground
    processes when the deadline passes."""
    tries, busy = 0, None
    while True:
        if not wait_shell(pane, deadline):
            why = f"{busy} ({tries} tries in {READY_WAIT:g} s)" if busy else f"shell not available after {READY_WAIT:g} s"
            raise Fail(f"agent not ready in {pane}: {why}; {foreground(pane)}")
        st = herdr("agent", "start", name, "--kind", "claude", "--pane", pane, "--timeout", "60000", "--", *extra, check=False)
        tries += 1
        if st.get("error", {}).get("code") != "agent_pane_busy":
            return st
        busy = st["error"]
        sleep(START_GAP)


def run(label, name, cwd, handoff, issue, extra, created):
    tab = herdr("tab", "create", "--workspace", WS, "--label", label, "--cwd", cwd)
    deadline = clock() + READY_WAIT
    created["tab"] = find_key(tab, "tab_id")
    pane = find_pane(tab)
    if not pane:
        raise Fail(f"no pane id in {tab}")
    st = start_agent(name, pane, extra, deadline)
    code = st.get("error", {}).get("code")
    if code == "agent_name_taken":
        raise Fail(f"agent name {name} taken; pick another (e.g. nf-{name})")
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


def resumed_elsewhere(extra):
    """Pane already running the session given by --resume, or None (2026-12-24: swe-270 opened twice)."""
    if "--resume" not in extra or extra.index("--resume") + 1 >= len(extra):
        return None
    sid = extra[extra.index("--resume") + 1]
    for a in herdr("agent", "list", check=False).get("result", {}).get("agents", []):
        if (a.get("agent_session") or {}).get("value") == sid:
            return a.get("pane_id") or "?"
    return None


def main():
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8", errors=stream.errors)  # errors would reset to strict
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
    if (busy := resumed_elsewhere(extra)):
        sys.exit(f"AGENT_TAB FAIL session already running in {busy}; prompt that pane instead")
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
