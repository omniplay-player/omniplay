#!/usr/bin/env python3
"""Coordinator patrol (fallback to the hooks; run every 30 min). Read-only; prints findings.
  BLOCKED <pane> <name>     agent waits on a dialog/permission
  NO-LEAD <pane>            no agent in the lead pane of tools/hooks/roles.json (lead tab closed or moved)
  STALL   lead idle, Pending=<n>, swe working=<n>
  UNDERUSED  fewer local swe than CAP (local 2 of 4, lead decision 168; agent:urgent adds no slot) with Pending tasks
  AWAIT-USER #N [TaskID]   open issues labelled agent:await-user (relay to the user)
  agent:hold issues are not counted as Pending.
  HUNG <pid> <min> <cmd>   a player test on the headless display ran > 20 min (likely stuck; tell its owner)
                            not checked on Windows (needs ps and /proc); says so on stderr
  REVIEW-RUN PR #N <why>    a review of tools/review_run.py runs > 50 min, or its process is gone but its lock file
                            still names it (--act tells platform once per run)
  QA-RUN <TaskID> #N <why>  the run of tools/qa_run.py takes > 65 min, or its process is gone but its lock file still
                            names it (--act tells pm once per run, and stops a display nftest-qa that no run uses)
  SWE-RUN <TaskID> #N <why>  a run of tools/swe_run.py takes > 65 min, or its process is gone but its lock file still
                            names it (--act tells coordinator once per run)
  CRED-BROWSER <port> ...   a logged-in test browser of tools/cred_browser.py is past its time (--act: the holder and
                            lead are told once; closed 30 min after the expiry), or its record is unusable
  WATCHDOG-STALE <min>      the heartbeat of `patrol.py --act` is older than 15 min (timer not running)
  REBOOT <btime> prompted=<n>  --act: the machine rebooted since the last heartbeat; n idle panes were told to resume
  OK      nothing to do
--act: also prompts the role that owns a waiting job (decision 205, docs/workflow/hooks.md). Only panes that
are idle or done get a prompt (the CRED-BROWSER one also a working pane); one prompt per role and event per 15 min (state: $NF_WATCHDOG_DIR, default
~/.cache/omniplay/watchdog). A file paused-<machine> there (paused-home, paused-x1) stops all
action on that machine. The remote lines are REMOTE_LINES; a line without a queue file is skipped.
Exit code 1 when herdr or gh failed. herdr on a remote machine is tried twice per run; a run where both
fail only warns, and the second such run in a row is an error (decision 241).
A GitHub rate limit ("rate limit" or "HTTP 429" in the message; another 403 is an error at once) only warns the
first time; the second run in a row that meets one is an error, and so is each later one (DEF-GH-RATELIMIT).
The lead is the agent in the pane that tools/hooks/roles.json names, in this workspace; its name
does not matter (herdr names can be null). A swe tab is an agent whose name has swe-<N> or whose
working directory is a swe worktree (../wt/<TaskID>-swe-<N>/). Each pane counts once. An open swe
tab holds a slot also while its PR waits for review. Panes without an agent (a plain shell) are
not agents and do not count.
Workspace: $NF_WORKSPACE (default w1A). Roles: $NF_ROLES_FILE (default tools/hooks/roles.json).
"""
import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))  # python -I leaves it out
import cred_browser
import qa_run
import review_run
import swe_run

WS = os.environ.get("NF_WORKSPACE", "w1A")
CAP = 2  # local slots, lead decision 168 (90ec0aec): local 2 + home 2; patrol sees only local agents; an agent:urgent issue adds no slot (issue #212)
SWE_NAME = re.compile(r"(^|[^a-z])(swe|design)-\d+$")  # design-N shares the swe slots (coordinator, 2026-12-17)
SWE_CWD = re.compile(r"[\\/]wt[\\/][^\\/]+-(swe|design)-\d+([\\/]|$)")
UTF8 = {"encoding": "utf-8", "errors": "replace"}


def load_roles(path=Path(os.environ.get("NF_ROLES_FILE") or ROOT / "tools/hooks/roles.json")):
    try:
        return json.loads(Path(path).read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}


def is_swe(a):
    if SWE_NAME.search(a.get("name") or ""):
        return True
    return any(SWE_CWD.search(a.get(k) or "") for k in ("cwd", "foreground_cwd"))


def classify(agents, roles, ws=WS):
    """Agent rows of workspace `ws`, one per pane; the lead row (None when the lead pane has no
    agent or is in another workspace); the swe rows."""
    panes = {}
    for a in agents:
        if a.get("workspace_id") == ws and a.get("agent") and a.get("pane_id"):
            panes.setdefault(a["pane_id"], a)
    mine = list(panes.values())
    lead_pane = roles.get("lead") or ""
    lead = panes.get(lead_pane) if lead_pane.split(":")[0] == ws else None
    swe = [a for a in mine if a is not lead and is_swe(a)]
    return mine, lead, swe


def label(a, roles):
    by_pane = {v: k for k, v in roles.items()}
    return a.get("name") or by_pane.get(a["pane_id"]) or ("swe" if is_swe(a) else "-")


