#!/usr/bin/env python3
"""Playback lease per service (netflix, disney, appletv). Only lead grants it; per service one lease and
one license at a time. The leases of different services may exist at the same time (REQ-MSV-030).

  nflease.py status [--service S] [--slot trial]  the holder of each service (all services without --service)
  nflease.py grant <TaskID> <role|pane> [--minutes N] [--service S]  (lead only)  give the lease (expires after N min, default 120)
  nflease.py grant --self <TaskID> --minutes N [--service S]  (qa pane only, local)  take the lease yourself:
                                           nobody else holds the service, N <= 30; marked "self", lead is told.
                                           Not for --machine home|x1.
  nflease.py grant <TaskID> <remote pane> --machine home|x1 [--minutes N<=30]  (coordinator may too)  the ticket
                                           for that machine, same conditions as --self; marked "coordinator", lead is told
  nflease.py revoke [reason] [--service S] (lead only)  take the lease back; a running playback gets SIGINT (license released)
  nflease.py run [--service S] -- <command...>  (holder)  run one playback of the service under its lock
  nflease.py return [note] [--service S]   (holder)     give the lease back, notify lead; refused while
                                           the playback runs (REQ-FML-044)

Trial slot (REQ-MSV-032, lead decision 90, issue #214; per service: lead decision 98, issue #229):
a 2nd lease of the service, off by default. Every command below also takes --service disney|appletv.
  nflease.py trial on|off                  (lead only)  allow / stop new trial leases and runs
  nflease.py grant <TaskID> qa --slot trial [--minutes N]  (lead only)  only while the main holder's
                                           task starts with USER-; the holder is always the qa pane;
                                           default 30 min
  nflease.py run --slot trial -- <command...>  (holder)  one headless trial playback, at most
                                           NF_TRIAL_MAX s (default 30); the quota error stops it
                                           (Netflix E123; Disney+ PlayError::Quota;
                                           Apple TV "[appletv] quota:")
  nflease.py return [note] --slot trial    (holder)     refused while the trial playback runs or
                                           after it ended abnormally (lead revokes it then)
  nflease.py revoke [reason] --slot trial  (lead only)  signals only the trial playback (pid and start
                                           time must match the record)
  nflease.py unblock --slot trial          (lead only)  lift a block (E123 or Quota: not before 10 min;
                                           never while the playback still runs). `clear` is the same command
Without `--slot trial` every command works on the main slot exactly as before; the trial slot has
its own files (Netflix: lease-trial.json, lease-trial.lock, state-trial.lock, trial.json holds
on/off, account.lock; Disney+: lease-disney-trial.json, lease-disney-trial.lock,
state-disney-trial.lock, trial-disney.json, account-disney.lock; Apple TV: the same names with
-appletv instead of -disney). The account lock orders the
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
lease-disney.json, lease-disney.lock, state-disney.lock; appletv lease-appletv.json,
lease-appletv.lock, state-appletv.lock. The checks below apply to each service separately (also NF_LEASE_GAP).

`run` refuses when: the caller's pane is not the holder, another playback holds the lock,
or the previous playback ended less than NF_LEASE_GAP seconds ago (default 300; E123 on
2026-12-14 came 0-2 min after a released license), or the lease expired.
`run` watches the output: the license line ("license ok"; Disney+: "[disney] license <N> bytes";
Apple TV: "[appletv] license <N> bytes", or "[appletv] license requested" before the first request)
without a later "license released" is recorded as `unreleased` and reported to lead and the
coordinator. State: ~/.local/state/nfplay/ (NF_LEASE_DIR).
User rule (2026-12-14): lead approves leases; one at a time; the lease must always come back;
lead may demand it back at any time (revoke).

Playback on a Windows machine, "home" or "x1" (TD-NFLEASE-WIN, issue #469, lead decision 151;
TD-NFLEASE-X1, issue #945, lead decision 236; MACHINES below). The only record of the holder stays on
lead's machine ("local") and names the machine; that machine gets a ticket for one playback. One
lease per service across all machines.
  local (lead only):
    nflease.py grant <TaskID> <remote pane> --machine home|x1 [--service S] [--minutes 30] [--seconds 120]
                                              refused while paused-<machine> exists in $NF_WATCHDOG_DIR
                                              (default ~/.cache/omniplay/watchdog)
    nflease.py collect [--service S]          read the result from the lease's machine and release the holder
    nflease.py revoke [reason] [--service S]  stop it there, then release (kept when the machine is unreachable)
    nflease.py revoke --force [--service S]   unreachable and the ticket long over: release, record unreleased
    nflease.py confirm [note] [--service S]   lead checked the account: lift an unreleased / unverified license
  playing machine (holder): status, run -- <command...>, return [note]. grant, revoke, collect are refused there.
  playing machine (only for local, over ssh; JSON on stdin): receive, report, withdraw
The playback there gets CTRL_BREAK at min(ticket expiry, start + --seconds), on revoke, on Ctrl-C
and on the quota error; after NF_STOP_WAIT (30 s) its Job Object is terminated. NF_HOME_ROOT and
NF_X1_ROOT replace the tree (default Projects/omniplay, relative to the ssh login directory),
NF_HOME_PYTHON and NF_X1_PYTHON the python, NF_HOME_SSH and NF_X1_SSH the `ssh ... <host>` command.
NF_LEASE_ROLE=home|local (home: the playing machine) overrides the platform (win32 = playing machine)
only together with NF_LEASE_DIR (tests).

$NF_ROLES_FILE changes only who is prompted and the pane named in an "ask lead" hint. Who may
grant, revoke or hold a lease comes from tools/hooks/roles.json alone.
"""
import contextlib
import ctypes
import shlex
import signal
import threading
import json
import os
import re
import subprocess
import sys
import time
import uuid
from pathlib import Path

WIN = sys.platform == "win32"
if WIN:
    import msvcrt
    for stream in (sys.stdout, sys.stderr):  # `-I` ignores PYTHONUTF8; the ANSI code page is not enough
        stream.reconfigure(encoding="utf-8", errors="replace", newline="\n")
else:
    import fcntl

