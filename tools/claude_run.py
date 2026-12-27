"""Shared part of the tools that run a non-interactive `claude -p` in the background: tools/review_run.py (decision 257)
and tools/qa_run.py (decision 260). How to start one and how to book its cost; nothing about reviews or qa.

The limits of a tool stay in its own file, where they can be seen: allowed tools, model, time limit, prompt, hook
settings, environment of claude, number of slots.

This file never reads the API key (only claude-api does) and never shows an environment variable.
Environment: $NF_REPO, and $API_USAGE_FILE, the API usage ledger shared by the projects (default
~/Projects/netflix-linux-poc/api-usage/usage.jsonl; format: FORMAT.md in that directory).
Can be imported on Windows (patrol.py), where `fcntl` is None and nothing can be started.
"""
import contextlib
import ctypes
import json
import os
import re
import signal
import subprocess
import sys
import tempfile
import time
from datetime import datetime
from pathlib import Path

try:
    import fcntl
except ImportError:  # Windows
    fcntl = None

TOOLS = Path(__file__).resolve().parent
sys.path.insert(0, str(TOOLS / "hooks"))  # python -I leaves it out
from notify_roles import override

REPO = os.environ.get("NF_REPO", "omniplay-player/omniplay")
CLAUDE_API = Path.home() / ".local/bin/claude-api"
LEDGER = Path.home() / ".local/state/claude-api/ledger.tsv"  # time, USD, directory, model, note
USAGE = Path(os.environ.get("API_USAGE_FILE") or Path.home() / "Projects/netflix-linux-poc/api-usage/usage.jsonl")
MIN_LEFT = 2.0  # USD; with less left on the API key no claude is started (decision 263)
UTF8 = {"encoding": "utf-8", "errors": "replace"}
API_KEY = re.compile(r"sk-ant-[\w-]+")
# In the line of `claude-api status`: $2, $2.0, $1,234.56.
LEFT = re.compile(r"剩 \$(-?(?:\d{1,3}(?:,\d{3})+|\d+)(?:\.\d{1,2})?)(?![\d.,])")


def sh(cmd, timeout=60):
    r = subprocess.run(cmd, capture_output=True, timeout=timeout, stdin=subprocess.DEVNULL, **UTF8)
    if r.returncode != 0:
        raise RuntimeError(f"{' '.join(cmd[:3])} exit {r.returncode}: {r.stderr.strip()[-300:]}")
    return r.stdout


def main_tree():
    """The main tree, also when this file runs from a worktree."""
    return Path(sh(["git", "-C", str(TOOLS), "rev-parse", "--path-format=absolute", "--git-common-dir"]).strip()).parent


def tilde(path):
    home = str(Path.home())
    return "~" + str(path)[len(home):] if str(path).startswith(home + "/") else str(path)


def local_time(t):
    return time.strftime("%Y-%m-%d %H:%M", time.localtime(t))


def retry(fn, wait=5):
    """fn(); a failed gh or herdr call is tried 3 times."""
    for left in (2, 1, 0):
        try:
            return fn()
        except (RuntimeError, OSError, ValueError, KeyError, subprocess.TimeoutExpired):
            if not left:
                raise
            time.sleep(wait)


def gh_view(kind, n, fields):
    """The JSON fields of a PR (kind "pr") or an issue (kind "issue")."""
    return json.loads(sh(["gh", kind, "view", str(n), "-R", REPO, "--json", fields]))


def notify(role, text):
    """Prompt the pane of a role."""
    roles = override(json.loads((TOOLS / "hooks/roles.json").read_text(encoding="utf-8")))
    sh([os.environ.get("HERDR_BIN_PATH") or "herdr", "agent", "prompt", roles[role], text], timeout=15)


# ---- slots ----------------------------------------------------------------

def start_ticks(pid):
    """Start time of a process (clock ticks after boot), None when it is gone. Tells a reused pid apart."""
    try:
        f = Path(f"/proc/{pid}/stat").read_text(encoding="utf-8", errors="replace").rsplit(")", 1)[1].split()
    except (OSError, IndexError):
        return None
    return None if f[0] == "Z" else int(f[19])


def read_lock(path, *keys):
    """The text of a slot, None when it is free (no file, or empty) or one of the keys is missing. info["alive"] tells
    whether the process still runs. Takes no lock."""
    try:
        info = json.loads(Path(path).read_text(encoding="utf-8"))
        info["alive"] = info["ticks"] is not None and start_ticks(info["pid"]) == info["ticks"]
        for k in keys:
            info[k]
        return info
    except (OSError, ValueError, KeyError, TypeError):
        return None


