#!/usr/bin/env python3
"""PreToolUse(Bash): GUI tests must not open windows on the user's desktop.
Commands that start a window (nfview test-video/test-play/play, nfplay play/test-play, mpv,
cargo run of those) or capture the desktop must go through tools/headless.sh."""
import json
import os
import re
import sys
sys.path.insert(0, os.path.dirname(os.path.realpath(__file__)))
from common import read_input, is_coordinator

inp = read_input()
if is_coordinator(inp):
    sys.exit(0)
cmd = inp.get("tool_input", {}).get("command", "")
PAT = re.compile(r"\bnfview\b.*\b(test-video|test-play|test-audio|test-subs-render|play)\b|\bnfplay\b.*\b(play|test-play)\b"
                 r"|^(\S*/)?mpv\b|\bspectacle\b|^grim\b|import\s+-window\s+root")
READONLY = {"rg", "grep", "git", "cat", "sed", "less", "head", "tail", "echo", "printf", "ls", "wc", "awk", "jq", "fd", "find", "pgrep", "pkill", "kill"}
gui = False
for seg in re.split(r"[;&|\n]+", cmd):
    seg = seg.strip().lstrip("(").strip()
    if not seg or seg.split()[0] in READONLY:
        continue
    if PAT.search(seg):
        gui = True
root = os.path.dirname(os.path.dirname(os.path.dirname(os.path.realpath(__file__))))
main_wrapper = root + "/tools/headless.sh"
ok = main_wrapper in cmd or (os.path.realpath(inp.get("cwd", "")) == root and "tools/headless.sh" in cmd)
if not gui or ok:
    sys.exit(0)
reason = (f"使用者要求（一律用主 tree 的 headless.sh，worktree 裡的舊版會把聲音送到喇叭）：測試視窗不可開在使用者桌面，測試聲音不可從喇叭播出。改用 {root}/tools/headless.sh <指令>，"
          f"例如 {root}/tools/headless.sh ./target/release/nfview test-play 20。"
          "它在私有的無頭 KWin 顯示上跑，仍用 GPU；聲音送到不出聲的 nfnull。不要截桌面的圖。")
print(json.dumps({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny",
                                         "permissionDecisionReason": reason}}, ensure_ascii=False))