ROOT = Path(__file__).resolve().parent.parent
ROLES = json.loads((ROOT / "tools/hooks/roles.json").read_text(encoding="utf-8"))  # permission checks read only this
sys.path.insert(0, str(ROOT / "tools/hooks"))  # python -I leaves it out
from notify_roles import override

NOTIFY = override(ROLES)  # $NF_ROLES_FILE: who gets a prompt and the pane in a hint; never who may do what
STATE = Path(os.environ.get("NF_LEASE_DIR", Path.home() / ".local/state/nfplay"))
# Per service: file name suffix, label of the herdr messages, name in errors, the log line of an
# obtained license (D1-PLAY prints "[disney] license <N> bytes ..."; all print "license released").
# quota: the log of "too many concurrent streams" (block reason qname). Disney+: the Display text of
# PlayError::Quota (src/disney_play.rs), printed as "[engine] ..." / "[disney] license failed: ...".
# asked (only Apple TV, issue #1062): the line before the first license request. The service can have
# given a license whose answer never arrived, so this line needs a "license released" after it.
# A playback in a browser is not seen by `run`; it uses only grant and return.
SERVICES = {"netflix": {"suffix": "", "label": "NETFLIX", "name": "Netflix", "ok": re.compile(r"license ok"),
                        "quota": re.compile(r"E123|CONCURRENT_STREAM_QUOTA_EXCEEDED"), "qname": "E123"},
            "disney": {"suffix": "-disney", "label": "DISNEY+", "name": "Disney+",
                       "ok": re.compile(r"\[disney\] license \d+ bytes"),
                       "quota": re.compile(r"同時播放的裝置數已達上限"), "qname": "Quota"},
            "appletv": {"suffix": "-appletv", "label": "APPLE TV", "name": "Apple TV",
                        "ok": re.compile(r"\[appletv\] license \d+ bytes"),
                        "asked": re.compile(r"\[appletv\] license requested"),
                        "quota": re.compile(r"\[appletv\] quota:"), "qname": "Quota"}}
SVC = "netflix"  # set from --service before the command runs
S = SERVICES[SVC]
SLOT = "main"  # set from --slot before the command runs
GAP = int(os.environ.get("NF_LEASE_GAP", "300"))
ME = os.environ.get("HERDR_PANE_ID", "")
TRIAL_PREFIX = "USER-"  # the trial slot is granted only while a task with this prefix holds the main slot
TRIAL_MAX = int(os.environ.get("NF_TRIAL_MAX", "30"))  # seconds of one trial playback
E123_WAIT = 600  # seconds after a quota error (E123, Quota) before lead may clear the trial block
QUOTA = ("E123", "Quota")  # block reasons of a quota error
# The machines that play with a ticket: ssh host, herdr --machine name, python there.
MACHINES = {"home": {"ssh": "home", "herdr": "home", "python": "python"},
            "x1": {"ssh": "x1", "herdr": "x1", "python": "python"}}
WATCHDOG = Path(os.environ.get("NF_WATCHDOG_DIR") or Path.home() / ".cache/omniplay/watchdog")  # as in patrol.py
REMOTE_MINUTES, REMOTE_SECONDS = 30, 120  # defaults of a ticket for a remote machine
SKEW = 30  # seconds the 2 clocks may differ
STOP_WAIT = float(os.environ.get("NF_STOP_WAIT", "30"))  # CTRL_BREAK to terminating the Job Object
REVOKE_WAIT = float(os.environ.get("NF_REVOKE_WAIT", "40"))  # revoke waits this long for the remote result
FORCE_AFTER = 60  # revoke --force: this long after expiry + max_seconds


def die(msg):
    print(f"LEASE FAIL {msg}")
    sys.exit(1)


def lock(f, wait=True):
    """Exclusive lock of the open file f; False when not `wait` and another process holds it."""
    if not WIN:
        try:
            fcntl.flock(f, fcntl.LOCK_EX | (0 if wait else fcntl.LOCK_NB))
        except BlockingIOError:
            return False
        return True
    while True:
        try:
            f.seek(0)
            msvcrt.locking(f.fileno(), msvcrt.LK_NBLCK, 1)
            return True
        except OSError:
            if not wait:
                return False
            time.sleep(0.05)


def unlock(f):
    if not WIN:
        fcntl.flock(f, fcntl.LOCK_UN)
    else:
        f.seek(0)
        msvcrt.locking(f.fileno(), msvcrt.LK_UNLCK, 1)


@contextlib.contextmanager
def locked(file):
    STATE.mkdir(parents=True, exist_ok=True)
    with open(file, "a") as f:
        lock(f)
        try:
            yield
        finally:
            unlock(f)


def write_json(file, d):
    STATE.mkdir(parents=True, exist_ok=True)
    tmp = file.with_suffix(f".tmp{os.getpid()}")
    tmp.write_text(json.dumps(d, ensure_ascii=False, indent=1), encoding="utf-8")
    for _ in range(100):
        try:
            return tmp.replace(file)
        except PermissionError:  # Windows: a reader has the file open
            time.sleep(0.02)
    tmp.replace(file)


def at_player():
    """True on the machine that plays with a ticket (Windows)."""
    role = os.environ.get("NF_LEASE_ROLE")
    if role in ("home", "local") and os.environ.get("NF_LEASE_DIR"):
        return role == "home"
    return WIN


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
        return json.loads(path("lease.json", slot).read_text(encoding="utf-8"))
    except Exception:
        return {}


def save(d):
    write_json(path("lease.json"), d)


def update(fn):
    """Read-modify-write the state under a short lock (separate from the playback lock)."""
    with locked(path("state.lock")):
        d = load()
        r = fn(d)
        save(d)
        return r


@contextlib.contextmanager
def account():
    """Orders the steps that read both slots of the service (trial grant/run/return/revoke, main grant)."""
    with locked(path("account.lock", "main")):
        yield


def held(f):
    """True while another process holds the lock of file f."""
    if not f.exists():
        return False
    with open(f, "a") as lk:
        if not lock(lk, wait=False):
            return True
        unlock(lk)
        return False


