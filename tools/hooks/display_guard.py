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
PAT = re.compile(r"\bnfview\b.*\b(test-video|test-play|play)\b|\bnfplay\b.*\b(play|test-play)\b"
                 r"|^(\S*/)?mpv\b|\bspectacle\b|^grim\b|import\s+-window\s+root")
READONLY = {"rg", "grep", "git", "cat", "sed", "less", "head", "tail", "echo", "printf", "ls", "wc", "awk", "jq", "fd", "find", "pgrep", "pkill", "kill"}
gui = False
for seg in re.split(r"[;&|\n]+", cmd):
    seg = seg.strip().lstrip("(").strip()
    if not seg or seg.split()[0] in READONLY:
        continue
    if PAT.search(seg):
        gui = True
if not gui or "headless.sh" in cmd or "WAYLAND_DISPLAY=nftest" in cmd:
    sys.exit(0)
root = os.path.dirname(os.path.dirname(os.path.dirname(os.path.realpath(__file__))))
reason = (f"使用者要求：測試視窗不可開在使用者桌面。改用 {root}/tools/headless.sh <指令>，"
          f"例如 {root}/tools/headless.sh ./target/release/nfview test-play 20。"
          "它在私有的無頭 KWin 顯示上跑，仍用 GPU。不要截桌面的圖。")
print(json.dumps({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny",
                                         "permissionDecisionReason": reason}}, ensure_ascii=False))
