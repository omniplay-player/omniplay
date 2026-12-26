#!/usr/bin/env python3
"""Open and close the logged-in test browsers, ports 9336-9339 (lead decision 261, issue #1049). Linux only.

  python3 -I tools/cred_browser.py open <netflix|youtube|anon|appletv> --task <TaskID> [--play] [--minutes N]
  python3 -I tools/cred_browser.py close <port>                 (holder or lead)
  python3 -I tools/cred_browser.py extend <port> --minutes N    (holder)
  python3 -I tools/cred_browser.py status
  python3 -I tools/cred_browser.py login <netflix|youtube|appletv>          (lead)

open: headless only. N is at most 120 (default 60). --play is required before you play in the browser; the
caller must then hold the lease of the service (`nflease.py status --service S`, main slot). No lease is
taken here. `anon` gets a new temporary profile, which close deletes.
extend: adds N minutes; at most 240 minutes from the start in total.
Expiry closes nothing by itself: patrol.py tells the holder and lead once, and closes the browser 30 min
after the expiry with the checks of `close` (close_expired). Returning a lease does not close the browser.
login: when the login of a profile has expired. A visible Chrome without a CDP port, in which the user logs in.
It ends when the user closes the window, so run it in the background. No record, no time limit.
Exit codes: 0 done, 1 refused or failed.

Limits: this file never opens a CDP WebSocket and reads no cookie, storage, page or profile file; the only
request is /json/version on a port of SERVICES. 9222 and 9223 (the user's own Chrome) are never used.
Only the user types a password (handoff/CREDENTIALS.md); `login` reads and prints nothing of it.
tools/hooks/display_guard.py refuses a Chrome that an agent starts on these profiles directly.

State: ~/.local/state/omniplay/cred-browser/<port>.json (mode 600): name, port, pid, profile, holder pane,
task, start and expiry (epoch s).
Tests: $NF_CRED_TEST_DIR replaces the home directory. Only together with it, $NF_CRED_CHROME replaces Chrome,
$NF_CRED_NFLEASE nflease.py and $NF_CRED_NOTIFY notify-send, so a fake lease can never open a real profile.
"""
import argparse
import contextlib
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

try:
    import fcntl
    import pwd
except ImportError:  # Windows: patrol.py still imports this file
    fcntl = pwd = None

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools/hooks"))  # python -I leaves it out
from notify_roles import override

ROLES = json.loads((ROOT / "tools/hooks/roles.json").read_text(encoding="utf-8"))  # permission checks read only this
# name -> (port, profile under ~/.cache/omniplay, lease that --play needs). A new row is the first login
# design of a service: lead must agree (decision 261, section 2.1). A new profile: also display_guard.py.
SERVICES = {"netflix": (9336, "nf-web/chrome", "netflix"),
            "youtube": (9337, "yt-test/chrome", None),
            "anon": (9338, None, None),  # None: a new anon-<time>/chrome for each open
            "appletv": (9339, "appletv-test/chrome", "appletv")}
LOGIN_PAGE = {"netflix": "https://www.netflix.com/login", "youtube": "https://www.youtube.com/", "appletv": "https://tv.apple.com/"}
CHROME = "/usr/bin/google-chrome-stable"
MINUTES, MINUTES_MAX, TOTAL_MAX = 60, 120, 240
CLOSE_AFTER = 30 * 60  # s after the expiry: patrol.py closes the browser
START_WAIT, TERM_WAIT, GONE_WAIT = 20, 10, 5  # s
UTF8 = {"encoding": "utf-8", "errors": "replace"}
PANE = re.compile(r"[A-Za-z0-9_.-]+:[A-Za-z0-9_.-]+")
TASK = re.compile(r"[A-Za-z0-9][A-Za-z0-9._-]{0,63}")


class Refused(Exception):
    """The command did not do its work; the text says why."""


# ---- places ----
def real_home():
    """From the user database: $HOME cannot point the tool or nflease.py to other state."""
    return Path(pwd.getpwuid(os.getuid()).pw_dir) if pwd else Path.home()


def test_dir():
    d = os.environ.get("NF_CRED_TEST_DIR")
    if not d:
        return None
    d = Path(d).resolve()
    real = (real_home() / ".cache/omniplay").resolve()
    for sub in ("", *(p for _, p, _ in SERVICES.values() if p)):
        if (d / ".cache/omniplay" / sub).resolve().is_relative_to(real):
            raise Refused("NF_CRED_TEST_DIR 指到真的設定檔目錄")
    return d


def cache():
    return (test_dir() or real_home()) / ".cache/omniplay"