def running(slot=None):
    """True while a `run` of the slot holds its playback lock (alive; a dead pid holds no lock)."""
    return held(path("lease.lock", slot))


def start_time(pid):
    """Start time of pid (clock ticks after boot, /proc/<pid>/stat field 22); None when gone (or a zombie)."""
    try:
        f = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
        return None if f[0] == "Z" else int(f[19])
    except (OSError, IndexError, ValueError):
        return None


def trial_on():
    try:
        return json.loads(path("trial.json", "main").read_text(encoding="utf-8")).get("enabled") is True
    except Exception:
        return False


def opt():
    """The --service option in messages ("" for Netflix, as before)."""
    return "" if SVC == "netflix" else f" --service {SVC}"


def now():
    return time.strftime("%Y-%m-%d %H:%M:%S")


def alert(msg):
    """Tell lead and the coordinator, and print a warning."""
    prompt(NOTIFY["lead"], msg)
    prompt(NOTIFY["coordinator"], msg)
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


def herdr():
    exe = os.environ.get("HERDR_BIN_PATH") or "herdr"
    return [sys.executable, exe] if exe.endswith(".py") else [exe]  # .py: a fake herdr of the tests


def prompt(pane, text):
    subprocess.run([*herdr(), "agent", "prompt", pane, text], capture_output=True, timeout=15)


def prompt_remote(m, pane, text):
    try:
        ok = subprocess.run([*herdr(), "--machine", MACHINES[m]["herdr"], "agent", "prompt", pane, text],
                            capture_output=True, timeout=15).returncode == 0
    except (OSError, subprocess.SubprocessError):
        ok = False
    if not ok:
        print(f"LEASE WARN could not prompt {m} pane {pane}; tell the holder yourself", file=sys.stderr)


def require_lead():
    if ME != ROLES["lead"] and (WIN or os.environ.get("NF_LEASE_ADMIN") != "1"):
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
               + (" (EXPIRED)" if h and expired(h) else "")
               + (f" machine={h['machine']} state={h.get('home_state', '?')}" if h.get("machine") else "")
               if h else "holder: none"))
    if d.get("unreleased"):
        print(f"{p}UNRELEASED: {d['unreleased']}")
    if d.get("home_unreleased"):
        print(f"{p}UNRELEASED ({d.get('home_unreleased_on', 'home')}; lead checks, then: nflease.py confirm{opt()}): {d['home_unreleased']}")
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
        path("trial.json", "main").write_text(json.dumps({"enabled": a == ["on"], "by": ME or "admin", "since": now()}),
                                              encoding="utf-8")
    print(f"{S['name']} trial {a[0]}")


SELF_MAX = 30  # minutes of a lease taken with `grant --self` (docs/process/autoflow.md 6.1)


def self_grant(a, machine):
    """`grant --self <TaskID> --minutes N`: the qa pane takes the local lease itself (no trial slot, no remote machine)."""
    if machine in MACHINES:
        die(f"--self is not for --machine {machine}: the lease record of {machine} lives here; the coordinator grants a {machine} ticket")
    if ME != ROLES["qa"]:
        die(f"only the qa pane ({ROLES['qa']}) may use --self; you are {ME or '?'}")
    if SLOT != "main":
        die("--self has no trial slot")
    if "--minutes" not in a or a.index("--minutes") + 1 >= len(a) or not a[a.index("--minutes") + 1].isdigit():
        die("usage: grant --self <TaskID> --minutes N [--service S]")
    i = a.index("--minutes")
    minutes = int(a[i + 1])
    a = a[:i] + a[i + 2:]
    if len(a) != 1:
        die("usage: grant --self <TaskID> --minutes N [--service S]")
    if not 0 < minutes <= SELF_MAX:
        die(f"--self takes at most {SELF_MAX} minutes (asked {minutes}); ask lead for a longer lease")
    return grant_local(a[0], ME, minutes, mine=True)


def c_grant(a):
    machine, a = option(a, "--machine", ["local", *MACHINES])
    if "--self" in a:
        return self_grant([x for x in a if x != "--self"], machine)
    if machine in MACHINES and ME == ROLES["coordinator"]:
        return grant_remote(machine, a, by="coordinator")
    require_lead()
    if machine in MACHINES:
        return grant_remote(machine, a)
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
    grant_local(task, pane, minutes)


def grant_local(task, pane, minutes, mine=False):
    with account():
        d = load()
        if d.get("holder"):
            h = d["holder"]
            die(f"lease already held by {h['task']} {h['pane']} since {h['since']}; revoke or wait for return")
        if d.get("home_unreleased"):
            die(f"{d.get('home_unreleased_on', 'home')} left a license unreleased or unverified: {d['home_unreleased']}; check, then: nflease.py confirm{opt()}")
        t = load("trial")
        if t.get("holder"):
            h = t["holder"]
            die(f"{S['name']} trial slot is held by {h['task']} {h['pane']}; at most 2 {S['name']} leases: return or revoke it (--slot trial) first")
        exp = time.time() + minutes * 60
        d["holder"] = {"task": task, "pane": pane, "since": now(), "expires_ts": exp,
                       "expires": time.strftime("%H:%M", time.localtime(exp))}
        if mine:
            d["holder"]["self"] = True
        save(d)
    if mine:
        log_self(task, pane, minutes)
    print(f"granted {task} to {pane} until {d['holder']['expires']}" + ("" if SVC == "netflix" else f" ({SVC})"))
    if t.get("blocked") or t.get("unreleased"):
        why = t.get("unreleased") or f"{t['blocked']['reason']}: {t['blocked'].get('note', '')}"
        msg = f"{S['label']} 原路核准 {task}，但第 2 路有未解除的警示（{why}）。名額可能還被占住"
        print(f"LEASE WARN {msg}", file=sys.stderr)
        prompt(NOTIFY["lead"], msg)
    prompt(pane, f"{S['label']} 核准 {task}。播放指令：{ROOT}/tools/nflease.py run{opt()} -- {ROOT}/tools/headless.sh omniplay play <id>（rc 用 omniplay-rc）。"
                 f"一次一部，播完確認 license released。租約 {d['holder']['expires']} 到期，做完或到期一定要執行 {ROOT}/tools/nflease.py return{opt()}；lead 可隨時收回")


