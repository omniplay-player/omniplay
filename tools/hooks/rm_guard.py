#!/usr/bin/env python3
"""PreToolUse(Bash): `rm` and `rmdir` with an unguarded variable in an argument makes Claude Code stop at a permission prompt
(TD-HOOK-RM-VAR, lead decision 177). Deny it and give the rewrite: `rm -rf $S/x` -> `rm -rf "${S:?}/x"`.
Fail open: a parse error allows the command. Standard library only (Windows too)."""
import json
import os
import re
import shlex
import sys

HERE = os.path.dirname(os.path.realpath(__file__))
sys.path.insert(0, HERE)  # python -I leaves it out

LIT = "\x02"  # a $ that is text (single quotes, backslash), not an expansion
WRAPPER = {"sudo", "command", "env", "nohup", "time", "exec", "builtin", "nice", "doas"}
WRAPPER_ARG = {"sudo": ("-u", "-g", "-C", "-D", "-h", "-p", "-R", "-r", "-t", "-U"), "env": ("-u", "-C", "-S"),
               "nice": ("-n",), "doas": ("-u", "-C")}
ASSIGN = re.compile(r"^[A-Za-z_]\w*=")
VAR = re.compile(r"\$(?:([A-Za-z_]\w*)|\{([^}]*)\})")


def mask_literal(cmd):
    """Replace each $ in single quotes, or after a backslash outside them, with LIT."""
    out, sq, i = [], False, 0
    while i < len(cmd):
        c = cmd[i]
        if sq:
            sq = c != "'"
            out.append(LIT if c == "$" else c)
        elif c == "\\" and i + 1 < len(cmd):
            out.append(c + (LIT if cmd[i + 1] == "$" else cmd[i + 1]))
            i += 1
        else:
            sq = c == "'"
            out.append(c)
        i += 1
    return "".join(out)


def unsafe(m):
    """True for $VAR and ${VAR...} that is not ${VAR:?...}."""
    return m.group(1) is not None or not re.match(r"[A-Za-z_]\w*:\?", m.group(2))


def rm_args(toks):
    """(prefix tokens, arguments) of `rm` or `rmdir` when the simple command runs it (after assignments and wrappers), else None."""
    i = 0
    while i < len(toks):
        t = toks[i]
        base = t.rsplit("/", 1)[-1]
        if ASSIGN.match(t):
            i += 1
        elif base in WRAPPER:
            i += 1
            while i < len(toks) and toks[i].startswith("-"):
                i += 2 if toks[i] in WRAPPER_ARG.get(base, ()) else 1
        else:
            return (toks[:i + 1], toks[i + 1:]) if base in ("rm", "rmdir") else None
    return None


def fix(tok):
    """The token with every variable as ${VAR:?}, double-quoted."""
    def sub(m):
        if not unsafe(m):
            return m.group(0)
        name = m.group(1) or re.match(r"[A-Za-z_]\w*", m.group(2))
        return "${%s:?}" % (name if isinstance(name, str) else name.group(0) if name else "VAR")
    new = VAR.sub(sub, tok.replace(LIT, "$"))
    return '"%s"' % re.sub(r'(["\\`])', r"\\\1", new)


def find(cmd):
    """The rewritten `rm` command of the first unguarded rm, or None."""
    from display_guard import heredocs, segments, strip_comments
    text, _ = heredocs(cmd)
    lex = shlex.shlex(strip_comments(text), posix=True, punctuation_chars="();<>|&\n`")
    lex.commenters = ""
    lex.whitespace = " \t\r"
    lex.whitespace_split = True
    list(lex)  # ValueError on unbalanced quotes: fail open
    for toks in segments(mask_literal(text)):
        found = rm_args(toks)
        if found is None:
            continue
        prefix, args = found
        if any(unsafe(m) for a in args for m in VAR.finditer(a)):
            parts = [fix(a) if any(unsafe(m) for m in VAR.finditer(a)) else shlex.quote(a.replace(LIT, "$"))
                     for a in args]
            return " ".join([shlex.quote(t.replace(LIT, "$")) for t in prefix] + parts)
    return None


def decide(cmd):
    try:
        new = find(cmd)
    except ValueError:
        print("rm_guard：引號不成對，解析失敗，放行。", file=sys.stderr)
        return None
    if new is None:
        return None
    return ("rm、rmdir 的路徑有沒加 :? 的變數，Claude Code 會停在權限確認；改寫成 `%s`（變數寫成 \"${VAR:?}\"）後再執行。" % new)


def main():
    from common import read_input
    inp = read_input()
    try:
        reason = decide(inp.get("tool_input", {}).get("command", "") or "")
    except Exception as e:  # fail open
        print(f"rm_guard：解析失敗，放行（{type(e).__name__}）。", file=sys.stderr)
        return
    if reason:
        print(json.dumps({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny",
                                                 "permissionDecisionReason": reason}}, ensure_ascii=False))


if __name__ == "__main__":
    main()
