"""Shared helpers for the project's Claude Code hooks (see docs/workflow/hooks.md)."""
import json
import os
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
CONFIG = json.loads((HERE / "coordinator.json").read_text())
STATE = Path(os.environ.get("XDG_RUNTIME_DIR", "/tmp")) / "nfplay-hooks"


def read_input():
    try:
        return json.load(sys.stdin)
    except Exception:
        return {}


def is_coordinator(inp):
    return inp.get("session_id") == CONFIG["session_id"]


def who():
    """Pane id and agent name of this hook's agent (best effort)."""
    pane = os.environ.get("HERDR_PANE_ID", "?")
    name = pane
    try:
        out = subprocess.run([herdr(), "agent", "get", pane], capture_output=True, text=True, timeout=5).stdout
        name = json.loads(out)["result"]["agent"].get("name") or pane
    except Exception:
        pass
    return pane, name


def herdr():
    return os.environ.get("HERDR_BIN_PATH") or "herdr"


def notify_coordinator(text, key=None, every=300):
    """Prompt the coordinator pane. `key` rate-limits repeats to one per `every` seconds."""
    if key:
        STATE.mkdir(parents=True, exist_ok=True)
        f = STATE / key.replace("/", "_").replace(":", "_")
        if f.exists() and time.time() - f.stat().st_mtime < every:
            return False
        f.touch()
    if os.environ.get("NF_HOOK_DRYRUN"):
        print(f"[dryrun] -> {CONFIG['pane']}: {text}", file=sys.stderr)
        return True
    subprocess.run([herdr(), "agent", "prompt", CONFIG["pane"], text], capture_output=True, timeout=10)
    return True