def log_self(task, pane, minutes, machine="local", by="self"):
    """Append the self grant to the lease log and tell lead in 1 line."""
    with open(STATE / "grants.log", "a", encoding="utf-8") as f:
        f.write(f"{time.strftime('%Y-%m-%d %H:%M:%S')} {by} {SVC} {machine} {task} {pane} {minutes}min\n")
    prompt(NOTIFY["lead"], f"{S['label']} {task} 自領租約（{by}，{pane}，{minutes} 分鐘）")


def trial_ready(main, t):
    """Reason the trial slot may not be granted or run now, else None (account lock held)."""
    if not trial_on():
        return f"{S['name']} trial is off; lead runs: nflease.py trial on{opt()}"
    h = main.get("holder")
    if not h or not h["task"].startswith(TRIAL_PREFIX):
        return f"the trial slot needs the main {S['name']} lease held by a {TRIAL_PREFIX} task; main holder: {h['task'] if h else 'none'}"
    if h.get("machine"):
        return f"the main {S['name']} lease is used on {h['machine']}; no trial then (1 playback across all machines)"
    if main.get("unreleased") or main.get("home_unreleased"):
        return f"main slot has an unreleased license: {main.get('unreleased') or main['home_unreleased']}"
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
    if (d.get("holder") or {}).get("machine"):
        return revoke_remote(a, d["holder"])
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
    if h and h.get("machine"):
        die(f"the lease is used on {h['machine']}; lead runs: nflease.py collect{opt()}")
    if not h or h["pane"] != ME:
        die("you do not hold the lease")
    with open(path("lease.lock"), "a") as lk:  # held to the end of the update: no `run` starts in between
        free = lock(lk, wait=False)
        d = load()
        pid, st = d.get("running_pid"), d.get("running_start")
        # The wrapper may be gone while its player still runs (same process: the start time matches).
        if not free or (pid and st is not None and start_time(pid) == st):
            die(f"the playback is still running (pid {pid or '?'}; {d.get('running') or 'starting'}); wait for it to end (or lead revokes it)")

        def give_back(d):
            if d.get("holder") != h:  # revoked (and maybe granted to another pane) since the first check
                die("you do not hold the lease any more; nothing changed")
            for k in ("holder", "unreleased", "running", "running_pid", "running_start"):
                d.pop(k, None)
        update(give_back)
    print(f"returned {h['task']}")
    prompt(NOTIFY["lead"], f"{S['label']} 歸還 {h['task']}（{h['pane']}）。{' '.join(a)}")


def return_trial(a):
    with account():
        t = load()
        h = t.get("holder")
        if not h or h["pane"] != ME:
            die(f"you do not hold the {S['name']} trial lease")
        if running("trial"):
            die("the trial playback is still running; wait for it to end (or lead revokes it)")
        if orphan():
            die(f"the trial playback ended abnormally (no end record); the slot is blocked. Ask lead: herdr agent prompt {NOTIFY['lead']} \"{S['label']} 試用異常 {h['task']}\" (lead runs revoke{opt()} --slot trial)")
        h = update(lambda d: [d.pop(k, None) for k in ("running", "running_pid", "running_start")] and d.pop("holder", None))
    print(f"returned {h['task']} (trial)")  # a block and an unreleased note stay until lead clears them
    prompt(NOTIFY["lead"], f"{S['label']} 試用歸還 {h['task']}（{h['pane']}）。{' '.join(a)}")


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
    run_lock = open(path("lease.lock"), "a")  # held until this process ends
    if not lock(run_lock, wait=False):
        die(f"another {S['name']} {'trial ' if SLOT == 'trial' else ''}playback is running: {load().get('running')}")
    if SLOT == "trial":
        return run_trial(a)
    d = load()
    h = d.get("holder")
    if not h:
        die(f"no lease; ask lead: herdr agent prompt {NOTIFY['lead']} \"{S['label']} 申請 <TaskID>\"")
    if h.get("machine"):
        die(f"lease is held by {h['task']} on {h['machine']} ({h['pane']}); it cannot run here")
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
            asked(seen, t)
            if S["ok"].search(t):
                seen["ok"] = True
            if "license released" in t:
                seen["released"] = True

    # Own process group: a terminal Ctrl-C reaches only this wrapper, which forwards it once.
    # (Without this the child got SIGINT twice, and a second Ctrl-C skips the license release.)
    p = subprocess.Popen(a, stdout=subprocess.PIPE, stderr=subprocess.PIPE, start_new_session=True)
    update(lambda d: d.update(running_pid=p.pid, running_start=start_time(p.pid)))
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
        d.pop("running_start", None)
        d["last_end"] = time.time()
        if bad:
            d["unreleased"] = note
    update(fin)
    if bad:
        msg = f"{S['label']} 警告：{note}。名額可能被占住到伺服器逾時"
        prompt(NOTIFY["lead"], msg)
        prompt(NOTIFY["coordinator"], msg)
        print(f"LEASE WARN {msg}", file=sys.stderr)
    sys.exit(rc)


def asked(seen, line):
    """The "asked" line of the service: a license can be held from here until the next "license released"."""
    if "asked" in S and S["asked"].search(line):
        seen.update(ok=True, released=False)


def run_trial(a):
    """One trial playback (the trial lock is held): checks under the account lock, at most TRIAL_MAX s,
    the quota error (Netflix E123, others Quota) stops it at once, the quota error / unreleased /
    abnormal end block the slot. No retry."""
    with account():
        main, t = load("main"), load()
        h = t.get("holder")
        if not h:
            die(f'no trial lease; ask lead: herdr agent prompt {NOTIFY["lead"]} "{S["label"]} 試用申請 <TaskID>"')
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
            asked(seen, x)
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


# --- local side of a playback on a remote machine (TD-NFLEASE-WIN, TD-NFLEASE-X1) ---