def evaluate(mine, lead, swe, pending, roles, ws=WS):
    """Findings about agents and the swe slots. Statuses must already count background shells."""
    found = [f"BLOCKED {a['pane_id']} {label(a, roles)}" for a in mine if a["agent_status"] == "blocked"]
    lead_pane = roles.get("lead") or "?"
    if lead is None:
        where = "" if lead_pane.split(":")[0] == ws else f" (not in workspace {ws})"
        found.append(f"NO-LEAD {lead_pane}{where}: no agent in the lead pane of tools/hooks/roles.json")
    busy = [a for a in mine if a["agent_status"] == "working"]
    lead_free = lead is not None and lead["agent_status"] in ("idle", "done")
    if lead_free and pending and len(swe) < CAP:
        found.append(f"UNDERUSED swe {len(swe)}/{CAP} working, Pending/Redo={len(pending)}: coordinator should dispatch next tasks")
    if lead_free and pending and not busy:
        found.append(f"STALL lead {lead['agent_status']}, Pending/Redo={len(pending)} ({' '.join(pending[:6])}), nobody working")
    return found, busy


def bg_busy(a):
    """idle/done agents with a background shell (tests, lowload-queued measurements) are still busy."""
    if a["agent_status"] == "working":
        return True
    scr = subprocess.run(["herdr", "pane", "read", a["pane_id"], "--source", "visible"], capture_output=True, **UTF8).stdout
    return bool(re.search(r"\b\d+ shells? (still )?running|· \d+ shells?\b", scr))


def backlog_pending(held):
    status = {}
    for line in (ROOT / "tasks/backlog.md").read_text(encoding="utf-8").splitlines():
        c = [x.strip() for x in line.split("|")]
        if len(c) > 3 and re.match(r"^[A-Z]+[0-9]*-?[A-Z0-9-]*$", c[1]) and c[1] != "ID":
            status[c[1]] = c[3]
    return [k for k, v in status.items() if v in ("Pending", "Redo") and k not in held]


def issue_flags():
    flags = {}  # label -> [(number, TaskID)]
    r = subprocess.run(["gh", "issue", "list", "-R", "omniplay-player/omniplay", "--state", "open", "--limit", "200",
                        "--json", "number,title,labels"], capture_output=True, **UTF8)
    for i in (json.loads(r.stdout) if r.returncode == 0 else []):
        m = re.match(r"\[([^\]]+)\]", i["title"])
        for l in i["labels"]:
            flags.setdefault(l["name"], []).append((i["number"], m.group(1) if m else "?"))
    return flags


def hung_tests():
    # Player tests on the headless display end in seconds; > 20 min means stuck (2026-12-15: two hung
    # tests held the lowload queue for 2.5 h while every agent looked "working").
    if sys.platform == "win32":  # no ps, no /proc, and no headless display to look for
        print("patrol: HUNG check is off on Windows (it needs ps and /proc)", file=sys.stderr)
        return []
    found = []
    ps = subprocess.run(["ps", "-u", str(__import__("os").getuid()), "-o", "pid=,etimes=,args="], capture_output=True, **UTF8).stdout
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
    return found


