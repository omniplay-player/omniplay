"""$NF_ROLES_FILE for notifications only: who gets a prompt and which pane a message names.

Never use the result for a permission check (who may grant, revoke, hold or run a lease, what the
display guard denies): any agent can set an environment variable. Those read the repo's files."""
import json
import os
import re
import sys
from pathlib import Path

PANE = re.compile(r"[A-Za-z0-9_.-]+:[A-Za-z0-9_.-]+")
# A pane id is like w1A:pCP. A far longer one does not fit on a command line (Windows: 32767
# characters), so `herdr agent prompt` would fail before it starts.
PANE_MAX = 64
LIMIT = 65536  # bytes; a roles file is a few lines


class Roles(dict):
    """Roles with defaults. Reading a role whose pane the file should have given, but did not,
    warns on stderr (once per role). The warning holds no value and no path from the file."""

    def __init__(self, roles, bad):
        super().__init__(roles)
        self.bad = bad  # role -> why the default is used

    def __getitem__(self, role):
        why = self.bad.pop(role, None)
        if why:
            try:
                print(f"WARN NF_ROLES_FILE: {role}: {why}，改用預設 pane", file=sys.stderr)
            except Exception:
                pass  # a warning must not change what the caller does
        return super().__getitem__(role)

    def get(self, role, default=None):
        return self[role] if role in self else default


def override(roles):
    """`roles` with the panes of $NF_ROLES_FILE for the same role names. An unset variable leaves
    every pane. A file that cannot be read or parsed, a missing role or a value that is no pane id
    leaves the given pane, with a warning when that role is read. Never raises."""
    path = os.environ.get("NF_ROLES_FILE")
    if not path:
        return Roles(roles, {})
    out, bad, data = dict(roles), {}, None
    try:
        if Path(path).is_file():  # not a pipe or a device, which could block a hook
            with open(path, "rb") as f:
                data = json.loads(f.read(LIMIT).decode("utf-8-sig"))
    except Exception:
        pass
    for role in out:
        if not isinstance(data, dict):
            bad[role] = "檔案不存在、讀不到或不是 JSON 物件"
        elif role not in data:
            bad[role] = "缺少這個角色"
        elif not isinstance(data[role], str):
            bad[role] = "值不是字串"
        elif len(data[role]) > PANE_MAX:
            bad[role] = f"值超過 {PANE_MAX} 字元"
        elif not PANE.fullmatch(data[role]):
            bad[role] = "值不是 pane 格式"
        else:
            out[role] = data[role]
    return Roles(out, bad)