def remote_call(m, cmd, data):
    """The reply of `nflease.py <cmd>` on machine m, or None when it is unknown whether it ran (unreachable)."""
    env = lambda name: os.environ.get(f"NF_{m.upper()}_{name}")
    ssh = shlex.split(env("SSH") or f"ssh -o BatchMode=yes -o ConnectTimeout=10 {MACHINES[m]['ssh']}")
    remote = (f"{env('PYTHON') or MACHINES[m]['python']} -I -X utf8 "
              f"\"{env('ROOT') or 'Projects/omniplay'}/tools/nflease.py\" {cmd} --service {SVC}")
    try:
        r = subprocess.run([*ssh, remote], input=json.dumps(data).encode(), capture_output=True, timeout=30)
        for line in r.stdout.decode("utf-8", "replace").splitlines():
            if line.startswith("NFLEASE "):
                return json.loads(line[8:])
        err = (r.stderr or r.stdout).decode("utf-8", "replace").strip()[-300:]
        print(f"LEASE WARN {m} {cmd} failed (exit {r.returncode}): {err}", file=sys.stderr)
    except (OSError, subprocess.SubprocessError, ValueError) as e:
        print(f"LEASE WARN {m} {cmd} failed: {type(e).__name__}", file=sys.stderr)
    return None


def grant_remote(m, a, by=None):
    values = {"--minutes": REMOTE_MINUTES, "--seconds": REMOTE_SECONDS}
    for name in values:
        if name in a:
            i = a.index(name)
            if i + 1 >= len(a) or not a[i + 1].isdigit():
                die(f"{name} needs a number")
            values[name] = int(a[i + 1])
            a = a[:i] + a[i + 2:]
    if by and not 0 < values["--minutes"] <= SELF_MAX:
        die(f"the coordinator grants at most {SELF_MAX} minutes (asked {values['--minutes']}); lead grants more")
    if SLOT != "main" or len(a) != 2:
        die(f"usage: grant <TaskID> <{m} pane> --machine {m} [--service S] [--minutes N] [--seconds N] (no trial slot on {m})")
    task, pane = a
    if pane in ROLES:
        die(f"{pane} is a role of this machine; give the pane id on {m}")
    if (WATCHDOG / f"paused-{m}").exists():
        die(f"{m} is paused ({WATCHDOG / f'paused-{m}'} exists); no ticket for it until lead or the coordinator removes the file")
    with account():
        d, t = load(), load("trial")
        h = d.get("holder") or t.get("holder")
        if h:
            die(f"lease already held by {h['task']} {h['pane']} on {h.get('machine') or 'local'} since {h['since']}; 1 playback across the 2 machines")
        bad = d.get("home_unreleased") or d.get("unreleased") or t.get("unreleased") or t.get("blocked")
        if bad:
            die(f"a license is unreleased, unverified or blocked: {bad}; lead checks first (nflease.py confirm{opt()}, unblock)")
        if running("main") or running("trial"):
            die(f"a {S['name']} playback still runs on this machine")
        last = max(d.get("last_end") or 0, t.get("last_end") or 0)
        if time.time() - last < GAP:
            die(f"previous playback ended {int(time.time() - last)} s ago; wait {int(GAP - (time.time() - last))} s (NF_LEASE_GAP={GAP})")
        exp = time.time() + values["--minutes"] * 60
        h = {"task": task, "pane": pane, "since": now(), "expires_ts": exp,
             "expires": time.strftime("%H:%M", time.localtime(exp)), "machine": m,
             "grant_id": uuid.uuid4().hex, "max_seconds": values["--seconds"], "home_state": "unknown"}
        if by:
            h["by"] = by
        update(lambda d: d.__setitem__("holder", h))
    if by:
        log_self(task, pane, values["--minutes"], m, by)
    r = remote_call(m, "receive", {"grant_id": h["grant_id"], "task": task, "pane": pane, "expires_ts": exp,
                              "max_seconds": h["max_seconds"], "now": time.time()})
    if r is None:
        die(f"unknown whether {m} got the ticket; the holder is kept. Check with: nflease.py collect{opt()}")
    if not r.get("ok"):
        release(h)
        die(f"{m} refused the ticket: {r.get('error')}")
    seen_remote(h, "ready", delivered=True)
    print(f"granted {task} to {m} {pane} until {h['expires']}, {h['max_seconds']} s" + ("" if SVC == "netflix" else f" ({SVC})"))
    prompt_remote(m, pane, f"{S['label']} 核准 {task}（{m}，只能播 1 次、最長 {h['max_seconds']} 秒，{h['expires']} 到期）。在主 tree 執行 "
                      f"python tools/nflease.py run{opt()} -- <omniplay.exe 的路徑> play <id>。播完確認 license released，"
                      f"執行 python tools/nflease.py return{opt()}，再到任務的 issue 留言讓 lead 收回")


def seen_remote(h, state, **more):
    def fn(d):
        x = d.get("holder") or {}
        if x.get("grant_id") == h["grant_id"]:
            x.update(home_state=state, **more)
    update(fn)


def release(h, result=None, bad=None):
    """Drop the holder of grant h (only that grant). result: the machine's record of the playback; bad: why
    the license is not known to be released. True when this call released it."""
    if result and result.get("license") != "released":
        bad = bad or (f"license {result.get('license')} (exit {result.get('exit')}"
                      + (f", stopped: {result['stopped']}" if result.get("stopped") else "") + ")")
    note = f"{h['task']} {h['machine']} {h['pane']} {now()}: {bad}" if bad else None

    def fn(d):
        if (d.get("holder") or {}).get("grant_id") != h["grant_id"]:
            return False
        d.pop("holder")
        if result:
            d["last_end"] = max(d.get("last_end") or 0, result["ended"])
        elif bad:
            d["last_end"] = time.time()
        if note:
            d["home_unreleased"] = note  # key from the time of 1 machine; _on: which one
            d["home_unreleased_on"] = h["machine"]
        return True
    done = update(fn)
    if done and note:
        alert(f"{S['label']} 警告：{note}。名額可能被占住；lead 確認後執行 nflease.py confirm{opt()}")
    return done