def review_runs(now=None):
    """[(key, text)] of the background reviews that need platform (decision 257). The key names one problem of one run."""
    now = time.time() if now is None else now
    out = []
    for n, i in review_run.read_slots():
        mins = int((now - i["started"]) // 60)
        if not i["alive"]:
            why, text = "crashed", f"slot-{n} 的程序不在了，沒有送出結果"
        elif now - i["started"] > REVIEW_MAX:
            why, text = "slow", f"slot-{n} 已跑 {mins} 分鐘（pid {i['pid']}）"
        else:
            continue
        out.append((f"review-run-{i['pr']}-{int(i['started'])}-{why}", f"PR #{i['pr']} {text}"))
    return out


def qa_runs(now=None):
    """[(key, text)] of the run of tools/qa_run.py that needs pm (decision 260), as in review_runs()."""
    now = time.time() if now is None else now
    i = qa_run.read_slot()
    if i is None:
        return []
    if not i["alive"]:
        why, text = "crashed", "程序不在了，沒有送出結果"
    elif now - i["started"] > QA_MAX:
        why, text = "slow", f"已跑 {int((now - i['started']) // 60)} 分鐘（pid {i['pid']}）"
    else:
        return []
    return [(f"qa-run-{i['id']}-{int(i['started'])}-{why}", f"{i['id']} #{i['issue']} {text}")]


def swe_runs(now=None):
    """[(key, text)] of the runs of tools/swe_run.py that need coordinator (decision 265), as in review_runs()."""
    now = time.time() if now is None else now
    out = []
    for n, i in swe_run.read_slots():
        if not i["alive"]:
            why, text = "crashed", f"slot-{n} 的程序不在了，沒有送出結果"
        elif now - i["started"] > SWE_RUN_MAX:
            why, text = "slow", f"slot-{n} 已跑 {int((now - i['started']) // 60)} 分鐘（pid {i['pid']}）"
        else:
            continue
        out.append((f"swe-run-{i['id']}-{int(i['started'])}-{why}", f"{i['id']} #{i['issue']} {text}"))
    return out


def cred_expired(now=None):
    """Records of the logged-in test browsers that are past their time (decision 261)."""
    now = time.time() if now is None else now
    return [e for e in cred_browser.entries()[0] if now > e["expires"]]


def cred_key(e, what):
    """Names one expiry of one browser: an extension or a new browser has another key."""
    return f"cred-{e['port']}-{e['start']}-{e['expires']}-{what}"


def main():
    act = "--act" in sys.argv[1:]
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8", errors=stream.errors)  # errors would reset to strict
    roles = load_roles()
    agents = json.loads(subprocess.run(["herdr", "agent", "list"], capture_output=True, **UTF8).stdout)["result"]["agents"]
    mine, lead, swe = classify(agents, roles)
    flags = issue_flags()
    held = {t for _, t in flags.get("agent:hold", [])}
    pending = backlog_pending(held)
    for a in mine:
        if a["agent_status"] != "working" and bg_busy(a):
            a["agent_status"] = "working"
    found, busy = evaluate(mine, lead, swe, pending, roles)
    found += [f"AWAIT-USER #{n} {t}" for n, t in flags.get("agent:await-user", [])]
    found += lease_alerts(subprocess.run([sys.executable, "-I", str(ROOT / "tools/nflease.py"), "status"], capture_output=True, **UTF8).stdout)
    cl = subprocess.run([sys.executable, "-I", str(ROOT / "tools/agent_close.py"), "--candidates"], capture_output=True, **UTF8).stdout
    found += [l.replace("CLOSEABLE", "CLOSEABLE-TAB", 1) for l in cl.splitlines() if l.startswith("CLOSEABLE")
              and "review" not in l.split()[1]]  # reviews run in review_run.py (decision 257), not in tabs
    found += [f"REVIEW-RUN {text}" for _, text in review_runs()]
    found += [f"QA-RUN {text}" for _, text in qa_runs()]
    found += [f"SWE-RUN {text}" for _, text in swe_runs()]
    found += [f"CRED-BROWSER {e['port']} {e['name']} {e['task']} {e['holder']} expired {int((time.time() - e['expires']) // 60)} min ago"
              for e in cred_expired()]
    found += [f"CRED-BROWSER {text}" for text in cred_browser.entries()[1]]
    found += hung_tests()
    stale = heartbeat_stale()
    if stale:
        found.append(stale)
    print("\n".join(found) or f"OK agents={len(mine)} working={len(busy)} swe={len(swe)}/{CAP} pending={len(pending)}")
    if act:
        sys.exit(run_act(roles, agents, swe))


def lease_alerts(status):
    """LEASE lines of `nflease.py status`. Netflix lines as before M4; other services' lines start with
    the service name ("disney UNRELEASED: ..."), the trial slot's lines with "trial " ("trial BLOCKED:
    E123 ...", NF-LEASE-TRIAL; "disney trial BLOCKED: Quota ...", LEASE-2WAY)."""
    return [f"LEASE {l}" for l in status.splitlines() if "EXPIRED" in l or re.match(r"([a-z]+ ){0,2}(UNRELEASED|BLOCKED)", l)]


# ---- watchdog: patrol.py --act (decision 205) ----
STATE_DIR = Path(os.environ.get("NF_WATCHDOG_DIR") or Path.home() / ".cache/omniplay/watchdog")
COOLDOWN = 15 * 60
HEARTBEAT_MAX = 15 * 60
SWE_IDLE = 10 * 60
REVIEW_MAX = 50 * 60  # tools/review_run.py stops claude after 45 min
QA_MAX = 65 * 60  # tools/qa_run.py stops claude after 60 min
SWE_RUN_MAX = 65 * 60  # tools/swe_run.py stops claude after 60 min
RELEASE_QUIET = 60 * 60
STALL_AFTER = 90 * 60
BOOT_WAIT = 120  # after a reboot wait this long (uptime) so the sessions finish resuming
BOOT_WINDOW = 30 * 60  # a reboot event is dropped when not served within this time after boot
BOOT_TEXT = "本機重開機，請讀交接檔接著做中斷的工作"
LOCAL_SLOTS = CAP
REMOTE_LINES = [("home", "tasks/queue-home.md"), ("x1", "tasks/queue-x1.md")]  # (herdr machine, queue file), decision 235
PROJECT_DIRS = ("netflix-linux-poc", "omniplay")  # directory names of this project's clones; on x1 it is omniplay
REMOTE_RETRY_WAIT = 5  # s between the two tries of herdr on a remote machine (decision 241)
# s for both tries and the wait, per machine; all remote lines must fit in TimeoutStartSec=240 of the service.
# Measured on x1 (2026-12-26): a good call takes 13-38 s, herdr gives up on a bad one after 17 s.
REMOTE_BUDGET = 45
REMOTE_FAIL_MAX = 2  # failed patrols in a row before a remote machine counts as an error
GH_LIMIT_MAX = 2  # patrols in a row with a GitHub rate limit before it counts as an error
GH_LIMIT_RE = re.compile(r"rate limit|HTTP 429", re.I)
PY_SLOTS = 2  # AGENTS.md: local cargo 2 + py 2; designer (docs only) takes no slot
# Claude Code's own login prompts only: a standalone `/login` command (not inside a path or URL) or "token revoked".
LOGIN_RE = re.compile(r"(?:^|(?<=[\s`]))/login(?=[.,;:!?)`'\"]*(?:\s|$))|token revoked", re.M)
SWE_CWD_TASK = re.compile(r"[\\/]wt[\\/]([^\\/]+)-(?:swe|design)-\d+(?:[\\/]|$)")
LOGIN_TAIL = 15  # only the last lines of the screen are checked, not the scrollback
REPO = os.environ.get("NF_REPO", "omniplay-player/omniplay")


def paused(machine, d=None):
    """True when lead or coordinator made paused-<machine> (local machine: "local") in the state dir."""
    return (Path(d) if d else STATE_DIR).joinpath(f"paused-{machine or 'local'}").exists()


def in_project(a):
    """True when a directory in the agent's cwd is a clone of this project (remote machines run other projects too)."""
    return any(part.lower() in PROJECT_DIRS for part in re.split(r"[\\/]", a.get("cwd") or ""))


def heartbeat_stale(now=None, d=None):
    hb = (STATE_DIR if d is None else Path(d)) / "heartbeat"
    now = time.time() if now is None else now
    try:
        age = now - hb.stat().st_mtime
    except OSError:
        return "WATCHDOG-STALE no heartbeat (timer not installed or never ran)"
    return f"WATCHDOG-STALE {int(age // 60)} min" if age > HEARTBEAT_MAX else None


def queue_rows(path):
    """Rows of a queue file as [(task_id, role, status)]."""
    try:
        lines = Path(path).read_text(encoding="utf-8").splitlines()
    except OSError:
        return []
    rows = []
    for line in lines:
        c = [x.strip() for x in line.split("|")]
        if len(c) > 6 and c[1].isdigit():
            rows.append((c[2], c[3], c[5]))
    return rows


def slot_kind(role):
    """Slot of a queue role cell: "py" (starts with py), "none" (docs only: 只有文件, takes no slot), else "cargo"."""
    r = role.strip().lower()
    if r.startswith("py"):
        return "py"
    if "只有文件" in r:
        return "none"
    return "cargo"


def queue_ready(path):
    """Number of `ready` rows (status column, the 5th, starts with `ready`) that take a slot (py or cargo; docs-only rows excluded)."""
    return sum(1 for _, role, st in queue_rows(path) if st.lower().startswith("ready") and slot_kind(role) != "none")


def queue_ready_py(path):
    """Number of `ready` rows whose role is py."""
    return sum(1 for _, role, st in queue_rows(path) if st.lower().startswith("ready") and slot_kind(role) == "py")


def count_py_swe(swe, path):
    """(py tabs, docs-only tabs) among swe/design agents, by worktree (../wt/<TaskID>-swe-N) matched to a queue row.
    A tab whose cwd matches no queue row counts as cargo (conservative default)."""
    kinds = {t: slot_kind(role) for t, role, _ in queue_rows(path)}
    py = doc = 0
    for a in swe:
        for k in ("cwd", "foreground_cwd"):
            m = SWE_CWD_TASK.search(a.get(k) or "")
            if m:
                kind = kinds.get(m.group(1))
                py += kind == "py"
                doc += kind == "none"
                break
    return py, doc


def plan(f, now, state, status_of):
    """The prompts to send: [(key, target, text)]. target = (machine, pane); machine "" = local.
    f: facts (see gather). state: {"sent": {key: t}, "idle_since": {pane: t}, "told": {key: t}}; a key in
    "told" is never sent again. status_of(target) -> herdr status."""
    items = []
    if f["merge"]:
        items.append(("merge", f["roles"].get("platform-merge"), "可合併的 PR：" + "、".join(f"#{n}（head {h}）" for n, h in f["merge"])
                      + "。請執行 tools/issue.py merge <PR>"))
    if f["review"]:
        items.append(("review", f["roles"].get("platform"), "待審的 PR：" + "、".join(f"#{n}" for n in f["review"])
                      + "。請執行 tools/pr_queue.py list"))
    for key, text in f.get("review_runs", []):
        items.append((key, f["roles"].get("platform"), f"review_run：{text}。請執行 tools/review_run.py status，再決定重跑或改用 review tab"))
    for key, text in f.get("qa_runs", []):
        items.append((key, f["roles"].get("pm"), f"qa_run：{text}。請執行 tools/qa_run.py status，再決定重跑或交給 qa"))
    for key, text in f.get("swe_runs", []):
        items.append((key, f["roles"].get("coordinator"), f"swe_run：{text}。請執行 tools/swe_run.py status，再決定重跑或改用 swe tab"))
    for e in f.get("cred", []):
        text = (f"CRED 過期：{e['name']} {e['port']} {e['task']} {e['holder']}。持有者用完請執行 tools/cred_browser.py close {e['port']}，"
                f"還要用時執行 extend {e['port']} --minutes N。過期 {cred_browser.CLOSE_AFTER // 60} 分鐘後 patrol 會關閉它")
        items += [(cred_key(e, "expired"), pane, text) for pane in dict.fromkeys((e["holder"], f["roles"].get("lead")))]
    if f["release_due"]:
        items.append(("release", f["roles"].get("platform-merge"), "最新 v* tag 之後 main 有新合併，main 的 CI 通過，60 分鐘內沒有新合併。請照決定 203 出版"))
    # cargo and py slots are counted apart (AGENTS.md: cargo 2 + py 2). swe_count = cargo swe/design tabs, swe_py = py tabs
    # and live runs of tools/swe_run.py.
    ready_py, swe_py = f.get("ready_py", 0), f.get("swe_py", 0)
    free = LOCAL_SLOTS - f["swe_count"]
    free_py = PY_SLOTS - swe_py
    if (f["local_ready"] and free > 0) or (ready_py and free_py > 0):
        items.append(("dispatch-local", f["roles"].get("coordinator"),
                      f"本機佇列有 {f['local_ready']} 項 cargo、{ready_py} 項 py ready，"
                      f"swe 與 design 只有 cargo {f['swe_count']}/{LOCAL_SLOTS}、py {swe_py}/{PY_SLOTS}。請派工"))
    if (free > 0 and f["local_ready"] < free) or (free_py > 0 and ready_py < free_py):
        items.append(("refill-local", f["roles"].get("pm"),
                      f"本機佇列 cargo ready {f['local_ready']} 項、空 {max(free, 0)} 個名額；"
                      f"py ready {ready_py} 項、空 {max(free_py, 0)} 個名額。請補單"))
    for machine, r in f["remote"].items():
        if r["ready"] and r["win_lead"]:
            items.append((f"dispatch-{machine}", (machine, r["win_lead"]), f"{machine} 佇列有 {r['ready']} 項 ready。請派工"))
    for n, pane in f["inprog"]:
        items.append((f"resume-{n}", (("", pane)), f"照 tasks/inflight.md 接續 issue #{n}"))
    if f["stall"]:
        items.append(("stall", f["roles"].get("lead"), "停滯告警：90 分鐘內 main 沒有合併，open PR 也沒有更新，佇列有 ready"))
    for pane in f["login"]:
        items.append((f"login-{pane}", f["roles"].get("lead"), f"pane {pane} 要使用者登入（畫面有 /login 或 token revoked）"))
    out = []
    for key, target, text in items:
        if isinstance(target, str):
            target = ("", target)
        if not target or not target[1] or paused(target[0]):
            continue
        if key.startswith("resume-"):
            since = state["idle_since"].get(target[1])
            if since is None or now - since < SWE_IDLE:
                continue
        full = f"{target[0]}:{target[1]}:{key}"
        if full in state.get("told", {}) or now - state["sent"].get(full, 0) < COOLDOWN:
            continue
        # The holder of a browser is often working in it, and it is closed soon: that prompt does not wait.
        if status_of(target) not in (("idle", "done", "working") if key.startswith("cred-") else ("idle", "done")):
            continue
        out.append((full, target, text))
    return out


def read_btime(path="/proc/stat"):
    """Boot time (epoch s) from the btime line of /proc/stat; None where it does not exist (Windows)."""
    try:
        for line in Path(path).read_text(encoding="utf-8").splitlines():
            if line.startswith("btime "):
                return int(line.split()[1])
    except (OSError, ValueError):
        pass
    return None


def boot_plan(now, state, btime, hb_prev, local, remote):
    """Reboot event: [(key, target, text)] for each idle/done pane not yet told for this btime.
    hb_prev: mtime of the heartbeat before this run (None: never ran, no event). local: {pane: status}.
    remote: {machine: {pane: status}}."""
    if btime is None:
        return []
    boot = state.setdefault("boot", {})
    if boot.get("btime") != btime:
        if hb_prev is None or hb_prev >= btime:
            return []  # not a new boot as far as the last --act run knows
        boot.clear()
        boot.update({"btime": btime, "done": []})
    if now - btime < BOOT_WAIT or now - btime > BOOT_WINDOW:
        return []
    out = []
    for machine, panes in (("", local), *remote.items()):
        if paused(machine):
            continue
        for pane, status in panes.items():
            key = f"{machine}:{pane}"
            if status in ("idle", "done") and key not in boot["done"]:
                out.append((key, (machine, pane), BOOT_TEXT))
    return out


def herdr_cmd(machine, *a):
    return ["herdr", *(["--machine", machine] if machine else []), *a]


def load_state(d=None):
    try:
        st = json.loads((Path(d or STATE_DIR) / "state.json").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        st = {}
    return {"sent": dict(st.get("sent") or {}), "idle_since": dict(st.get("idle_since") or {}), "boot": dict(st.get("boot") or {}),
            "told": dict(st.get("told") or {}),
            "remote_fail": dict(st.get("remote_fail") or {}),
            "release": dict(st.get("release") or {}), "gh_limited": int(st.get("gh_limited") or 0)}


def save_state(st, now, d=None):
    d = Path(d or STATE_DIR)
    d.mkdir(parents=True, exist_ok=True)
    st["sent"] = {k: v for k, v in st["sent"].items() if now - v < 24 * 3600}
    (d / "state.json").write_text(json.dumps(st), encoding="utf-8")


def track_idle(state, panes, now):
    """panes: {pane: status}. Remember since when each swe pane is idle; forget the others."""
    keep = {}
    for pane, status in panes.items():
        if status in ("idle", "done"):
            keep[pane] = state["idle_since"].get(pane, now)
    state["idle_since"] = keep


HOME_RE = re.compile(r"""(?:[A-Za-z]:)?[\\/]+(?:home|Users)[\\/]+[^\\/\s:'"]+""")
SECRET_RE = re.compile(
    r"(?i:(?:token|password|passwd|secret|api[_-]?key|authorization|cookie)\s*[=:]\s*(?:(?:bearer|basic|token)\s+)?\S+)"
    r"|(?i:\bbearer\s+\S+)"
    r"|(?<=://)[^/\s@]+(?=@)"  # user:password in a URL
    r"|\b(?:gh[a-z]_|github_pat_|sk-|eyJ)[\w.-]+"
    r"|[A-Za-z0-9_-]{32,}|[A-Za-z0-9+/]{40,}=*")


def redact(text):
    """text without home directory paths and without strings that look like a token."""
    return SECRET_RE.sub("[redacted]", HOME_RE.sub("~", text.replace(str(Path.home()), "~")))


def sh(cmd, timeout=60):
    r = subprocess.run(cmd, capture_output=True, timeout=timeout, **UTF8)
    if r.returncode != 0:
        last = redact(((r.stderr or "").strip().splitlines() or [""])[-1])[:200]  # redact first: a cut token may not match
        raise RuntimeError(redact(f"{' '.join(cmd[:3])} exit {r.returncode}") + (f": {last}" if last else ""))
    return r.stdout


def remote_agents(machine):
    """This project's agent rows on a remote machine. A failure is tried once more after REMOTE_RETRY_WAIT,
    but not when a hung call used up REMOTE_BUDGET."""
    end = time.monotonic() + REMOTE_BUDGET
    for last_try in (False, True):
        try:
            out = sh(herdr_cmd(machine, "agent", "list"), timeout=end - time.monotonic())
            return [a for a in json.loads(out)["result"]["agents"] if in_project(a)]
        except (RuntimeError, OSError, ValueError, KeyError, subprocess.TimeoutExpired):
            if last_try or time.monotonic() + REMOTE_RETRY_WAIT >= end:
                raise
        time.sleep(REMOTE_RETRY_WAIT)


def gather(roles, agents, swe, errors, now, state):
    """Facts for plan(). Each source that fails adds one line to `errors` and leaves its fact empty.
    state["remote_fail"]: {machine: failed patrols in a row}; below REMOTE_FAIL_MAX a remote failure only warns.
    state["gh_limited"]: patrols in a row with a GitHub rate limit; below GH_LIMIT_MAX it only warns.
    state["release"]: {"sha", "tag", "due"} of the last final release check; the same sha and tag are not asked again."""
    f = {"roles": roles, "merge": [], "review": [], "release_due": False, "local_ready": 0, "swe_count": len(swe),
         "ready_py": 0, "swe_py": 0, "remote": {}, "inprog": [], "stall": False, "login": [], "review_runs": review_runs(now),
         "qa_runs": qa_runs(now), "swe_runs": swe_runs(now), "cred": cred_expired(now)}
    pq = [sys.executable, "-I", str(ROOT / "tools/pr_queue.py")]
    limited = []  # failures of GitHub sources that are a rate limit

    def gh_failed(source, e):
        (limited if GH_LIMIT_RE.search(str(e)) else errors).append(f"{source}: {e}")

    try:
        f["merge"] = [(int(l.split()[0]), l.split()[1]) for l in sh([*pq, "ready-to-merge"]).splitlines() if l.strip()]
    except (RuntimeError, OSError, ValueError, subprocess.TimeoutExpired) as e:
        gh_failed("ready-to-merge", e)
    try:
        f["review"] = [int(l.split()[0].lstrip("#")) for l in sh([*pq, "list"]).splitlines() if l.strip()]
    except (RuntimeError, OSError, ValueError, subprocess.TimeoutExpired) as e:
        gh_failed("pr_queue list", e)
    qlocal = ROOT / "tasks/queue-local.md"
    f["ready_py"] = queue_ready_py(qlocal)
    f["local_ready"] = max(0, queue_ready(qlocal) - f["ready_py"])
    f["swe_py"], n_doc = count_py_swe(swe, qlocal)
    f["swe_count"] = len(swe) - f["swe_py"] - n_doc
    f["swe_py"] += sum(i["alive"] for _, i in swe_run.read_slots())  # they share the py slots (decision 265)
    for machine, queue in REMOTE_LINES:
        if not paused(machine) and (ROOT / queue).exists():  # else: no queue check, no herdr command to that machine
            f["remote"][machine] = {"ready": queue_ready(ROOT / queue), "win_lead": None, "status": {}}
    main_age = None
    try:
        c = json.loads(sh(["gh", "api", f"repos/{REPO}/commits/main", "-H", "Accept: application/vnd.github+json"]))
        main_age = now - parse_time(c["commit"]["committer"]["date"])
        sha = c["sha"]
        tags = [t for t in sh(["git", "-C", str(ROOT), "tag", "--list", "v*", "--sort=-v:refname"]).split() if "-" not in t]
        cached = state["release"]
        if tags and main_age >= RELEASE_QUIET and (cached.get("sha"), cached.get("tag")) == (sha, tags[0]):
            f["release_due"] = bool(cached.get("due"))
        elif tags and main_age >= RELEASE_QUIET:
            ahead = json.loads(sh(["gh", "api", f"repos/{REPO}/compare/{tags[0]}...main"])).get("ahead_by", 0)
            runs = json.loads(sh(["gh", "api", f"repos/{REPO}/commits/{sha}/check-runs"])).get("check_runs", [])
            ok = bool(runs) and all(r.get("status") == "completed" and r.get("conclusion") in ("success", "skipped", "neutral") for r in runs)
            f["release_due"] = ahead > 0 and ok
            if runs and all(r.get("status") == "completed" for r in runs):  # not while CI still runs
                state["release"] = {"sha": sha, "tag": tags[0], "due": f["release_due"]}
    except (RuntimeError, OSError, ValueError, KeyError, subprocess.TimeoutExpired) as e:
        gh_failed("main", e)
    try:
        prs = json.loads(sh(["gh", "pr", "list", "-R", REPO, "--state", "open", "--json", "updatedAt", "--limit", "100"]))
        quiet = all(now - parse_time(p["updatedAt"]) > STALL_AFTER for p in prs)
        f["stall"] = main_age is not None and main_age > STALL_AFTER and quiet and bool(
            f["local_ready"] or f["ready_py"] or sum(r["ready"] for r in f["remote"].values()))
    except (RuntimeError, OSError, ValueError, KeyError, subprocess.TimeoutExpired) as e:
        gh_failed("open PRs", e)
    try:
        issues = json.loads(sh(["gh", "issue", "list", "-R", REPO, "--state", "open", "--label", "status:in-progress",
                                "--json", "number,title", "--limit", "100"]))
        for i in issues:
            m = re.match(r"\[([^\]]+)\]", i["title"])
            for a in swe:
                if m and re.search(rf"[\\/]wt[\\/]{re.escape(m.group(1))}-(swe|design)-\d+([\\/]|$)", a.get("cwd") or ""):
                    f["inprog"].append((i["number"], a["pane_id"]))
    except (RuntimeError, OSError, ValueError, KeyError, subprocess.TimeoutExpired) as e:
        gh_failed("in-progress issues", e)
    n = state["gh_limited"] = state["gh_limited"] + 1 if limited else 0  # one per patrol, however many sources
    for line in limited:
        if n >= GH_LIMIT_MAX:
            errors.append(f"{line} (rate limit, {n} patrols in a row)")
        else:
            print(f"patrol --act: warning: {redact(line)} (rate limit, {n}/{GH_LIMIT_MAX})", file=sys.stderr)
    fails = state["remote_fail"]
    state["remote_fail"] = {m: 0 for m in f["remote"]}  # a paused machine is not checked: its count is dropped
    for machine, r in f["remote"].items():
        try:
            rows = remote_agents(machine)
            r["status"] = {a["pane_id"]: a["agent_status"] for a in rows}
            r["win_lead"] = next((a["pane_id"] for a in rows if "win-lead" in (a.get("name") or "")), None)
        except (RuntimeError, OSError, ValueError, KeyError, subprocess.TimeoutExpired) as e:
            n = state["remote_fail"][machine] = fails.get(machine, 0) + 1
            if n >= REMOTE_FAIL_MAX:
                errors.append(f"{machine} herdr: {e} ({n} patrols in a row)")
            else:
                print(f"patrol --act: warning: {machine} herdr: {redact(str(e))}", file=sys.stderr)
        else:
            if r["ready"] and not r["win_lead"]:
                errors.append(f"{machine}: no win-lead")
    for a in agents:
        if a.get("workspace_id") != WS or not a.get("agent"):
            continue
        try:
            scr = sh(["herdr", "pane", "read", a["pane_id"], "--source", "visible"], timeout=20)
        except (RuntimeError, OSError, subprocess.TimeoutExpired) as e:
            try:  # the tab may have been closed between the agent list and the read
                gone = a["pane_id"] not in {p.get("pane_id") for p in json.loads(sh(["herdr", "pane", "list", "--workspace", WS], timeout=20))["result"]["panes"]}
            except (RuntimeError, OSError, ValueError, KeyError, TypeError, subprocess.TimeoutExpired):
                gone = False
            if gone:
                print(f"pane gone {a['pane_id']}")
            else:
                errors.append(f"pane read {a['pane_id']}: {e}")
            continue
        if LOGIN_RE.search("\n".join(scr.splitlines()[-LOGIN_TAIL:])):  # only the match is used; the screen is not kept
            f["login"].append(a["pane_id"])
    return f


def parse_time(s):
    import calendar
    return calendar.timegm(time.strptime(s, "%Y-%m-%dT%H:%M:%SZ"))


def close_cred(expired, lead, now, state, lead_status):
    """Close the browsers that expired CLOSE_AFTER ago; cred_browser.py makes the checks and tells the holder and
    lead. When it refuses (e.g. another process has the pid), lead is told once per expiry."""
    for e in expired:
        if now - e["expires"] < cred_browser.CLOSE_AFTER or paused(""):
            continue
        try:
            cred_browser.close_expired(e["port"], now)
            print(f"CRED-BROWSER closed {e['port']} {e['name']} {e['task']}")
        except (cred_browser.Refused, OSError) as x:
            why = redact(str(x))
            print(f"patrol --act: cred_browser close {e['port']}: {why}", file=sys.stderr)
            full = f":{lead}:{cred_key(e, 'closefail')}"
            if not lead or full in state["told"] or lead_status not in ("idle", "done", "working"):
                continue
            try:
                sh(herdr_cmd("", "agent", "prompt", lead, f"CRED 關閉失敗：{e['name']} {e['port']} {e['task']} {e['holder']}：{why}"), timeout=15)
                state["told"][full] = now
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as x2:
                print(f"patrol --act: prompt {lead}: {redact(str(x2))}", file=sys.stderr)


def qa_slot_dead():
    """True when no run of tools/qa_run.py can be alive: no lock file, or a complete one whose process is gone. An empty,
    unreadable or incomplete file is not enough: qa_run.py makes the file before it writes the slot."""
    slot = qa_run.read_slot()
    if slot:
        return not slot["alive"]
    try:
        (qa_run.RUNS / "slot-1.lock").stat()
    except FileNotFoundError:
        return True
    except OSError:
        pass
    return False


def stop_qa_display(errors):
    """Stop the headless display of qa-p when its run is gone: a run that was killed leaves it on.
    The display is looked up before the slot: a run fills its slot before it starts the display, and stops the display
    before it clears the slot."""
    if paused(""):
        return
    try:
        if not sh(["pgrep", "-f", f"kwin_wayland --virtual --socket {qa_run.DISPLAY} "]).strip():
            return
    except (RuntimeError, OSError, subprocess.TimeoutExpired):  # exit 1: not running; no pgrep: Windows
        return
    if not qa_slot_dead():
        return
    try:
        rc = qa_run.display(ROOT, "--stop")
    except (OSError, subprocess.TimeoutExpired) as e:
        rc = type(e).__name__
    if rc == 0:
        print(f"QA-RUN display {qa_run.DISPLAY} stopped: no live run")
    else:
        errors.append(f"stop {qa_run.DISPLAY}: {rc}")


def run_act(roles, agents, swe, now=None):
    now = time.time() if now is None else now
    errors = []
    state = load_state()
    try:
        hb_prev = (STATE_DIR / "heartbeat").stat().st_mtime
    except OSError:
        hb_prev = None
    btime = read_btime()
    if btime is None:
        print("patrol --act: no /proc/stat btime (Windows): reboot check skipped", file=sys.stderr)
    local = {a["pane_id"]: a["agent_status"] for a in agents if a.get("workspace_id") == WS and a.get("agent")}
    track_idle(state, {a["pane_id"]: a["agent_status"] for a in swe}, now)
    f = gather(roles, agents, swe, errors, now, state)
    remote = {m: r["status"] for m, r in f["remote"].items()}
    keys = [k for k, _ in f["review_runs"] + f["qa_runs"] + f["swe_runs"]] + [cred_key(e, what) for e in f["cred"] for what in ("expired", "closefail")]
    state["told"] = {k: t for k, t in state["told"].items() if k.endswith(tuple(keys))}  # solved problems are forgotten
    status_of = lambda t: (remote.get(t[0], {}) if t[0] else local).get(t[1])
    sent = 0
    for full, target, text in plan(f, now, state, status_of):
        try:
            sh(herdr_cmd(target[0], "agent", "prompt", target[1], text), timeout=15)
            state["sent"][full] = now
            if full.endswith(tuple(keys)):
                state["told"][full] = now
            sent += 1
        except (RuntimeError, OSError, subprocess.TimeoutExpired) as e:
            errors.append(f"prompt {target[1]}: {e}")
    close_cred(f["cred"], roles.get("lead"), now, state, local.get(roles.get("lead")))
    stop_qa_display(errors)
    booted = 0
    for key, target, text in boot_plan(now, state, btime, hb_prev, local, remote):
        try:
            sh(herdr_cmd(target[0], "agent", "prompt", target[1], text), timeout=15)
            state["boot"]["done"].append(key)
            booted += 1
        except (RuntimeError, OSError, subprocess.TimeoutExpired) as e:
            errors.append(f"boot prompt {target[1]}: {e}")
    if booted:
        print(f"REBOOT {btime} prompted={booted}")
    for e in errors:
        print(f"patrol --act: {redact(e)}", file=sys.stderr)
    try:
        save_state(state, now)
        (STATE_DIR / "heartbeat").write_text(f"{time.strftime('%Y-%m-%dT%H:%M:%S')} prompts={sent} errors={len(errors)}\n", encoding="utf-8")
    except OSError as e:
        print(f"patrol --act: state: {redact(str(e))}", file=sys.stderr)
        errors.append("state")
    return 1 if errors else 0


if __name__ == "__main__":
    main()
