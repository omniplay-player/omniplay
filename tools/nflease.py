#!/usr/bin/env python3
"""Playback lease per service (netflix, disney). Only lead grants it; per service one lease and
one license at a time. The leases of 2 services may exist at the same time (REQ-MSV-030).

  nflease.py status [--service S] [--slot trial]  the holder of each service (all services without --service)
  nflease.py grant <TaskID> <role|pane> [--minutes N] [--service S]  (lead only)  give the lease (expires after N min, default 120)
  nflease.py revoke [reason] [--service S] (lead only)  take the lease back; a running playback gets SIGINT (license released)
  nflease.py run [--service S] -- <command...>  (holder)  run one playback of the service under its lock
  nflease.py return [note] [--service S]   (holder)     give the lease back, notify lead

Trial slot (REQ-MSV-032, lead decision 90, issue #214; per service: lead decision 98, issue #229):
a 2nd lease of the service, off by default. Every command below also takes --service disney.
  nflease.py trial on|off                  (lead only)  allow / stop new trial leases and runs
  nflease.py grant <TaskID> qa --slot trial [--minutes N]  (lead only)  only while the main holder's
                                           task starts with USER-; the holder is always the qa pane;
                                           default 30 min
  nflease.py run --slot trial -- <command...>  (holder)  one headless trial playback, at most
                                           NF_TRIAL_MAX s (default 30); the quota error stops it
                                           (Netflix E123; Disney+ PlayError::Quota)
  nflease.py return [note] --slot trial    (holder)     refused while the trial playback runs or
                                           after it ended abnormally (lead revokes it then)
  nflease.py revoke [reason] --slot trial  (lead only)  signals only the trial playback (pid and start
                                           time must match the record)
  nflease.py unblock --slot trial          (lead only)  lift a block (E123 or Quota: not before 10 min;
                                           never while the playback still runs). `clear` is the same command
Without `--slot trial` every command works on the main slot exactly as before; the trial slot has
its own files (Netflix: lease-trial.json, lease-trial.lock, state-trial.lock, trial.json holds
on/off, account.lock; Disney+: lease-disney-trial.json, lease-disney-trial.lock,
state-disney-trial.lock, trial-disney.json, account-disney.lock). The account lock orders the
steps that read both slots of the service (trial grant and run, main grant). A main grant is
refused while the trial slot is held (at most 2 leases per service). The quota error or a license
without "license released" in the trial blocks new trial leases and runs and notifies lead and
the coordinator; nothing retries. The main slot's playback is never signalled by trial commands.
A trial playback whose wrapper is gone (a recorded pid, but nobody holds lease-trial.lock) is an
abnormal end: the slot is blocked and lead and the coordinator are told. The wrapper turns SIGTERM
and SIGHUP into the normal stop (SIGINT, then its end record), and the playback gets SIGINT from
the kernel when the wrapper dies (PR_SET_PDEATHSIG), so it cannot outlive it unlimited.
The main slot's `run` does not wait for the trial's NF_LEASE_GAP (the main slot is the user's
playback; it is not held back) but prints a warning; a main `grant` while the trial slot is blocked
or has an unreleased license works, warns and tells lead.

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
import contextlib
import ctypes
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
# quota: the log of "too many concurrent streams" (block reason qname). Disney+: the Display text of
# PlayError::Quota (src/disney_play.rs), printed as "[engine] ..." / "[disney] license failed: ...".
SERVICES = {"netflix": {"suffix": "", "label": "NETFLIX", "name": "Netflix", "ok": re.compile(r"license ok"),
                        "quota": re.compile(r"E123|CONCURRENT_STREAM_QUOTA_EXCEEDED"), "qname": "E123"},
            "disney": {"suffix": "-disney", "label": "DISNEY+", "name": "Disney+",
                       "ok": re.compile(r"\[disney\] license \d+ bytes"),
                       "quota": re.compile(r"同時播放的裝置數已達上限"), "qname": "Quota"}}
SVC = "netflix"  # set from --service before the command runs
S = SERVICES[SVC]
SLOT = "main"  # set from --slot before the command runs
GAP = int(os.environ.get("NF_LEASE_GAP", "300"))
ME = os.environ.get("HERDR_PANE_ID", "")
TRIAL_PREFIX = "USER-"  # the trial slot is granted only while a task with this prefix holds the main slot
TRIAL_MAX = int(os.environ.get("NF_TRIAL_MAX", "30"))  # seconds of one trial playback
E123_WAIT = 600  # seconds after a quota error (E123, Quota) before lead may clear the trial block
QUOTA = ("E123", "Quota")  # block reasons of a quota error


def die(msg):
    print(f"LEASE FAIL {msg}")
    sys.exit(1)


def option(a, name, values):
    """(value or None, args without `name value`). For `run` only the words before `--` are options."""
    end = a.index("--") if "--" in a else len(a)
    if name not in a[:end]:
        return None, a
    i = a.index(name)
    if i + 1 >= end or a[i + 1] not in values:
        die(f"{name} needs one of: {', '.join(values)}")
    return a[i + 1], a[:i] + a[i + 2:]


def service(a):
    """(service, args without `--service S`)."""
    v, a = option(a, "--service", list(SERVICES))
    return v or "netflix", a


def path(name, slot=None):
    """State file of the service and slot: lease.json -> lease-disney.json, lease-trial.json
    (netflix main: the names before M4)."""
    stem, ext = name.split(".")
    trial = "-trial" if (slot or SLOT) == "trial" else ""
    return STATE / f"{stem}{S['suffix']}{trial}.{ext}"


def load(slot=None):
    try:
        return json.loads(path("lease.json", slot).read_text())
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


@contextlib.contextmanager
def account():
    """Orders the steps that read both slots of the service (trial grant/run/return/revoke, main grant)."""
    STATE.mkdir(parents=True, exist_ok=True)
    with open(path("account.lock", "main"), "w") as lk:
        fcntl.flock(lk, fcntl.LOCK_EX)
        yield


def running(slot=None):
    """True while a `run` of the slot holds its playback lock (alive; a dead pid holds no lock)."""
    f = path("lease.lock", slot)
    if not f.exists():
        return False
    with open(f, "a") as lk:
        try:
            fcntl.flock(lk, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            return True
        fcntl.flock(lk, fcntl.LOCK_UN)
        return False


def start_time(pid):
    """Start time of pid (clock ticks after boot, /proc/<pid>/stat field 22); None when gone (or a zombie)."""
    try:
        f = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
        return None if f[0] == "Z" else int(f[19])
    except (OSError, IndexError, ValueError):
        return None


def trial_on():
    try:
        return json.loads(path("trial.json", "main").read_text()).get("enabled") is True
    except Exception:
        return False


def opt():
    """The --service option in messages ("" for Netflix, as before)."""
    return "" if SVC == "netflix" else f" --service {SVC}"


def now():
    return time.strftime("%Y-%m-%d %H:%M:%S")


def alert(msg):
    """Tell lead and the coordinator, and print a warning."""
    prompt(ROLES["lead"], msg)
    prompt(ROLES["coordinator"], msg)
    print(f"LEASE WARN {msg}", file=sys.stderr)


def orphan(mine=False):
    """With account.lock held, SLOT trial: (pid, alive) of a trial playback that ended without a
    record (its wrapper is gone: nobody holds the trial lock, or `mine`: this process holds it), else
    None. The first time, the slot is blocked (abnormal) and lead and the coordinator are told.
    alive: the recorded pid still runs with the recorded start time (the same process, not a reuse)."""
    t = load()
    if not (t.get("running_pid") or t.get("running")) or (not mine and running("trial")):
        return None
    pid, st = t.get("running_pid"), t.get("running_start")
    alive = bool(pid) and st is not None and start_time(pid) == st
    if (t.get("blocked") or {}).get("reason") != "abnormal":
        note = f"trial run {t.get('running')} ended without a record" + (f"; pid {pid} still runs" if alive else "")
        update(lambda d: d.__setitem__("blocked", {"reason": "abnormal", "ts": time.time(), "note": note}))
        alert(f"{S['label']} 試用異常結束：{note}。第 2 路已封鎖，不重試；lead 確認後執行 nflease.py unblock{opt()} --slot trial")
    return pid, alive


def hms(ts):
    return time.strftime("%H:%M:%S", time.localtime(ts))


def prompt(pane, text):
    subprocess.run([os.environ.get("HERDR_BIN_PATH") or "herdr", "agent", "prompt", pane, text],
                   capture_output=True, timeout=15)


def require_lead():
    if ME != ROLES["lead"] and os.environ.get("NF_LEASE_ADMIN") != "1":
        die(f"only lead ({ROLES['lead']}) grants or revokes the lease; you are {ME or '?'}")


def c_status(_, every=False):
    """Netflix lines without a prefix (as before M4), the lines of another service start with its
    name ("disney holder: none"), the trial slot's lines with "trial " ("disney trial ") (only once it
    was used or switched on).
    every (no --service): all services, Netflix first."""
    global S
    for name in (SERVICES if every else [SVC]):
        S = SERVICES[name]
        p = "" if name == "netflix" else f"{name} "
        if SLOT == "main":
            status_lines(p, load())
        if SLOT == "trial" or path("trial.json", "main").exists() or path("lease.json", "trial").exists():
            trial_status(p + "trial")


def status_lines(p, d):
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


def trial_status(p):
    d = load("trial")
    print(f"{p}: {'on' if trial_on() else 'off'}")
    h = d.get("holder")
    if h:
        print(f"{p} holder: {h['task']} {h['pane']} since {h['since']} expires {h.get('expires', '-')}"
              + (" (EXPIRED)" if expired(h) else "") + f" runs {h.get('runs', 0)}")
    b = d.get("blocked")
    if b:
        after = f"; lead may clear after {hms(b['ts'] + E123_WAIT)}" if b["reason"] in QUOTA else "; lead clears after checking"
        print(f"{p} BLOCKED: {b['reason']} at {hms(b['ts'])}{after}: {b.get('note', '')}")
    for k, v in (("UNRELEASED", d.get("unreleased")), ("running", d.get("running"))):
        if v:
            print(f"{p} {k}: {v}")
    if d.get("last_end"):
        print(f"{p} last playback ended {hms(d['last_end'])}")


def expired(h):
    return "expires_ts" in h and time.time() > h["expires_ts"]


def c_trial(a):
    require_lead()
    if SLOT != "main" or a not in (["on"], ["off"]):
        die("usage: trial on|off [--service S]")
    with account():
        STATE.mkdir(parents=True, exist_ok=True)
        path("trial.json", "main").write_text(json.dumps({"enabled": a == ["on"], "by": ME or "admin", "since": now()}))
    print(f"{S['name']} trial {a[0]}")


def c_grant(a):
    require_lead()
    minutes = 30 if SLOT == "trial" else 120
    if "--minutes" in a:
        i = a.index("--minutes")
        minutes = int(a[i + 1])
        a = a[:i] + a[i + 2:]
    if len(a) != 2:
        die("usage: grant <TaskID> <role|pane> [--minutes N]")
    task, who = a
    pane = ROLES.get(who, who)
    if SLOT == "trial":
        return grant_trial(task, pane, minutes)
    with account():
        d = load()
        if d.get("holder"):
            h = d["holder"]
            die(f"lease already held by {h['task']} {h['pane']} since {h['since']}; revoke or wait for return")
        t = load("trial")
        if t.get("holder"):
            h = t["holder"]
            die(f"{S['name']} trial slot is held by {h['task']} {h['pane']}; at most 2 {S['name']} leases: return or revoke it (--slot trial) first")
        exp = time.time() + minutes * 60
        d["holder"] = {"task": task, "pane": pane, "since": now(), "expires_ts": exp,
                       "expires": time.strftime("%H:%M", time.localtime(exp))}
        save(d)
    print(f"granted {task} to {pane} until {d['holder']['expires']}" + ("" if SVC == "netflix" else f" ({SVC})"))
    if t.get("blocked") or t.get("unreleased"):
        why = t.get("unreleased") or f"{t['blocked']['reason']}: {t['blocked'].get('note', '')}"
        msg = f"{S['label']} 原路核准 {task}，但第 2 路有未解除的警示（{why}）。名額可能還被占住"
        print(f"LEASE WARN {msg}", file=sys.stderr)
        prompt(ROLES["lead"], msg)
    prompt(pane, f"{S['label']} 核准 {task}。播放指令：{ROOT}/tools/nflease.py run{opt()} -- {ROOT}/tools/headless.sh omniplay play <id>（rc 用 omniplay-rc）。"
                 f"一次一部，播完確認 license released。租約 {d['holder']['expires']} 到期，做完或到期一定要執行 {ROOT}/tools/nflease.py return{opt()}；lead 可隨時收回")


def trial_ready(main, t):
    """Reason the trial slot may not be granted or run now, else None (account lock held)."""
    if not trial_on():
        return f"{S['name']} trial is off; lead runs: nflease.py trial on{opt()}"
    h = main.get("holder")
    if not h or not h["task"].startswith(TRIAL_PREFIX):
        return f"the trial slot needs the main {S['name']} lease held by a {TRIAL_PREFIX} task; main holder: {h['task'] if h else 'none'}"
    if main.get("unreleased"):
        return f"main slot has an unreleased license: {main['unreleased']}"
    b = t.get("blocked")
    if b:
        return f"trial blocked by {b['reason']} at {hms(b['ts'])}; lead checks and runs: nflease.py unblock{opt()} --slot trial"
    return None


def grant_trial(task, pane, minutes):
    if pane != ROLES["qa"]:
        die(f"the trial slot is only for the qa pane ({ROLES['qa']}); not {pane}")
    with account():
        orphan()
        t = load()
        if t.get("holder"):
            h = t["holder"]
            die(f"trial slot already held by {h['task']} {h['pane']} since {h['since']}; at most 2 {S['name']} leases")
        why = trial_ready(load("main"), t)
        if why:
            die(why)
        exp = time.time() + minutes * 60
        t["holder"] = {"task": task, "pane": pane, "since": now(), "expires_ts": exp,
                       "expires": time.strftime("%H:%M", time.localtime(exp)), "runs": 0}
        save(t)
    print(f"granted {task} to {pane} until {t['holder']['expires']} (trial" + ("" if SVC == "netflix" else f", {SVC}") + ")")
    prompt(pane, f"{S['label']} 試用核准 {task}（第 2 路）。只能播 1 次、最長 {TRIAL_MAX} 秒：{ROOT}/tools/nflease.py run{opt()} --slot trial -- "
                 f"{ROOT}/tools/headless.sh omniplay play <id>。出現 {S['qname']}（同時播放數超過上限）或沒有 license released 時停止並等 lead。"
                 f"租約 {t['holder']['expires']} 到期，做完一定要執行 {ROOT}/tools/nflease.py return{opt()} --slot trial")


def c_revoke(a):
    require_lead()
    if SLOT == "trial":
        return revoke_trial(a)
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


def revoke_trial(a):
    """Signals only the recorded trial playback, and only when its start time still matches (a
    reused pid gets nothing). The holder stays while the playback still runs. A playback whose
    wrapper is gone gets SIGINT itself; the slot stays blocked, as nobody saw "license released"."""
    if running("trial"):
        t = load()
        pid, st = t.get("running_pid"), t.get("running_start")
        if pid and st is not None and start_time(pid) == st:
            os.kill(pid, signal.SIGINT)
            print(f"sent SIGINT to trial playback pid {pid}")
        else:
            print(f"trial pid {pid} does not match the recorded playback; no signal")
        for _ in range(120):
            if not running("trial"):
                break
            time.sleep(0.25)
        else:
            die("trial playback still running after 30 s; holder kept")
    with account():
        o = orphan()
    if o and o[1]:
        pid, st = o[0], load()["running_start"]
        os.kill(pid, signal.SIGINT)
        print(f"sent SIGINT to trial playback pid {pid} (its wrapper is gone)")
        for _ in range(120):
            if start_time(pid) != st:
                break
            time.sleep(0.25)
        else:
            die(f"trial playback pid {pid} still running after 30 s; holder and block kept")
    with account():
        h = update(lambda d: [d.pop(k, None) for k in ("running", "running_pid", "running_start")] and d.pop("holder", None))
    print(f"revoked {h['task']} from {h['pane']} (trial)" if h else "no trial lease")
    if o:
        print(f"trial stays blocked (abnormal): nobody saw \"license released\"; lead checks the account, then: nflease.py unblock{opt()} --slot trial")
    if h:
        prompt(h["pane"], f"{S['label']} 試用租約 {h['task']} 已收回（{' '.join(a) or 'lead'}）。停止試播")


def c_return(a):
    if SLOT == "trial":
        return return_trial(a)
    d = load()
    h = d.get("holder")
    if not h or h["pane"] != ME:
        die("you do not hold the lease")
    d.pop("holder")
    d.pop("unreleased", None)
    save(d)
    print(f"returned {h['task']}")
    prompt(ROLES["lead"], f"{S['label']} 歸還 {h['task']}（{h['pane']}）。{' '.join(a)}")


def return_trial(a):
    with account():
        t = load()
        h = t.get("holder")
        if not h or h["pane"] != ME:
            die(f"you do not hold the {S['name']} trial lease")
        if running("trial"):
            die("the trial playback is still running; wait for it to end (or lead revokes it)")
        if orphan():
            die(f"the trial playback ended abnormally (no end record); the slot is blocked. Ask lead: herdr agent prompt {ROLES['lead']} \"{S['label']} 試用異常 {h['task']}\" (lead runs revoke{opt()} --slot trial)")
        h = update(lambda d: [d.pop(k, None) for k in ("running", "running_pid", "running_start")] and d.pop("holder", None))
    print(f"returned {h['task']} (trial)")  # a block and an unreleased note stay until lead clears them
    prompt(ROLES["lead"], f"{S['label']} 試用歸還 {h['task']}（{h['pane']}）。{' '.join(a)}")


def c_unblock(a):
    require_lead()
    if SLOT != "trial":
        die("usage: unblock --slot trial [--service S]")
    with account():
        o = orphan()
        if running("trial") or (o and o[1]):
            die(f"the trial playback still runs; revoke it first: nflease.py revoke{opt()} --slot trial")
        b = load().get("blocked")
        if not b:
            die("the trial slot is not blocked")
        if b["reason"] in QUOTA and time.time() < b["ts"] + E123_WAIT:
            die(f"{b['reason']} at {hms(b['ts'])}; wait until {hms(b['ts'] + E123_WAIT)} (10 min), then lead re-evaluates")
        update(lambda d: [d.pop(k, None) for k in ("blocked", "unreleased", "running", "running_pid", "running_start")])
    print(f"cleared trial block ({b['reason']})")


def c_run(a):
    if a[:1] == ["--"]:
        a = a[1:]
    if not a:
        die("usage: run -- <command...>")
    # The playback may play only the leased service (DEF-LEASE-SVC-GUARD); both slots inherit it.
    os.environ["OMNIPLAY_PLAY_ONLY"] = SVC
    STATE.mkdir(parents=True, exist_ok=True)
    lock = open(path("lease.lock"), "w")
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        die(f"another {S['name']} {'trial ' if SLOT == 'trial' else ''}playback is running: {load().get('running')}")
    if SLOT == "trial":
        return run_trial(a)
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
    tl = load("trial").get("last_end")
    if tl and time.time() - tl < GAP:  # the user's playback is not held back by the trial
        print(f"LEASE WARN {S['name']} trial playback ended {int(time.time() - tl)} s ago (NF_LEASE_GAP={GAP}); the main slot is not held back", file=sys.stderr)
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


def run_trial(a):
    """One trial playback (the trial lock is held): checks under the account lock, at most TRIAL_MAX s,
    the quota error (Netflix E123, Disney+ Quota) stops it at once, the quota error / unreleased /
    abnormal end block the slot. No retry."""
    with account():
        main, t = load("main"), load()
        h = t.get("holder")
        if not h:
            die(f'no trial lease; ask lead: herdr agent prompt {ROLES["lead"]} "{S["label"]} 試用申請 <TaskID>"')
        if h["pane"] != ME:
            die(f"trial lease is held by {h['task']} {h['pane']}, not you ({ME or '?'})")
        if expired(h):
            die(f"trial lease expired at {h['expires']}; run nflease.py return{opt()} --slot trial")
        if orphan(mine=True):  # the last trial wrapper died without recording the end
            die("the previous trial playback ended abnormally; blocked until lead unblocks it")
        if h.get("runs", 0) >= 1:
            die(f"the trial allows one playback; it already ran. Return it: nflease.py return{opt()} --slot trial")
        why = trial_ready(main, t)
        if why:
            die(why)
        for name, d in (("main", main), ("trial", t)):
            if d.get("last_end") and time.time() - d["last_end"] < GAP:
                die(f"{name} playback ended {int(time.time() - d['last_end'])} s ago; wait {int(GAP - (time.time() - d['last_end']))} s (NF_LEASE_GAP={GAP})")
        parent = os.getpid()

        def deathsig():  # in the child: SIGINT when this wrapper dies (also by SIGKILL)
            ctypes.CDLL(None).prctl(1, signal.SIGINT)  # PR_SET_PDEATHSIG
            if os.getppid() != parent:
                os.kill(os.getpid(), signal.SIGINT)
        # Own session (as the main slot): a terminal Ctrl-C reaches only this wrapper, which forwards
        # it once. The death signal covers the wrapper's end. State is written only after Popen worked.
        try:
            p = subprocess.Popen(a, stdout=subprocess.PIPE, stderr=subprocess.PIPE, start_new_session=True,
                                 preexec_fn=deathsig)
        except OSError as e:
            die(f"cannot start {a[0]}: {e}")
        st = start_time(p.pid)

        def start(d):
            d["holder"]["runs"] = d["holder"].get("runs", 0) + 1
            d.update(running=f"{h['task']} {ME} pid {os.getpid()} since {now()}", running_pid=p.pid, running_start=st)
        update(start)
    seen = {"ok": False, "released": False, "quota": False, "stop": None}

    def stop(why):
        if not seen["stop"] and p.poll() is None:
            seen["stop"] = why
            p.send_signal(signal.SIGINT)  # the player releases the license on SIGINT

    def pump(src, dst):
        for line in iter(src.readline, b""):
            try:
                dst.buffer.write(line)
                dst.flush()
            except OSError:  # the terminal is gone (SIGHUP): keep reading for the license lines
                pass
            x = line.decode("utf-8", "replace")
            if S["ok"].search(x):
                seen["ok"] = True
            if "license released" in x:
                seen["released"] = True
            if S["quota"].search(x):
                seen["quota"] = True
                stop(S["qname"])

    ts = [threading.Thread(target=pump, args=(p.stdout, sys.stdout)),
          threading.Thread(target=pump, args=(p.stderr, sys.stderr))]
    for x in ts:
        x.start()
    timer = threading.Timer(TRIAL_MAX, stop, args=(f"{TRIAL_MAX} s limit",))
    timer.start()
    for sig in (signal.SIGTERM, signal.SIGHUP):  # stop as usual: SIGINT, then the end record
        signal.signal(sig, lambda n, _f: stop(signal.Signals(n).name))
    while True:
        try:
            rc = p.wait(timeout=TRIAL_MAX + 30)
            break
        except subprocess.TimeoutExpired:  # did not end after SIGINT: kill the group
            os.killpg(p.pid, signal.SIGKILL)
        except KeyboardInterrupt:
            stop("Ctrl-C")
    timer.cancel()
    for x in ts:
        x.join()
    bad = seen["ok"] and not seen["released"]
    note = f"{h['task']} {ME} ended {now()} exit {rc}" + (f" (stopped: {seen['stop']})" if seen["stop"] else "")

    def fin(d):
        for k in ("running", "running_pid", "running_start"):
            d.pop(k, None)
        d["last_end"] = time.time()
        if seen["quota"]:
            d["blocked"] = {"reason": S["qname"], "ts": time.time(), "note": note}
        elif bad:
            d["unreleased"] = f"{note}: {'license ok' if SVC == 'netflix' else f'[{SVC}] license'} without license released"
            d["blocked"] = {"reason": "unreleased", "ts": time.time(), "note": note}
    update(fin)
    msg = None
    lic = "license ok" if SVC == "netflix" else f"[{SVC}] license"
    if seen["quota"]:
        msg = f"{S['label']} 試用 {S['qname']}：{note}。第 2 路已停止，不重試；至少 10 分鐘後由 lead 評估（nflease.py unblock{opt()} --slot trial）"
    elif bad:
        msg = f"{S['label']} 試用警告：{note}：{lic} without license released。第 2 路已封鎖，lead 確認釋放後再 unblock"
    if msg:
        alert(msg)
    sys.exit(rc)


cmds = {"status": c_status, "grant": c_grant, "revoke": c_revoke, "return": c_return, "run": c_run,
        "trial": c_trial, "unblock": c_unblock, "clear": c_unblock}
if len(sys.argv) < 2 or sys.argv[1] not in cmds:
    print(__doc__)
    sys.exit(1)
SVC, args = service(sys.argv[2:])
S = SERVICES[SVC]
slot_opt, args = option(args, "--slot", ["main", "trial"])
SLOT = slot_opt or "main"
if sys.argv[1] == "status":
    c_status(args, every=SVC == "netflix" and slot_opt is None and args == sys.argv[2:])  # no --service: all services
else:
    cmds[sys.argv[1]](args)