def settle(h, t, how):
    """Release by the machine's reply about a ticket that can no longer play (ended, returned, revoked).
    A ticket that the machine got but no longer has may have played: unverified."""
    res = t.get("result")
    gone = h.get("delivered") and t.get("known") is False
    if release(h, res, f"{h['machine']} lost the ticket; license unverified" if gone else None):
        print(f"{how} {h['task']} from {h['machine']} {h['pane']}: ticket {t['state']}"
              + (f", license {res['license']}" if res else ", not used")
              + (f", stopped: {res['stopped']}" if res and res.get("stopped") else ""))
    else:
        print(f"the holder of {h['task']} was already released")


def remote_report(h):
    r = remote_call(h["machine"], "report", {"grant_id": h["grant_id"]})
    if r is None or not r.get("ok"):
        return None
    if r["state"] != "none":
        delivered(h)  # also when the reply of `receive` was lost
    seen_remote(h, r["state"])
    return r


def delivered(h):
    """The machine has the ticket of this grant: from now on a missing ticket is not an unused one."""
    h["delivered"] = True
    seen_remote(h, h.get("home_state", "unknown"), delivered=True)


def c_collect(a):
    require_lead()
    h = load().get("holder")
    if SLOT != "main" or a:
        die("usage: collect [--service S]")
    if not h or not h.get("machine"):
        die("no lease on a remote machine to collect")
    r = remote_report(h)
    if r is None:
        die(f"{h['machine']} is unreachable; the holder is kept")
    if r["state"] == "running":
        die(f"the playback of {h['task']} still runs on {h['machine']}; holder kept (to stop it: nflease.py revoke{opt()})")
    if r["state"] == "none" and h.get("delivered"):
        release(h, bad=f"{h['machine']} lost the ticket; license unverified")
        print(f"released {h['task']}: {h['machine']} has no ticket anymore")
        return
    if r["state"] in ("ready", "none"):  # not used: take the ticket back first
        r = remote_call(h["machine"], "withdraw", {"grant_id": h["grant_id"], "unused_only": True})
        if r is None or not r.get("ok") or r["state"] == "running":
            die("could not withdraw the unused ticket; holder kept")
    settle(h, r, "collected")


def revoke_remote(a, h):
    force = "--force" in a
    reason = " ".join(x for x in a if x != "--force") or "lead"
    r = remote_call(h["machine"], "withdraw", {"grant_id": h["grant_id"], "reason": reason})
    if r is not None and not r.get("ok"):
        die(f"{h['machine']} refused: {r.get('error')}; the holder is kept")
    if r is None:
        late = h["expires_ts"] + h["max_seconds"] + FORCE_AFTER
        if force and time.time() > late:
            release(h, bad=f"revoked by force with {h['machine']} unreachable; license unverified")
            print(f"revoked {h['task']} from {h['machine']} {h['pane']} (forced)")
            return
        die(f"{h['machine']} is unreachable; the holder is kept"
            + (f". revoke --force is possible after {hms(late)}" if time.time() <= late else ". Then: revoke --force"))
    if r.get("known"):
        delivered(h)
    end = time.time() + REVOKE_WAIT
    while True:
        if r["state"] == "running" and time.time() < end:
            time.sleep(1)
            r = remote_report(h) or r
        elif r["state"] == "ready":  # its start failed: the ticket can still play, take it back
            w = remote_call(h["machine"], "withdraw", {"grant_id": h["grant_id"], "reason": reason})
            if w is None or not w.get("ok"):
                break
            r = w
        else:
            break
    if r["state"] not in ("ended", "returned", "revoked", "none"):  # it runs or can still run
        seen_remote(h, r["state"])
        die(f"the ticket of {h['task']} is still {r['state']} on {h['machine']}; holder kept, run collect later")
    settle(h, r, "revoked")
    prompt_remote(h["machine"], h["pane"], f"{S['label']} 租約 {h['task']} 已收回（{reason}）。停止播放")


def c_confirm(a):
    require_lead()
    if SLOT != "main":
        die("usage: confirm [note] [--service S]")

    def fn(d):
        d.pop("home_unreleased_on", None)
        return [v for v in (d.pop("home_unreleased", None), d.pop("unreleased", None)) if v]
    with account():
        if running("main"):
            die("a playback still runs on this machine")
        old = update(fn)
    if not old:
        die("nothing to confirm")
    print(f"confirmed released: {'; '.join(old)}" + (f" ({' '.join(a)})" if a else ""))


# --- playing side (home, x1): one ticket per service ---


def tpath(name="ticket.json"):
    """ticket-netflix.json, ticket-disney.json, ticket-appletv.json and their locks."""
    stem, ext = name.split(".")
    return STATE / f"{stem}-{SVC}.{ext}"


def read_ticket():
    """Under the ticket state lock. None: no ticket. A broken file raises (never treated as none)."""
    try:
        return json.loads(tpath().read_text(encoding="utf-8"))
    except FileNotFoundError:
        return None


@contextlib.contextmanager
def tickets():
    with locked(tpath("ticket-state.lock")):
        yield


def lost(t):
    """With tickets() held: a `running` ticket whose wrapper is gone ended abnormally."""
    if t and t["state"] == "running" and not held(tpath("ticket.lock")):
        t["state"] = "ended"
        t["result"] = {"ended": time.time(), "exit": None, "stopped": "wrapper gone", "license": "unreleased"}
        write_json(tpath(), t)
    return t


def reply(**d):
    print("NFLEASE " + json.dumps(d))


def request():
    """The JSON of lead's machine on stdin. These commands are only for it (over ssh)."""
    if ME:
        die("receive, report and withdraw are only for lead's machine over ssh, not for a pane")
    try:
        return json.loads(sys.stdin.buffer.read().decode("utf-8"))
    except ValueError:
        die("bad request")