def state_dir():
    return (test_dir() or real_home()) / ".local/state/omniplay/cred-browser"


def replaced(var, default):
    """The test replacement $var, only with NF_CRED_TEST_DIR; there the real program is never the default."""
    if not test_dir():
        return default
    if not os.environ.get(var):
        raise Refused(f"設了 NF_CRED_TEST_DIR 時也要設 {var}")
    return os.environ[var]


@contextlib.contextmanager
def locked():
    """One open, close or extend at a time (also patrol.py)."""
    if fcntl is None:
        raise Refused("只支援 Linux")
    d = state_dir()
    d.mkdir(parents=True, exist_ok=True)
    d.chmod(0o700)
    with open(d / ".lock", "a") as f:
        fcntl.flock(f, fcntl.LOCK_EX)
        yield


# ---- state files ----
def is_anon(profile):
    """True only for <cache>/anon-<digits>/chrome whose directory is a real one in the cache directory."""
    p, c = Path(profile), cache()
    return (p.name == "chrome" and p.parent.parent == c and re.fullmatch(r"anon-[0-9-]+", p.parent.name) is not None
            and not p.parent.is_symlink() and p.parent.resolve().parent == c.resolve())


def load(port):
    """The record of the port, or None. A record that does not fit SERVICES is refused, not used."""
    try:
        text = (state_dir() / f"{port}.json").read_text(encoding="utf-8")
    except FileNotFoundError:
        return None
    except (OSError, UnicodeDecodeError) as x:
        raise Refused(f"狀態檔 {port}.json 讀不到（{type(x).__name__}），請 lead 處理")
    try:
        e = json.loads(text)
        want, sub, _ = SERVICES[e["name"]]
        ok = (e["port"] == port == want and type(e["pid"]) is int and e["pid"] > 1 and PANE.fullmatch(e["holder"])
              and TASK.fullmatch(e["task"]) and type(e["start"]) is int and type(e["expires"]) is int
              and (e["profile"] == str(cache() / sub) if sub else is_anon(e["profile"])))
    except (ValueError, KeyError, TypeError):
        ok = False
    if not ok:
        raise Refused(f"狀態檔 {port}.json 的內容不對，請 lead 處理")
    return e


def save(e):
    f = state_dir() / f"{e['port']}.json"
    tmp = f.with_suffix(".tmp")
    tmp.unlink(missing_ok=True)
    with os.fdopen(os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "w", encoding="utf-8") as out:
        json.dump(e, out, ensure_ascii=False)
    tmp.replace(f)


def entries():
    """(records, problems): every record, and the text of each one that cannot be used."""
    out, bad = [], []
    for port, _, _ in SERVICES.values():
        try:
            e = load(port)
        except Refused as x:
            bad.append(str(x))
        else:
            if e:
                out.append(e)
    return out, bad


def forget(e):
    """Delete the temporary profile of `anon`, then the record."""
    if e["name"] == "anon":
        if not is_anon(e["profile"]):
            raise Refused("anon 的目錄不在允許的位置，不刪除")
        with contextlib.suppress(FileNotFoundError):
            shutil.rmtree(Path(e["profile"]).parent)
    (state_dir() / f"{e['port']}.json").unlink(missing_ok=True)


# ---- processes and ports ----
def cmdline(pid):
    """Command line of pid, words separated by one space; "" when gone or a zombie. (Chrome rewrites its own
    with spaces in place of the NULs, so the words cannot be told apart better than this.)"""
    try:
        return Path(f"/proc/{pid}/cmdline").read_bytes().replace(b"\0", b" ").decode("utf-8", "replace").strip()
    except OSError:
        return ""


def has(cmd, option, value):
    return re.search(rf"(?:^| ){re.escape(option)}={re.escape(str(value))}/?(?= |$)", cmd) is not None


def uses(cmd, profile):
    return "--user-data-dir" in cmd and any(has(cmd, "--user-data-dir", p) for p in {str(profile), os.path.realpath(profile)})


def matches(pid, e):
    """True when pid is the browser of the record: its profile and its port, not a child process."""
    cmd = cmdline(pid)
    return uses(cmd, e["profile"]) and has(cmd, "--remote-debugging-port", e["port"]) and " --type=" not in cmd


def profile_pids(profile):
    return [int(p.name) for p in Path("/proc").iterdir() if p.name.isdigit() and uses(cmdline(p.name), profile)]


