#!/usr/bin/env python3
"""Stop: when the turn started from "請執行 <handoff>", require a Reply and a notification.
- Reply section must be non-empty.
- A `herdr agent prompt` must have been sent after that message (KICKOFF-* and *-review exempt).
Blocks at most once per stop (stop_hook_active)."""
import json
import re
import sys
from pathlib import Path
import os as _os
sys.path.insert(0, _os.path.dirname(_os.path.realpath(__file__)))
from common import read_input, is_coordinator, notify_coordinator, CONFIG, herdr

inp = read_input()
if is_coordinator(inp) or inp.get("stop_hook_active"):
    sys.exit(0)
tp = inp.get("transcript_path")
if not tp or not Path(tp).exists():
    sys.exit(0)

entries = []
for line in Path(tp).read_text(errors="replace").splitlines():
    try:
        entries.append(json.loads(line))
    except Exception:
        pass


def user_text(e):
    if e.get("type") != "user":
        return None
    c = e.get("message", {}).get("content")
    if isinstance(c, str):
        return c
    if isinstance(c, list):
        texts = [x.get("text", "") for x in c if isinstance(x, dict) and x.get("type") == "text"]
        return "\n".join(texts) if texts else None
    return None


last = None
for i, e in enumerate(entries):
    t = user_text(e)
    if t is not None and not t.startswith("<"):
        last = (i, t)
if not last:
    sys.exit(0)
i, text = last
mi = re.match(r"\s*請執行\s+issue\s*#(\d+)", text)
if mi:
    acted = False
    for e in entries[i + 1:]:
        if e.get("type") != "assistant":
            continue
        for c in e.get("message", {}).get("content", []) or []:
            if isinstance(c, dict) and c.get("type") == "tool_use":
                cmd = json.dumps(c.get("input", {}), ensure_ascii=False)
                if re.search(r"issue\.py\S*\s+(comment|pr|review|merge|open)\b", cmd):
                    acted = True
    if not acted:
        print(json.dumps({"decision": "block", "reason": f"還沒有用 tools/issue.py 回報 issue #{mi.group(1)}（comment、pr、review 或 merge）。"
                          "工作還在進行中就用 comment 寫目前狀態；需要別的角色動作時加 --notify <角色>"}, ensure_ascii=False))
    sys.exit(0)
m = re.match(r"\s*請執行\s+(/\S+\.md)", text)
if not m:
    sys.exit(0)
handoff = Path(m.group(1))
problems = []
if handoff.exists():
    body = handoff.read_text()
    reply = body.split("## Reply", 1)[1] if "## Reply" in body else ""
    if not reply.strip():
        problems.append(f"交接單 {handoff} 的 Reply 區是空的：寫上結果、證據或 Needs Clarification")
notified = False
for e in entries[i + 1:]:
    if e.get("type") != "assistant":
        continue
    for c in e.get("message", {}).get("content", []) or []:
        if isinstance(c, dict) and c.get("type") == "tool_use" and "herdr agent prompt" in json.dumps(c.get("input", {}), ensure_ascii=False):
            notified = True
review = handoff.name.endswith("-review.md")
if review and handoff.exists() and "**Review：**" in body:
    # review tabs have no Bash: the hook tells lead that the verdict is written (once per verdict)
    import subprocess, hashlib, os
    from common import STATE
    STATE.mkdir(parents=True, exist_ok=True)
    mark = STATE / ("review-" + hashlib.sha1(reply.encode()).hexdigest()[:12])
    if not mark.exists():
        mark.touch()
        verdict = "PASS" if "**Review：** PASS" in body else "FAIL"
        text = f"{handoff.stem} 判定 {verdict}，見 {handoff}"
        if os.environ.get("NF_HOOK_DRYRUN"):
            print(f"[dryrun] -> {CONFIG['lead']}: {text}", file=sys.stderr)
        else:
            subprocess.run([herdr(), "agent", "prompt", CONFIG["lead"], text], capture_output=True, timeout=10)
exempt = handoff.name.startswith("KICKOFF-") or review
if not notified and not exempt:
    problems.append("還沒有用 herdr agent prompt 通知下一個角色（AGENTS.md 流程）。工作還在進行中（例如等背景 build）就說明目前狀態後結束本輪")
if problems:
    print(json.dumps({"decision": "block", "reason": "；".join(problems)}, ensure_ascii=False))
