"""$NF_ROLES_FILE for notifications only: who gets a prompt and which pane a message names.

Never use the result for a permission check (who may grant, revoke, hold or run a lease, what the
display guard denies): any agent can set an environment variable. Those read the repo's files."""
import json
import os
import re
from pathlib import Path

PANE = re.compile(r"[A-Za-z0-9_.-]+:[A-Za-z0-9_.-]+")
LIMIT = 65536  # bytes; a roles file is a few lines


def override(roles):
    """`roles` with the panes of $NF_ROLES_FILE for the same role names. An unset variable, a file
    that cannot be read or parsed, or a value that is no pane id leaves the given pane. Never raises."""
    out = dict(roles)
    try:
        path = os.environ.get("NF_ROLES_FILE")
        if path and Path(path).is_file():  # not a pipe or a device, which could block a hook
            with open(path, "rb") as f:
                data = json.loads(f.read(LIMIT).decode("utf-8-sig"))
            for role in out:
                pane = data.get(role)
                if isinstance(pane, str) and PANE.fullmatch(pane):
                    out[role] = pane
    except Exception:
        pass
    return out