def lock_slot(path):
    """fd of the locked slot file, None when another process holds it."""
    fd = os.open(path, os.O_RDWR | os.O_CREAT, 0o600)
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        os.close(fd)
        return None
    return fd


def set_slot(fd, info):
    os.ftruncate(fd, 0)
    if info:
        os.pwrite(fd, json.dumps(info).encode("utf-8"), 0)


# ---- run ------------------------------------------------------------------

def die_with_parent():
    ctypes.CDLL(None).prctl(1, signal.SIGTERM)  # PR_SET_PDEATHSIG: no claude is left without its slot


def budget_problem(api, limit, who):
    """Why claude must not start, None when enough money is left. api: path of claude-api. limit: seconds. who: name of
    the run in the message, with a space in front when it is Latin text. The output of `status` is never shown."""
    try:
        r = subprocess.run([api, "status"], capture_output=True, stdin=subprocess.DEVNULL, timeout=limit, **UTF8)
    except (OSError, subprocess.TimeoutExpired):
        return f"讀不到 API 預算，沒有起{who}"
    left = LEFT.findall(r.stdout)
    if r.returncode != 0 or len(left) != 1:
        return f"讀不到 API 預算，沒有起{who}"
    return f"API 剩餘金額不足 ${MIN_LEFT:g}，沒有起{who}" if float(left[0].replace(",", "")) < MIN_LEFT else None


def run_claude(cmd, cwd, env):
    """(exit code, stdout, stderr). env is used as it is. The output passes through unnamed files: a pipe would stay open
    as long as a grandchild of a killed claude lives, and text that looks like an API key must not reach a named file."""
    with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
        rc = subprocess.run(cmd, cwd=cwd, env=env, stdin=subprocess.DEVNULL, stdout=out, stderr=err,
                            preexec_fn=die_with_parent).returncode
        texts = []
        for f in (out, err):
            f.seek(0)
            texts.append(API_KEY.sub("[redacted]", f.read().decode("utf-8", errors="replace")))
    return rc, *texts


def outcome(rc, data, verdict, read_ok):
    if rc != 0 or not data or data.get("is_error") or not read_ok:
        return "ERROR"
    return verdict or "NO_VERDICT"


# ---- cost -----------------------------------------------------------------

def usage_row(role, note, data, result):
    """One row of the shared ledger (FORMAT.md). The tokens are summed over all models, like total_cost_usd.
    An unknown number is None."""
    models = data.get("modelUsage") or {}

    def tokens(key):
        return sum(m.get(key) or 0 for m in models.values()) if models else None

    return {"ts": datetime.now().astimezone().isoformat(timespec="seconds"), "project": "netflix-linux-poc", "role": role,
            "note": note, "model": ",".join(models), "session_id": data.get("session_id") or "",
            "num_turns": data.get("num_turns"), "input_tokens": tokens("inputTokens"), "output_tokens": tokens("outputTokens"),
            "cache_creation_tokens": tokens("cacheCreationInputTokens"), "cache_read_tokens": tokens("cacheReadInputTokens"),
            "total_cost_usd": data.get("total_cost_usd"), "result": result}


def add_usage(row):
    USAGE.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
    with open(os.open(USAGE.with_name("usage.lock"), os.O_WRONLY | os.O_CREAT, 0o600), "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        with open(os.open(USAGE, os.O_WRONLY | os.O_CREAT | os.O_APPEND, 0o600), "a", encoding="utf-8") as f:
            f.write(json.dumps(row, ensure_ascii=False) + "\n")


def print_today(prefix):
    """Print today's rows of the claude-api ledger whose note starts with prefix, and their total."""
    total, today = 0.0, datetime.now().date()
    try:
        lines = LEDGER.read_text(encoding="utf-8").splitlines()
    except OSError:
        lines = []
    for line in lines:
        c = line.split("\t")
        with contextlib.suppress(ValueError, IndexError):  # a line that is not a cost row
            t, cost, note = datetime.fromisoformat(c[0]).astimezone(), float(c[1]), c[4]
            if note.startswith(prefix) and t.date() == today:
                total += cost
                print(f"{t:%Y-%m-%d %H:%M} {note} ${cost:.2f}")
    print(f"today total=${total:.2f}")
