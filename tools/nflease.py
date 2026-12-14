#!/usr/bin/env python3
"""Netflix playback lease. Only lead grants it; one lease and one license at a time.

  nflease.py status
  nflease.py grant <TaskID> <role|pane>   (lead only)  give the lease, notify the holder
  nflease.py revoke [reason]              (lead only)  take the lease back
  nflease.py run -- <command...>          (holder)     run one Netflix playback under the lock
  nflease.py return [note]                (holder)     give the lease back, notify lead

`run` refuses when: the caller's pane is not the holder, another playback holds the lock,
or the previous playback ended less than NF_LEASE_GAP seconds ago (default 300; E123 on
2026-12-14 came 0-2 min after a released license). State: ~/.local/state/nfplay/lease.json.
"""
import fcntl
import json
import os
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ROLES = json.loads((ROOT / "tools/hooks/roles.json").read_text())
STATE = Path(os.environ.get("NF_LEASE_DIR", Path.home() / ".local/state/nfplay"))
FILE = STATE / "lease.json"
LOCK = STATE / "lease.lock"
GAP = int(os.environ.get("NF_LEASE_GAP", "300"))
ME = os.environ.get("HERDR_PANE_ID", "")


def die(msg):
    print(f"LEASE FAIL {msg}")
    sys.exit(1)


def load():
    try:
        return json.loads(FILE.read_text())
    except Exception:
        return {}


def save(d):
    STATE.mkdir(parents=True, exist_ok=True)
    tmp = FILE.with_suffix(".tmp")
    tmp.write_text(json.dumps(d, ensure_ascii=False, indent=1))
    tmp.replace(FILE)


def now():
    return time.strftime("%Y-%m-%d %H:%M:%S")


def prompt(pane, text):
    subprocess.run([os.environ.get("HERDR_BIN_PATH") or "herdr", "agent", "prompt", pane, text],
                   capture_output=True, timeout=15)


def require_lead():
    if ME != ROLES["lead"] and os.environ.get("NF_LEASE_ADMIN") != "1":
        die(f"only lead ({ROLES['lead']}) grants or revokes the lease; you are {ME or '?'}")


def c_status(_):
    d = load()
    h = d.get("holder")
    print(f"holder: {h['task']} {h['pane']} since {h['since']}" if h else "holder: none")
    if d.get("running"):
        print(f"running: {d['running']}")
    if d.get("last_end"):
        left = GAP - (time.time() - d["last_end"])
        print(f"last playback ended {time.strftime('%H:%M:%S', time.localtime(d['last_end']))}"
              + (f"; next license allowed in {int(left)} s" if left > 0 else ""))


def c_grant(a):
    require_lead()
    if len(a) != 2:
        die("usage: grant <TaskID> <role|pane>")
    task, who = a
    pane = ROLES.get(who, who)
    d = load()
    if d.get("holder"):
        h = d["holder"]
        die(f"lease already held by {h['task']} {h['pane']} since {h['since']}; revoke or wait for return")
    d["holder"] = {"task": task, "pane": pane, "since": now()}
    save(d)
    print(f"granted {task} to {pane}")
    prompt(pane, f"NETFLIX 核准 {task}。播放指令：{ROOT}/tools/nflease.py run -- {ROOT}/tools/headless.sh <nfplay> play <id>。"
                 f"一次一部，播完確認 license released 後執行 {ROOT}/tools/nflease.py return")


def c_revoke(a):
    require_lead()
    d = load()
    h = d.pop("holder", None)
    save(d)
    print(f"revoked {h['task']} from {h['pane']}" if h else "no lease")
    if h:
        prompt(h["pane"], f"NETFLIX 租約 {h['task']} 已收回（{' '.join(a) or 'lead'}）。停止播放")


def c_return(a):
    d = load()
    h = d.get("holder")
    if not h or h["pane"] != ME:
        die("you do not hold the lease")
    d.pop("holder")
    save(d)
    print(f"returned {h['task']}")
    prompt(ROLES["lead"], f"NETFLIX 歸還 {h['task']}（{h['pane']}）。{' '.join(a)}")


def c_run(a):
    if a[:1] == ["--"]:
        a = a[1:]
    if not a:
        die("usage: run -- <command...>")
    STATE.mkdir(parents=True, exist_ok=True)
    lock = open(LOCK, "w")
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        die(f"another Netflix playback is running: {load().get('running')}")
    d = load()
    h = d.get("holder")
    if not h:
        die("no lease; ask lead: herdr agent prompt w1A:p8 \"NETFLIX 申請 <TaskID>\"")
    if h["pane"] != ME:
        die(f"lease is held by {h['task']} {h['pane']}, not you ({ME or '?'})")
    if d.get("last_end") and time.time() - d["last_end"] < GAP:
        die(f"previous playback ended {int(time.time() - d['last_end'])} s ago; wait {int(GAP - (time.time() - d['last_end']))} s (NF_LEASE_GAP={GAP})")
    d["running"] = f"{h['task']} {ME} pid {os.getpid()} since {now()}"
    save(d)
    try:
        rc = subprocess.run(a).returncode
    except KeyboardInterrupt:
        rc = 130
    d = load()
    d.pop("running", None)
    d["last_end"] = time.time()
    save(d)
    sys.exit(rc)


cmds = {"status": c_status, "grant": c_grant, "revoke": c_revoke, "return": c_return, "run": c_run}
if len(sys.argv) < 2 or sys.argv[1] not in cmds:
    print(__doc__)
    sys.exit(1)
cmds[sys.argv[1]](sys.argv[2:])
