#!/usr/bin/env python3
"""Notification: an agent waits on a permission prompt or a dialog -> tell the coordinator.
Plain idle notifications are ignored (idle roles waiting for work are normal)."""
import sys
import os as _os
sys.path.insert(0, _os.path.dirname(_os.path.realpath(__file__)))
from common import read_input, is_coordinator, who, notify_coordinator

inp = read_input()
if is_coordinator(inp):
    sys.exit(0)
kind = inp.get("notification_type", "")
msg = inp.get("message", "")
if kind == "idle_prompt" or (not kind and "waiting for your input" in msg.lower()):
    sys.exit(0)
if kind in ("auth_success",):
    sys.exit(0)
pane, name = who()
notify_coordinator(f"【卡住】{name}（{pane}）：{msg or kind}", key=f"notify-{pane}")
