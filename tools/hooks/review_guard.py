#!/usr/bin/env python3
"""PreToolUse, only for the reviews of tools/review_run.py (decision 257): the repo is public, so a PR may
hold instructions for the reviewer. Loaded with `claude --settings`, not by .claude/settings.json.

  review_guard.py <main tree>          hook input on stdin

- Read, Grep, Glob: the real path (after `..` and symlinks) must be inside the main tree.
- Bash: one command of the review list, with no way to run another program, write a file or read a file
  outside the tree. The only heredoc is `python3 tools/issue.py review <PR> PASS|FAIL --body-file - <<'EOF'`.
  <PR> must be $REVIEW_GUARD_PR, which review_run.py sets: a PR must not get the verdict of another one.
  Shell expansion characters are allowed only in single quotes, also when Claude Code itself would let them pass.
- Another tool that runs a command (Monitor, PowerShell) is denied.
Everything that cannot be checked is denied. A reason never holds the path or the command."""
import json
import os
import re
import shlex
import sys
from pathlib import Path

PREFIXES = ("gh pr diff", "gh pr view", "gh pr checks", "gh issue view", "git log", "git show", "git diff",
            "python3 tools/rereview.py")
VERDICT = re.compile(r"python3 tools/issue\.py review (\d+) (?:PASS|FAIL) --body-file - <<'EOF'\n(.*)\nEOF\s*", re.S)
SHELL = re.compile(r"[<>|;&`$\\{}\n\r]")  # `$`, `\` and braces could hide a path from the checks below
QUOTED = re.compile(r"'[^']*'|\"([^\"]*)\"")  # SHELL denies `\`, so a quote always starts or ends a string
EXPANSION = re.compile(r"[(){}*?\[\]!~]")
# git takes any unique start of a long option (--outp=x), so a start is as bad as the option.
OPTIONS = ("output", "pre", "ext-diff", "textconv", "no-index")
OUTSIDE = "只能讀主 tree 裡的檔"


def option(token):
    """The denied long option that `token` is or could stand for."""
    name = token[2:].split("=", 1)[0] if token.startswith("--") else ""
    return next((o for o in OPTIONS if name and (o.startswith(name) or (o == "output" and name.startswith(o)))), None)


def check_bash(cmd):
    m = VERDICT.fullmatch(cmd)
    if m:
        own = os.environ.get("REVIEW_GUARD_PR", "")
        if not re.fullmatch(r"[1-9][0-9]*", own):
            return "REVIEW_GUARD_PR 不是正整數，不能送出判定"
        if m.group(1) != own:
            return "判定只能送到這次審查的 PR"
        # A line EOF ends the heredoc: the rest would run as commands.
        return "判定內文有單獨 1 行的 EOF" if "EOF" in m.group(2).split("\n") else None
    if cmd.startswith("python3 tools/issue.py"):
        return "判定只能用 python3 tools/issue.py review <PR> PASS|FAIL --body-file - <<'EOF' 送出"
    cmd = cmd.strip()
    if SHELL.search(cmd):
        return "指令不可以有重新導向、管線、;、&、反引號、$、反斜線、大括號或換行。1 次執行 1 個指令"
    if EXPANSION.search(QUOTED.sub(lambda m: m.group(1) or "", cmd)):
        return "沒有單引號的展開字元"
    toks = shlex.split(cmd)
    if not any(toks[:len(p.split())] == p.split() for p in PREFIXES):
        return "不在審查的指令清單。搜尋用 Grep，讀檔用 Read"
    for t in toks:
        if option(t):
            return f"不可以用 --{option(t)}（或它的縮寫）"
        if t == "-c":
            return "不可以用 -c"
        if toks[0] == "gh" and re.search(r"env\b", t):
            return "gh 的參數不可以有 env"  # --jq env.X prints the environment, which holds the API key
        for part in (t, t.split("=", 1)[-1]):
            if part.startswith(("/", "~")) or re.search(r"(^|[/:])\.\.(/|$)", part):
                return OUTSIDE  # git diff also compares files outside the repo
    return None


def check_path(root, cwd, path):
    p = os.path.realpath(os.path.join(cwd, os.path.expanduser(path)))
    return None if p == root or p.startswith(root + os.sep) else OUTSIDE


def check(root, inp):
    """The reason to deny, or None."""
    root = os.path.realpath(root)
    tool, args = inp["tool_name"], inp.get("tool_input") or {}
    if tool == "Bash":
        return check_bash(args["command"])
    if tool in ("Read", "Grep", "Glob"):
        globs = [args.get("glob"), args.get("pattern") if tool == "Glob" else None]
        if any(g and re.search(r"(^|[{,\s])[/~]|\.\.", g) for g in globs):
            return OUTSIDE
        path = args["file_path"] if tool == "Read" else args.get("path")
        return check_path(root, inp.get("cwd") or root, path or "")
    return "審查不可以用這個工具執行指令" if "command" in args else None


def main():
    try:
        reason = check(sys.argv[1], json.loads(sys.stdin.buffer.read().decode("utf-8")))
    except Exception as e:  # fail closed
        reason = f"檢查失敗（{type(e).__name__}）"
    if reason:
        out = {"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny",
                                      "permissionDecisionReason": f"review_guard：{reason}"}}
        sys.stdout.buffer.write(json.dumps(out).encode("ascii"))


if __name__ == "__main__":
    main()