def listeners(port):
    """(listening, pids) of the TCP port."""
    try:
        r = subprocess.run(["ss", "-H", "-ltnp", f"sport = :{port}"], capture_output=True, timeout=10, **UTF8)
    except (OSError, subprocess.SubprocessError) as x:
        raise Refused(f"ss 失敗（{type(x).__name__}）")
    if r.returncode != 0:
        raise Refused(f"ss 失敗（結束碼 {r.returncode}）")
    return bool(r.stdout.strip()), {int(x) for x in re.findall(r"\bpid=(\d+)", r.stdout)}


def answers(port):
    """True when /json/version answers. No proxy; the answer (it names the WebSocket) is not kept."""
    try:
        opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
        with opener.open(f"http://127.0.0.1:{port}/json/version", timeout=2) as r:
            return "Browser" in json.loads(r.read(65536))
    except (OSError, ValueError):
        return False


def until(check, seconds):
    end = time.monotonic() + seconds
    while not check():
        if time.monotonic() >= end:
            return False
        time.sleep(0.1)
    return True


def gone(e):
    """True when nothing of the recorded browser is left (it ended by itself, or was stopped)."""
    return not matches(e["pid"], e) and not listeners(e["port"])[0] and not profile_pids(e["profile"])


def stop(e):
    """TERM, then KILL after TERM_WAIT, only to a process that matches the record. The pidfd is opened before
    the check, so another process that gets the same pid later receives nothing."""
    try:
        fd = os.pidfd_open(e["pid"])
    except ProcessLookupError:
        fd = None
    try:
        if fd is None or not matches(e["pid"], e):
            if gone(e):
                return
            raise Refused(f"pid {e['pid']} 的 cmdline 沒有這個設定檔與埠 {e['port']}，不結束它。請 lead 處理")
        for sig, wait in ((signal.SIGTERM, TERM_WAIT), (signal.SIGKILL, GONE_WAIT)):
            with contextlib.suppress(ProcessLookupError):
                signal.pidfd_send_signal(fd, sig)
            if until(lambda: not matches(e["pid"], e), wait):
                break
    finally:
        if fd is not None:
            os.close(fd)
    if not until(lambda: gone(e), GONE_WAIT):
        raise Refused(f"埠 {e['port']} 還在聽，或還有程序用這個設定檔（pid {profile_pids(e['profile'])}）。紀錄保留，請再執行 1 次 close")


# ---- messages and permission ----
def prompt(pane, text):
    if pane == os.environ.get("HERDR_PANE_ID"):  # never prompt your own pane
        return
    try:
        ok = subprocess.run([os.environ.get("HERDR_BIN_PATH") or "herdr", "agent", "prompt", pane, text],
                            capture_output=True, timeout=15).returncode == 0
    except (OSError, subprocess.SubprocessError):
        ok = False
    if not ok:
        print(f"cred_browser: 警告：通知不到 {pane}：{text}", file=sys.stderr)


def lead_pane():
    return override(ROLES)["lead"]  # only who is told ($NF_ROLES_FILE); who may close reads ROLES


def caller():
    me = os.environ.get("HERDR_PANE_ID", "")
    if not PANE.fullmatch(me):
        raise Refused("沒有 HERDR_PANE_ID，不知道是誰在用。請在 herdr 的 pane 執行")
    return me


def require_lease(service, me):
    """`me` must hold the main lease of the service on this machine, not expired. Unreadable output refuses."""
    tool = replaced("NF_CRED_NFLEASE", str(ROOT / "tools/nflease.py"))
    env = {k: v for k, v in os.environ.items() if not k.startswith("NF_LEASE_")} | {"HOME": str(real_home())}
    try:
        r = subprocess.run([sys.executable, "-I", tool, "status", "--service", service], capture_output=True, timeout=20,
                           env=env, **UTF8)
    except (OSError, subprocess.SubprocessError) as x:
        raise Refused(f"nflease.py status 失敗（{type(x).__name__}），不開瀏覽器")
    prefix = "" if service == "netflix" else f"{service} "
    m = re.search(rf"^{prefix}holder: \S+ (\S+) since .*$", r.stdout, re.M)
    if r.returncode != 0 or not m or m[1] != me or "(EXPIRED)" in m[0] or "machine=" in m[0]:
        raise Refused(f"--play 要 {service} 的租約，{me} 不是有效的持有者。先照 handoff/NETFLIX-SESSION.md 領租約")


# ---- commands ----
def clock(t):
    return time.strftime("%m-%d %H:%M", time.localtime(t))


def free_profile(name):
    """The profile directory of a service, which exists and which no process uses."""
    profile = cache() / SERVICES[name][1]
    if not profile.is_dir():
        raise Refused(f"{name} 還沒有設定檔目錄。第 1 次登入由 lead 處理")
    pids = profile_pids(profile)
    if pids:
        raise Refused(f"已經有程序用 {name} 的設定檔（pid {pids}）")
    return profile


