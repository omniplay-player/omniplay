"""Shared helpers for the project's Claude Code hooks (see docs/workflow/hooks.md)."""
import json
import os
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from notify_roles import override

HERE = Path(__file__).resolve().parent
CONFIG = json.loads((HERE / "coordinator.json").read_text(encoding="utf-8"))
TMP = tempfile.gettempdir() if sys.platform == "win32" else "/tmp"
STATE = Path(os.environ.get("XDG_RUNTIME_DIR", TMP)) / "nfplay-hooks"

# `python3 -I` ignores PYTHONUTF8 and PYTHONIOENCODING; Windows would use the ANSI code page (cp950).
for stream in (sys.stdout, sys.stderr):
    if hasattr(stream, "reconfigure"):
        stream.reconfigure(encoding="utf-8")


def read_input():
    try:
        return json.loads(sys.stdin.buffer.read().decode("utf-8", errors="replace"))
    except Exception:
        return {}


def is_coordinator(inp):
    return inp.get("session_id") == CONFIG["session_id"]


def who():
    """Pane id and agent name of this hook's agent (best effort)."""
    pane = os.environ.get("HERDR_PANE_ID", "?")
    name = pane
    try:
        out = subprocess.run([herdr(), "agent", "get", pane], capture_output=True, encoding="utf-8", errors="replace",
                             timeout=5).stdout
        name = json.loads(out)["result"]["agent"].get("name") or pane
    except Exception:
        pass
    return pane, name


def herdr():
    return os.environ.get("HERDR_BIN_PATH") or "herdr"


def notify_pane():
    """The pane that ask_guard and notify prompt. The first one that is set wins:
    1. env var NF_HOOK_NOTIFY_PANE
    2. "notify_pane" in ~/.config/omniplay/hooks.json (%USERPROFILE% on Windows), e.g. {"notify_pane": "w3:pA"}
    3. "coordinator" in $NF_ROLES_FILE
    4. "pane" in coordinator.json (the coordinator of roles.json)
    A missing, unreadable or malformed file, or a value that cannot be a pane id, counts as not set."""
    pane = os.environ.get("NF_HOOK_NOTIFY_PANE")
    if pane:
        return pane
    try:
        path = Path.home() / ".config" / "omniplay" / "hooks.json"
        if path.is_file():
            pane = json.loads(path.read_text(encoding="utf-8-sig"))["notify_pane"]
            if isinstance(pane, str) and pane and pane.isprintable():
                return pane
    except Exception:
        pass  # the hook's deny must not depend on this file
    return override({"coordinator": CONFIG["pane"]})["coordinator"]


def notify_coordinator(text, key=None, every=300):
    """Prompt the coordinator pane, or the one set instead of it (notify_pane). `key` rate-limits repeats to one per `every` seconds.
    False: not sent (rate limit, or herdr failed: the caller's own decision must still happen)."""
    if key:
        try:
            STATE.mkdir(parents=True, exist_ok=True)
            f = STATE / re.sub(r'[/\\:*?"<>|]', "_", key)
            if f.exists() and time.time() - f.stat().st_mtime < every:
                return False
            f.touch()
        except OSError:
            pass  # no rate limit
    return prompt(notify_pane(), text)


def prompt(pane, text):
    """`herdr agent prompt`; False when it did not work (no herdr, unknown pane, timeout)."""
    if os.environ.get("NF_HOOK_DRYRUN"):
        print(f"[dryrun] -> {pane}: {text}", file=sys.stderr)
        return True
    try:
        return subprocess.run([herdr(), "agent", "prompt", pane, text], capture_output=True, timeout=10).returncode == 0
    except (OSError, subprocess.SubprocessError):
        return False
