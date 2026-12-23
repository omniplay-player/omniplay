#!/usr/bin/env python3
"""PreToolUse(AskUserQuestion): agents do not ask the user directly.
The question is forwarded to the coordinator, and the tool call is denied with routing rules."""
import json
import sys
import os as _os
sys.path.insert(0, _os.path.dirname(_os.path.realpath(__file__)))
from common import read_input, is_coordinator, who, notify_coordinator, notify_pane
from notify_roles import override

ROLES = json.loads(open(_os.path.join(_os.path.dirname(_os.path.realpath(__file__)), "roles.json"), encoding="utf-8").read())
ROLES = override(ROLES)  # only for the panes named in the message

inp = read_input()
if is_coordinator(inp):
    sys.exit(0)
pane, name = who()
qs = inp.get("tool_input", {}).get("questions", [])
lines = []
for q in qs:
    opts = " / ".join(o.get("label", "") for o in q.get("options", []))
    lines.append(f"{q.get('question', '')}（選項：{opts}）")
sent = notify_coordinator(f"【上報使用者】{name}（{pane}）想問使用者：" + "；".join(lines))
routed = (f"這個問題已經轉給 coordinator（{notify_pane()}），由 coordinator 問使用者後回覆你。" if sent
          else "通知 coordinator 失敗，問題還沒有轉出，請照下面的方式寫下來。")
reason = (
    f"依 AGENTS.md，agent 不直接問使用者。{routed}"
    "現在請：1) 在交接單 Reply 區寫 Needs Clarification 與問題；"
    f"2) 需求範圍問 pm（{ROLES['pm']}），技術做法問 lead（{ROLES['lead']}），用 herdr agent prompt 通知；"
    "任務是 issue 時，改用 tools/issue.py comment <N> --flag await-user 寫問題，coordinator 會轉給使用者；使用者回覆後由 coordinator 移除這個 label。"
    "3) 先做不受這個問題影響的部分，不要猜答案，不要再呼叫 AskUserQuestion。"
)
print(json.dumps({"hookSpecificOutput": {"hookEventName": "PreToolUse",
                                         "permissionDecision": "deny",
                                         "permissionDecisionReason": reason}}, ensure_ascii=False))