def new_anon():
    cache().mkdir(parents=True, exist_ok=True)
    for _ in range(3):
        d = cache() / f"anon-{time.strftime('%Y%m%d-%H%M%S')}"
        try:
            d.mkdir(mode=0o700)
            return d / "chrome"
        except FileExistsError:
            time.sleep(1)
    raise Refused("建立不了 anon 的暫時目錄")


def launch(e):
    """Start the browser in its own session and return its pid; nothing stays behind on failure."""
    chrome = replaced("NF_CRED_CHROME", CHROME)
    args = ["--headless=new", "--mute-audio", f"--user-data-dir={e['profile']}", f"--remote-debugging-port={e['port']}",
            "--remote-debugging-address=127.0.0.1", "--no-first-run", "--no-default-browser-check", "--disable-extensions",
            "about:blank"]
    try:
        proc = subprocess.Popen([chrome, *args], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                                stderr=subprocess.DEVNULL, start_new_session=True, cwd="/")
    except OSError as x:
        raise Refused(f"Chrome 起不來（{type(x).__name__}）")
    try:
        until(lambda: proc.poll() is not None or answers(e["port"]), START_WAIT)
        if proc.poll() is None and answers(e["port"]):
            for pid in listeners(e["port"])[1]:
                if matches(pid, e):
                    return pid
        raise Refused(f"Chrome 沒有在 {e['port']} 正確啟動，已結束它")
    except BaseException:
        for sig, wait in ((signal.SIGTERM, TERM_WAIT), (signal.SIGKILL, GONE_WAIT)):
            with contextlib.suppress(ProcessLookupError):
                os.killpg(proc.pid, sig)  # its own session: only what this call started
            with contextlib.suppress(subprocess.TimeoutExpired):
                proc.wait(wait)
                break
        raise


def c_open(a):
    me = caller()
    port, sub, lease = SERVICES[a.name]
    if not TASK.fullmatch(a.task):
        raise Refused("TaskID 的格式不對")
    if not 1 <= a.minutes <= MINUTES_MAX:
        raise Refused(f"--minutes 要在 1 到 {MINUTES_MAX}")
    if a.play and lease:
        require_lease(lease, me)
    with locked():
        old = load(port)
        if listeners(port)[0]:
            raise Refused(f"埠 {port} 已經在用"
                          + (f"（{old['task']} {old['holder']}，到 {clock(old['expires'])}）" if old else "（沒有紀錄，請 lead 處理）"))
        if old:
            if not gone(old):
                raise Refused(f"{a.name} 的前一個瀏覽器還有程序，先執行 close {port}")
            forget(old)
        profile = free_profile(a.name) if sub else new_anon()
        now = int(time.time())
        e = {"name": a.name, "port": port, "pid": 0, "profile": str(profile), "holder": me, "task": a.task,
             "start": now, "expires": now + a.minutes * 60}
        try:
            e["pid"] = launch(e)
            try:
                save(e)
            except BaseException:
                stop(e)
                raise
        except BaseException:
            if not sub:
                forget(e)
            raise
    print(f"開了 {a.name} 127.0.0.1:{port} pid {e['pid']}，到 {clock(e['expires'])}。用完執行 close {port}")
    if lease and not a.play:
        print(f"沒有加 --play：播放前要先領 `--service {lease}` 的租約")
    prompt(lead_pane(), f"CRED 開 {a.name} {port} {a.task} {me}")


def close(port, check, why=""):
    """Close the browser of the port and return its record. check(record) raises Refused when it may not be closed."""
    with locked():
        e = load(port)
        if not e:
            raise Refused(f"埠 {port} 沒有紀錄")
        check(e)
        stop(e)
        forget(e)
    for pane in dict.fromkeys((lead_pane(), e["holder"])):
        prompt(pane, f"CRED 關 {e['name']} {port} {e['task']} {e['holder']}{why}")
    return e


def c_close(a):
    me = caller()

    def check(e):
        if me not in (e["holder"], ROLES["lead"]):
            raise Refused(f"只有持有者 {e['holder']} 或 lead 可以關 {a.port}")
    e = close(a.port, check)
    print(f"關了 {e['name']} {a.port}")