def h_receive(a):
    q = request()
    with tickets():
        t = lost(read_ticket())
        if abs(time.time() - q["now"]) > SKEW:
            return reply(ok=False, error=f"the clocks differ by {int(abs(time.time() - q['now']))} s (limit {SKEW})")
        if t and t["state"] == "running":
            return reply(ok=False, error=f"a playback of {t['task']} still runs there")
        if t and t["grant_id"] == q["grant_id"]:
            return reply(ok=False, error=f"this grant is already {t['state']}")
        write_json(tpath(), {"grant_id": q["grant_id"], "service": SVC, "task": q["task"], "pane": q["pane"],
                             "expires_ts": float(q["expires_ts"]), "max_seconds": int(q["max_seconds"]),
                             "state": "ready"})
    reply(ok=True, state="ready")


def h_report(a):
    q = request()
    with tickets():
        t = lost(read_ticket())
    if not t or t["grant_id"] != q["grant_id"]:
        return reply(ok=True, state="none", known=False)
    reply(ok=True, state=t["state"], result=t.get("result"))


def h_withdraw(a):
    q = request()
    with tickets():
        t = lost(read_ticket())
        known = bool(t) and t["grant_id"] == q["grant_id"]
        if not known:
            if t and t["state"] == "running":
                return reply(ok=False, error="another grant is playing")
            # a mark, so a `receive` of this grant that is still on its way is refused
            t = {"grant_id": q["grant_id"], "service": SVC, "task": "-", "pane": "-", "expires_ts": 0,
                 "max_seconds": 0, "state": "revoked"}
            write_json(tpath(), t)
        elif t["state"] == "ready":
            t["state"] = "revoked"
            write_json(tpath(), t)
        elif t["state"] == "running" and not q.get("unused_only"):
            t["revoke"] = q.get("reason") or "lead"
            write_json(tpath(), t)
    reply(ok=True, state=t["state"], result=t.get("result"), known=known)


def h_status(every):
    global SVC, S
    for name in (SERVICES if every else [SVC]):
        SVC, S = name, SERVICES[name]
        p = "" if name == "netflix" else f"{name} "
        with tickets():
            t = lost(read_ticket())
        if not t or t["task"] == "-":
            print(p + "ticket: none")
            continue
        res = t.get("result")
        print(f"{p}ticket: {t['task']} {t['pane']} state={t['state']} expires {hms(t['expires_ts'])} max {t['max_seconds']} s"
              + (" (EXPIRED)" if t["state"] == "ready" and expired(t) else "")
              + (f" license={res['license']}" if res else ""))


def h_return(a):
    with tickets():
        t = lost(read_ticket())
        if not t or t["pane"] != ME or t["state"] in ("revoked", "returned"):
            die("you do not hold a ticket")
        if t["state"] == "running":
            die("the playback is still running; wait for it to end (or lead revokes it)")
        t["state"] = "returned"
        write_json(tpath(), t)
    print(f"returned {t['task']}. This machine cannot reach lead: comment on the task's issue "
          f"\"{S['label']} 歸還 {t['task']}\" {' '.join(a)}".rstrip() + f" (lead runs: nflease.py collect{opt()})")


def kill_job(p):
    """Put the suspended process p into a Job Object that dies with this process, and start it.
    Returns the function that terminates the whole job."""
    from ctypes import wintypes

    class Basic(ctypes.Structure):
        _fields_ = [("PerProcessUserTimeLimit", ctypes.c_int64), ("PerJobUserTimeLimit", ctypes.c_int64),
                    ("LimitFlags", wintypes.DWORD), ("MinimumWorkingSetSize", ctypes.c_size_t),
                    ("MaximumWorkingSetSize", ctypes.c_size_t), ("ActiveProcessLimit", wintypes.DWORD),
                    ("Affinity", ctypes.c_size_t), ("PriorityClass", wintypes.DWORD), ("SchedulingClass", wintypes.DWORD)]

    class Extended(ctypes.Structure):
        _fields_ = [("Basic", Basic), ("IoInfo", ctypes.c_uint64 * 6), ("ProcessMemoryLimit", ctypes.c_size_t),
                    ("JobMemoryLimit", ctypes.c_size_t), ("PeakProcessMemoryUsed", ctypes.c_size_t),
                    ("PeakJobMemoryUsed", ctypes.c_size_t)]
    k = ctypes.WinDLL("kernel32", use_last_error=True)
    k.CreateJobObjectW.restype = wintypes.HANDLE
    k.CreateJobObjectW.argtypes = [ctypes.c_void_p, wintypes.LPCWSTR]
    k.SetInformationJobObject.argtypes = [wintypes.HANDLE, ctypes.c_int, ctypes.c_void_p, wintypes.DWORD]
    k.AssignProcessToJobObject.argtypes = [wintypes.HANDLE, wintypes.HANDLE]
    k.TerminateJobObject.argtypes = [wintypes.HANDLE, wintypes.UINT]
    job = k.CreateJobObjectW(None, None)
    info = Extended()
    info.Basic.LimitFlags = 0x2000  # JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
    ok = (job and k.SetInformationJobObject(job, 9, ctypes.byref(info), ctypes.sizeof(info))
          and k.AssignProcessToJobObject(job, int(p._handle)))
    if not ok:
        p.kill()
        raise OSError(f"cannot make a job object (error {ctypes.get_last_error()})")
    ntdll = ctypes.WinDLL("ntdll")
    ntdll.NtResumeProcess.argtypes = [wintypes.HANDLE]
    ntdll.NtResumeProcess(int(p._handle))
    return lambda: k.TerminateJobObject(job, 1)


def start_player(a):
    """(process, interrupt, kill). The player gets its own process group; interrupt asks it to stop
    (it releases the license), kill ends it and its children. Without this wrapper it does not live on."""
    pipes = {"stdout": subprocess.PIPE, "stderr": subprocess.PIPE}
    if WIN:
        p = subprocess.Popen(a, creationflags=subprocess.CREATE_NEW_PROCESS_GROUP | 0x4, **pipes)  # CREATE_SUSPENDED
        kill = kill_job(p)

        def interrupt():
            try:
                p.send_signal(signal.CTRL_BREAK_EVENT)
            except OSError as e:
                print(f"LEASE WARN CTRL_BREAK failed: {e}", file=sys.stderr)
        return p, interrupt, kill
    parent = os.getpid()

    def deathsig():
        ctypes.CDLL(None).prctl(1, signal.SIGINT)  # PR_SET_PDEATHSIG
        if os.getppid() != parent:
            os.kill(os.getpid(), signal.SIGINT)

    def group(sig):
        with contextlib.suppress(ProcessLookupError):
            os.killpg(p.pid, sig)
    p = subprocess.Popen(a, start_new_session=True, preexec_fn=deathsig if sys.platform == "linux" else None, **pipes)
    return p, lambda: p.send_signal(signal.SIGINT), lambda: group(signal.SIGKILL)


