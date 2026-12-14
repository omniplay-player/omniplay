#!/usr/bin/env python3
"""Netflix playback lease. Only lead grants it; one lease and one license at a time.

  nflease.py status
  nflease.py grant <TaskID> <role|pane> [--minutes N]  (lead only)  give the lease (expires after N min, default 120)
  nflease.py revoke [reason]              (lead only)  take the lease back; a running playback gets SIGINT (license released)
  nflease.py run -- <command...>          (holder)     run one Netflix playback under the lock
  nflease.py return [note]                (holder)     give the lease back, notify lead

`run` refuses when: the caller's pane is not the holder, another playback holds the lock,
or the previous playback ended less than NF_LEASE_GAP seconds ago (default 300; E123 on
2026-12-14 came 0-2 min after a released license), or the lease expired.
`run` watches the output: "license ok" without a later "license released" is recorded as
`unreleased` and reported to lead and the coordinator. State: ~/.local/state/nfplay/lease.json.
User rule (2026-12-14): lead approves leases; one at a time; the lease must always come back;
lead may demand it back at any time (revoke).
"""
import fcntl
import signal
import threading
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
    tmp = FILE.with_suffix(f".tmp{os.getpid()}")
    tmp.write_text(json.dumps(d, ensure_ascii=False, indent=1))
    tmp.replace(FILE)


def update(fn):
    """Read-modify-write the state under a short lock (separate from the playback lock)."""
    STATE.mkdir(parents=True, exist_ok=True)
    with open(STATE / "state.lock", "w") as lk:
        fcntl.flock(lk, fcntl.LOCK_EX)
        d = load()
        r = fn(d)
        save(d)
        return r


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
    print(f"holder: {h['task']} {h['pane']} since {h['since']} expires {h.get('expires', '-')}"
          + (" (EXPIRED)" if h and expired(h) else "") if h else "holder: none")
    if d.get("unreleased"):
        print(f"UNRELEASED: {d['unreleased']}")
    if d.get("running"):
        print(f"running: {d['running']}")
    if d.get("last_end"):
        left = GAP - (time.time() - d["last_end"])
        print(f"last playback ended {time.strftime('%H:%M:%S', time.localtime(d['last_end']))}"
              + (f"; next license allowed in {int(left)} s" if left > 0 else ""))


def expired(h):
    return "expires_ts" in h and time.time() > h["expires_ts"]


def c_grant(a):
    require_lead()
    minutes = 120
    if "--minutes" in a:
        i = a.index("--minutes")
        minutes = int(a[i + 1])
        a = a[:i] + a[i + 2:]
    if len(a) != 2:
        die("usage: grant <TaskID> <role|pane> [--minutes N]")
    task, who = a
    pane = ROLES.get(who, who)
    d = load()
    if d.get("holder"):
        h = d["holder"]
        die(f"lease already held by {h['task']} {h['pane']} since {h['since']}; revoke or wait for return")
    exp = time.time() + minutes * 60
    d["holder"] = {"task": task, "pane": pane, "since": now(), "expires_ts": exp,
                   "expires": time.strftime("%H:%M", time.localtime(exp))}
    save(d)
    print(f"granted {task} to {pane} until {d['holder']['expires']}")
    prompt(pane, f"NETFLIX 核准 {task}。播放指令：{ROOT}/tools/nflease.py run -- {ROOT}/tools/headless.sh omniplay play <id>（rc 用 omniplay-rc）。"
                 f"一次一部，播完確認 license released。租約 {d['holder']['expires']} 到期，做完或到期一定要執行 {ROOT}/tools/nflease.py return；lead 可隨時收回")


def c_revoke(a):
    require_lead()
    d = load()
    pid = d.get("running_pid")
    if pid:
        try:
            os.kill(pid, signal.SIGINT)
            print(f"sent SIGINT to running playback pid {pid}")
            for _ in range(60):
                time.sleep(0.5)
                os.kill(pid, 0)
            print(f"pid {pid} still running after 30 s")
        except ProcessLookupError:
            pass
        for _ in range(20):  # let `run` record the end of the playback first
            if not load().get("running_pid"):
                break
            time.sleep(0.25)
    h = update(lambda d: d.pop("holder", None))
    print(f"revoked {h['task']} from {h['pane']}" if h else "no lease")
    if h:
        prompt(h["pane"], f"NETFLIX 租約 {h['task']} 已收回（{' '.join(a) or 'lead'}）。停止播放")


def c_return(a):
    d = load()
    h = d.get("holder")
    if not h or h["pane"] != ME:
        die("you do not hold the lease")
    d.pop("holder")
    d.pop("unreleased", None)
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
    if expired(h):
        die(f"lease expired at {h['expires']}; run nflease.py return and ask lead again")
    if d.get("last_end") and time.time() - d["last_end"] < GAP:
        die(f"previous playback ended {int(time.time() - d['last_end'])} s ago; wait {int(GAP - (time.time() - d['last_end']))} s (NF_LEASE_GAP={GAP})")
    update(lambda d: d.__setitem__("running", f"{h['task']} {ME} pid {os.getpid()} since {now()}"))
    seen = {"ok": False, "released": False}

    def pump(src, dst):
        for line in iter(src.readline, b""):
            dst.buffer.write(line)
            dst.flush()
            t = line.decode("utf-8", "replace")
            if "license ok" in t:
                seen["ok"] = True
            if "license released" in t:
                seen["released"] = True

    # Own process group: a terminal Ctrl-C reaches only this wrapper, which forwards it once.
    # (Without this the child got SIGINT twice, and a second Ctrl-C skips the license release.)
    p = subprocess.Popen(a, stdout=subprocess.PIPE, stderr=subprocess.PIPE, start_new_session=True)
    update(lambda d: d.__setitem__("running_pid", p.pid))
    ts = [threading.Thread(target=pump, args=(p.stdout, sys.stdout)),
          threading.Thread(target=pump, args=(p.stderr, sys.stderr))]
    for t in ts:
        t.start()
    while True:
        try:
            rc = p.wait()
            break
        except KeyboardInterrupt:
            p.send_signal(signal.SIGINT)
    for t in ts:
        t.join()
    bad = seen["ok"] and not seen["released"]
    note = f"{h['task']} {ME} ended {now()} exit {rc}: license ok without license released"

    def fin(d):
        d.pop("running", None)
        d.pop("running_pid", None)
        d["last_end"] = time.time()
        if bad:
            d["unreleased"] = note
    update(fin)
    if bad:
        msg = f"NETFLIX 警告：{note}。名額可能被占住到伺服器逾時"
        prompt(ROLES["lead"], msg)
        prompt(ROLES["coordinator"], msg)
        print(f"LEASE WARN {msg}", file=sys.stderr)
    sys.exit(rc)


cmds = {"status": c_status, "grant": c_grant, "revoke": c_revoke, "return": c_return, "run": c_run}
if len(sys.argv) < 2 or sys.argv[1] not in cmds:
    print(__doc__)
    sys.exit(1)
cmds[sys.argv[1]](sys.argv[2:])
