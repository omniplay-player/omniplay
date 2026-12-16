#!/usr/bin/env python3
"""Playback lease per service (netflix, disney). Only lead grants it; per service one lease and
one license at a time. The leases of 2 services may exist at the same time (REQ-MSV-030).

  nflease.py status [--service S]          the holder of each service (all services without --service)
  nflease.py grant <TaskID> <role|pane> [--minutes N] [--service S]  (lead only)  give the lease (expires after N min, default 120)
  nflease.py revoke [reason] [--service S] (lead only)  take the lease back; a running playback gets SIGINT (license released)
  nflease.py run [--service S] -- <command...>  (holder)  run one playback of the service under its lock
  nflease.py return [note] [--service S]   (holder)     give the lease back, notify lead

Without --service the service is netflix; the usage and output for Netflix are the same as before
M4 (REQ-MSV-031). State per service: netflix lease.json, lease.lock, state.lock; disney
lease-disney.json, lease-disney.lock, state-disney.lock. The checks below apply to each service
separately (also NF_LEASE_GAP).

`run` refuses when: the caller's pane is not the holder, another playback holds the lock,
or the previous playback ended less than NF_LEASE_GAP seconds ago (default 300; E123 on
2026-12-14 came 0-2 min after a released license), or the lease expired.
`run` watches the output: the license line ("license ok"; Disney+: "[disney] license <N> bytes")
without a later "license released" is recorded as `unreleased` and reported to lead and the
coordinator. State: ~/.local/state/nfplay/ (NF_LEASE_DIR).
User rule (2026-12-14): lead approves leases; one at a time; the lease must always come back;
lead may demand it back at any time (revoke).
"""
import fcntl
import signal
import threading
import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ROLES = json.loads((ROOT / "tools/hooks/roles.json").read_text())
STATE = Path(os.environ.get("NF_LEASE_DIR", Path.home() / ".local/state/nfplay"))
# Per service: file name suffix, label of the herdr messages, name in errors, the log line of an
# obtained license (D1-PLAY prints "[disney] license <N> bytes ..."; both print "license released").
SERVICES = {"netflix": {"suffix": "", "label": "NETFLIX", "name": "Netflix", "ok": re.compile(r"license ok")},
            "disney": {"suffix": "-disney", "label": "DISNEY+", "name": "Disney+",
                       "ok": re.compile(r"\[disney\] license \d+ bytes")}}
SVC = "netflix"  # set from --service before the command runs
S = SERVICES[SVC]
GAP = int(os.environ.get("NF_LEASE_GAP", "300"))
ME = os.environ.get("HERDR_PANE_ID", "")


def die(msg):
    print(f"LEASE FAIL {msg}")
    sys.exit(1)


def service(a):
    """(service, args without `--service S`). For `run` only the words before `--` are options."""
    end = a.index("--") if "--" in a else len(a)
    if "--service" not in a[:end]:
        return "netflix", a
    i = a.index("--service")
    if i + 1 >= end or a[i + 1] not in SERVICES:
        die(f"--service needs one of: {', '.join(SERVICES)}")
    return a[i + 1], a[:i] + a[i + 2:]


def path(name):
    """State file of the service: lease.json -> lease-disney.json (netflix: the names before M4)."""
    stem, ext = name.split(".")
    return STATE / f"{stem}{S['suffix']}.{ext}"


def load():
    try:
        return json.loads(path("lease.json").read_text())
    except Exception:
        return {}


def save(d):
    STATE.mkdir(parents=True, exist_ok=True)
    tmp = path("lease.json").with_suffix(f".tmp{os.getpid()}")
    tmp.write_text(json.dumps(d, ensure_ascii=False, indent=1))
    tmp.replace(path("lease.json"))


def update(fn):
    """Read-modify-write the state under a short lock (separate from the playback lock)."""
    STATE.mkdir(parents=True, exist_ok=True)
    with open(path("state.lock"), "w") as lk:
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


def c_status(_, every=False):
    """Netflix lines without a prefix (as before M4), the lines of another service start with its
    name ("disney holder: none"). every (no --service): all services, Netflix first."""
    global S
    for name in (SERVICES if every else [SVC]):
        S = SERVICES[name]
        p = "" if name == "netflix" else f"{name} "
        d = load()
        h = d.get("holder")
        print(p + (f"holder: {h['task']} {h['pane']} since {h['since']} expires {h.get('expires', '-')}"
                   + (" (EXPIRED)" if h and expired(h) else "") if h else "holder: none"))
        if d.get("unreleased"):
            print(f"{p}UNRELEASED: {d['unreleased']}")
        if d.get("running"):
            print(f"{p}running: {d['running']}")
        if d.get("last_end"):
            left = GAP - (time.time() - d["last_end"])
            print(f"{p}last playback ended {time.strftime('%H:%M:%S', time.localtime(d['last_end']))}"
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
    print(f"granted {task} to {pane} until {d['holder']['expires']}" + ("" if SVC == "netflix" else f" ({SVC})"))
    opt = "" if SVC == "netflix" else f" --service {SVC}"
    prompt(pane, f"{S['label']} 核准 {task}。播放指令：{ROOT}/tools/nflease.py run{opt} -- {ROOT}/tools/headless.sh omniplay play <id>（rc 用 omniplay-rc）。"
                 f"一次一部，播完確認 license released。租約 {d['holder']['expires']} 到期，做完或到期一定要執行 {ROOT}/tools/nflease.py return{opt}；lead 可隨時收回")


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
        prompt(h["pane"], f"{S['label']} 租約 {h['task']} 已收回（{' '.join(a) or 'lead'}）。停止播放")


def c_return(a):
    d = load()
    h = d.get("holder")
    if not h or h["pane"] != ME:
        die("you do not hold the lease")
    d.pop("holder")
    d.pop("unreleased", None)
    save(d)
    print(f"returned {h['task']}")
    prompt(ROLES["lead"], f"{S['label']} 歸還 {h['task']}（{h['pane']}）。{' '.join(a)}")


def c_run(a):
    if a[:1] == ["--"]:
        a = a[1:]
    if not a:
        die("usage: run -- <command...>")
    STATE.mkdir(parents=True, exist_ok=True)
    lock = open(path("lease.lock"), "w")
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        die(f"another {S['name']} playback is running: {load().get('running')}")
    d = load()
    h = d.get("holder")
    if not h:
        die(f"no lease; ask lead: herdr agent prompt {ROLES['lead']} \"{S['label']} 申請 <TaskID>\"")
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
            if S["ok"].search(t):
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
    note = f"{h['task']} {ME} ended {now()} exit {rc}: {'license ok' if SVC == 'netflix' else f'[{SVC}] license'} without license released"

    def fin(d):
        d.pop("running", None)
        d.pop("running_pid", None)
        d["last_end"] = time.time()
        if bad:
            d["unreleased"] = note
    update(fin)
    if bad:
        msg = f"{S['label']} 警告：{note}。名額可能被占住到伺服器逾時"
        prompt(ROLES["lead"], msg)
        prompt(ROLES["coordinator"], msg)
        print(f"LEASE WARN {msg}", file=sys.stderr)
    sys.exit(rc)


cmds = {"status": c_status, "grant": c_grant, "revoke": c_revoke, "return": c_return, "run": c_run}
if len(sys.argv) < 2 or sys.argv[1] not in cmds:
    print(__doc__)
    sys.exit(1)
SVC, args = service(sys.argv[2:])
S = SERVICES[SVC]
if sys.argv[1] == "status":
    c_status(args, every=SVC == "netflix" and args == sys.argv[2:])  # no --service: all services
else:
    cmds[sys.argv[1]](args)