def close_expired(port, now):
    """Only for patrol.py: close a browser that expired CLOSE_AFTER ago. The time is checked again under the
    lock, because the holder may have extended it."""
    def check(e):
        if now - e["expires"] < CLOSE_AFTER:
            raise Refused(f"埠 {port} 已延長")
    return close(port, check, f"（過期 {CLOSE_AFTER // 60} 分鐘，patrol 關閉）")


def c_extend(a):
    me = caller()
    if a.minutes < 1:
        raise Refused("--minutes 要大於 0")
    with locked():
        e = load(a.port)
        if not e:
            raise Refused(f"埠 {a.port} 沒有紀錄")
        if me != e["holder"]:
            raise Refused(f"只有持有者 {e['holder']} 可以延長 {a.port}")
        if not matches(e["pid"], e):
            raise Refused(f"{a.port} 的瀏覽器已經不在，執行 close {a.port}")
        new = max(e["expires"], int(time.time())) + a.minutes * 60
        if new - e["start"] > TOTAL_MAX * 60:
            raise Refused(f"從開始算合計不可超過 {TOTAL_MAX} 分鐘（最晚到 {clock(e['start'] + TOTAL_MAX * 60)}）")
        e["expires"] = new
        save(e)
    print(f"{e['name']} {a.port} 延長到 {clock(new)}")


def c_status(_):
    found, bad = entries()
    now = time.time()
    for e in found:
        flags = (" 過期" if now > e["expires"] else "") + ("" if matches(e["pid"], e) else " 程序不在")
        print(f"{e['name']} {e['port']} pid {e['pid']} {e['task']} {e['holder']} {clock(e['start'])} 到 {clock(e['expires'])}{flags}")
    for text in bad:
        print(text)
    known = {e["port"] for e in found}
    stray = [(n, p) for n, (p, _, _) in SERVICES.items() if p not in known and listeners(p)[0]]
    for name, port in stray:
        print(f"{name} {port} 在聽，但沒有可用的紀錄")
    if not (found or bad or stray):
        print("沒有開著的瀏覽器")


def c_login(a):
    me = caller()
    if me != ROLES["lead"]:
        raise Refused(f"只有 lead（{ROLES['lead']}）可以執行 login")
    chrome = replaced("NF_CRED_CHROME", CHROME)
    with locked():
        args = [f"--user-data-dir={free_profile(a.name)}", "--no-first-run", "--no-default-browser-check",
                "--disable-extensions", LOGIN_PAGE[a.name]]
        try:
            subprocess.run([replaced("NF_CRED_NOTIFY", "notify-send"), "-a", "Claude Code",
                            f"請在 Chrome 視窗重新登入測試用的 {a.name}，完成後關閉視窗",
                            f"來源：Claude Code（herdr {me}）{ROOT}"], capture_output=True, timeout=15, check=True)
        except (OSError, subprocess.SubprocessError) as x:
            raise Refused(f"notify-send 失敗（{type(x).__name__}），不開登入視窗")
        try:
            proc = subprocess.Popen([chrome, *args], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                                    stderr=subprocess.DEVNULL, start_new_session=True, cwd="/")
        except OSError as x:
            raise Refused(f"Chrome 起不來（{type(x).__name__}）")
    # Not under the lock: the user needs time, and `open` sees the process that uses the profile.
    print(f"開了 {a.name} 的登入視窗，等使用者關閉它", flush=True)
    code = proc.wait()
    if code != 0:
        raise Refused(f"登入視窗的 Chrome 結束碼 {code}")
    print(f"{a.name} 的登入視窗已關閉")


def main(argv=None):
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8", errors="replace")
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    ports = [p for p, _, _ in SERVICES.values()]
    p = sub.add_parser("open")
    p.add_argument("name", choices=list(SERVICES))
    p.add_argument("--task", required=True)
    p.add_argument("--play", action="store_true")
    p.add_argument("--minutes", type=int, default=MINUTES)
    p.set_defaults(fn=c_open)
    p = sub.add_parser("close")
    p.add_argument("port", type=int, choices=ports)
    p.set_defaults(fn=c_close)
    p = sub.add_parser("extend")
    p.add_argument("port", type=int, choices=ports)
    p.add_argument("--minutes", type=int, required=True)
    p.set_defaults(fn=c_extend)
    p = sub.add_parser("login")
    p.add_argument("name", choices=list(LOGIN_PAGE))
    p.set_defaults(fn=c_login)
    sub.add_parser("status").set_defaults(fn=c_status)
    a = ap.parse_args(argv)
    if sys.platform != "linux":
        print("cred_browser: 只支援 Linux", file=sys.stderr)
        return 1
    try:
        a.fn(a)
    except Refused as x:
        print(f"cred_browser: 拒絕：{x}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