def h_run(a):
    if a[:1] == ["--"]:
        a = a[1:]
    if not a:
        die("usage: run -- <command...>")
    os.environ["OMNIPLAY_PLAY_ONLY"] = SVC
    STATE.mkdir(parents=True, exist_ok=True)
    run_lock = open(tpath("ticket.lock"), "a")  # held until this process ends
    with tickets():  # `lost` must not see the lock of a run that has not marked its ticket yet
        if not lock(run_lock, wait=False):
            die(f"another {S['name']} playback is running")
        t = read_ticket()
        if t and t["state"] == "running":  # we hold the run lock: its wrapper is gone
            t["state"] = "ended"
            t["result"] = {"ended": time.time(), "exit": None, "stopped": "wrapper gone", "license": "unreleased"}
            write_json(tpath(), t)
        ask = f"ask lead on the task's issue ({S['label']} 申請 <TaskID>)"
        if not t or t["task"] == "-":
            die(f"no ticket; {ask}")
        if t["state"] != "ready":
            die(f"the ticket of {t['task']} is {t['state']}; one ticket plays once, {ask}")
        if t["service"] != SVC or t["pane"] != ME:
            die(f"the ticket is for {t['task']} {t['pane']}, not you ({ME or '?'})")
        if expired(t):
            die(f"the ticket expired at {hms(t['expires_ts'])}; {ask}")
        t["state"] = "running"
        write_json(tpath(), t)
    stop = {"why": None}
    for name in ("SIGINT", "SIGBREAK", "SIGTERM", "SIGHUP"):
        if hasattr(signal, name):
            signal.signal(getattr(signal, name), lambda n, _f: stop.update(why=stop["why"] or signal.Signals(n).name))
    try:
        p, interrupt, kill = start_player(a)
    except OSError as e:
        with tickets():  # read again: a `withdraw` may have marked the ticket meanwhile
            t = read_ticket()
            t["state"] = "revoked" if t.get("revoke") else "ready"  # nothing ran
            write_json(tpath(), t)
        die(f"cannot start {a[0]}: {e}")
    seen = {"ok": False, "released": False, "quota": False}

    def pump(src, dst):
        for line in iter(src.readline, b""):
            try:
                dst.buffer.write(line)
                dst.flush()
            except OSError:  # the terminal is gone: keep reading for the license lines
                pass
            x = line.decode("utf-8", "replace")
            asked(seen, x)
            if S["ok"].search(x):
                seen["ok"] = True
            if "license released" in x:
                seen["released"] = True
            if S["quota"].search(x):
                seen["quota"] = True
                stop["why"] = stop["why"] or S["qname"]

    ts = [threading.Thread(target=pump, args=(p.stdout, sys.stdout), daemon=True),
          threading.Thread(target=pump, args=(p.stderr, sys.stderr), daemon=True)]
    for x in ts:
        x.start()
    deadline = min(t["expires_ts"], time.time() + t["max_seconds"])  # wall clock: also right after a sleep
    stopped, killed = None, False
    while p.poll() is None:
        time.sleep(0.1)
        if not stopped:
            if time.time() >= deadline:
                stop["why"] = stop["why"] or "time limit"
            with tickets():
                x = read_ticket()
            if x and x.get("revoke"):
                stop["why"] = stop["why"] or f"revoked: {x['revoke']}"
            if stop["why"] and p.poll() is None:
                stopped = time.time()
                print(f"LEASE stopping the playback ({stop['why']})", file=sys.stderr, flush=True)
                interrupt()
        elif not killed and time.time() - stopped >= STOP_WAIT:
            killed = True
            kill()
    rc = p.returncode
    kill()  # children that the player left behind
    for x in ts:
        x.join(10)
    lic = "released" if seen["released"] else "unreleased" if seen["ok"] or killed else "unverified"
    with tickets():
        t = read_ticket()
        t["state"] = "ended"
        t["result"] = {"ended": time.time(), "exit": rc, "license": lic,
                       "stopped": (stop["why"] + (" (terminated)" if killed else "")) if stopped else None}
        write_json(tpath(), t)
    if lic != "released":
        print(f"LEASE WARN {S['label']} license {lic}（{t['task']}）。這台機器通知不到 lead：在任務的 issue 留言", file=sys.stderr)
    print(f"playback ended (license {lic}); run nflease.py return{opt()}")
    sys.exit(rc)


cmds = {"status": c_status, "grant": c_grant, "revoke": c_revoke, "return": c_return, "run": c_run,
        "trial": c_trial, "unblock": c_unblock, "clear": c_unblock, "collect": c_collect, "confirm": c_confirm}
player_cmds = {"status": None, "run": h_run, "return": h_return, "receive": h_receive, "report": h_report,
             "withdraw": h_withdraw}
if len(sys.argv) < 2 or sys.argv[1] not in {*cmds, *player_cmds}:
    print(__doc__)
    sys.exit(1)
cmd = sys.argv[1]
SVC, args = service(sys.argv[2:])
S = SERVICES[SVC]
slot_opt, args = option(args, "--slot", ["main", "trial"])
SLOT = slot_opt or "main"
every = SVC == "netflix" and slot_opt is None and args == sys.argv[2:]  # status without --service: all services
if at_player():
    if cmd not in player_cmds:
        die(f"{cmd} runs only on lead's machine, not on home")
    if SLOT != "main":
        die("home has no trial slot")
    if cmd == "status":
        h_status(every)
    else:
        player_cmds[cmd](args)
elif cmd not in cmds:
    die(f"{cmd} runs only on home")
elif cmd == "status":
    c_status(args, every=every)
else:
    cmds[cmd](args)
