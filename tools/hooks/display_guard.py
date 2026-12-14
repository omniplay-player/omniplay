#!/usr/bin/env python3
"""PreToolUse(Bash): GUI tests must not open windows on the user's desktop, and Netflix playback
needs the lead-granted lease (REQ-CLI-043, 057).

Player names: omniplay, omniplay-rc and the compatibility shells nfview, nfview-rc, nfplay, nfplay-rc
(also the v0.3.x nfview / nfplay binaries). `classify` sorts one player invocation:
  - lease (and window): no arguments, options only, or `browse`, without `--fake` (the account's
    catalog); `play <url|id>` without `--fake` unless the target is an http(s) URL with no
    "netflix.com" in it (public test content, other services: no Netflix license); `xargs ... play`.
  - window only (tools/headless.sh of the main tree needed): `--fake`, `play --fake`,
    test-video, test-play, test-audio, test-subs-render.
  - nothing: help, login, catalog and the other commands.
A player run after `tools/nflease.py run` in the same simple command needs no lease.
Fallback (`old_rules`): main's regex rules before this change, with the new names, also apply; the
stricter result wins, so the parser is never wider than main was. mpv and desktop
captures (spectacle, grim, import -window root) also need tools/headless.sh.
Tests: python3 -I -B tools/hooks/test_display_guard.py"""
import json
import os
import re
import shlex
import sys

NAME = re.compile(r"(omniplay|nfview|nfplay)(-rc)?")
GUI_TESTS = {"test-video", "test-play", "test-audio", "test-subs-render"}
OTHER_GUI = re.compile(r"^(\S*/)?mpv\b|\bspectacle\b|^grim\b|import\s+-window\s+root")
# First words of commands that only read, copy or inspect a player file (never run it).
NO_EXEC = {"rg", "grep", "git", "cat", "sed", "less", "head", "tail", "echo", "printf", "ls", "wc", "awk", "jq",
           "fd", "find", "pgrep", "pkill", "kill", "file", "stat", "readlink", "realpath", "cp", "mv", "rm", "ln",
           "chmod", "install", "strip", "ldd", "which", "sha256sum", "md5sum", "tar", "diff", "cmp", "du", "touch",
           "mkdir", "gh", "basename", "dirname", "test", "[", "nm", "objdump", "strings", "size", "xxd", "od",
           "cd", "pushd", "killall", "rsync", "scp", "type", "export", "coredumpctl", "journalctl", "xdotool",
           "for", "case", "select"}
ASSIGN = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*=")  # VAR=value: sets a variable, runs nothing
SEP = re.compile(r"^[();|&\n`]+$")
REDIR = re.compile(r"^(&?[<>]+&?|[<>]&)$")
# <<EOF ... EOF: the body is text (group 1 is the line with the operator), unless a shell runs it.
HEREDOC = re.compile(r"(^[^\n]*<<-?\s*['\"]?(\w+)['\"]?[^\n]*\n)(.*?)^\s*\2\s*$", re.S | re.M)
# Words that may come before the player at the start of a script line (wrappers, options, values).
WRAPPER = re.compile(r"^(-.+|\d+[smh]|\$.+|[A-Z_][A-Z0-9_]*|env|timeout|nice|setsid|stdbuf|nohup|exec|time|strace|headless\.sh|lowload\.sh"
                     r"|nflease\.py|run|python3?)$")
SHELL_IN = re.compile(r"(^|[\s/;&|(])(ba|z|da)?sh\b[^<\n]*<<")


def heredocs(cmd):
    """(command text without heredoc bodies, [(body, quoted)]). A body that a shell reads stays in the text.
    quoted (<<'EOF'): the body is literal; else `...` and $(...) in it run while the heredoc is read."""
    bodies = []

    def cut(m):
        if SHELL_IN.search(m.group(1)):
            return m.group(0)
        bodies.append((m.group(3), re.search(r"<<-?\s*['\"]", m.group(1)) is not None))
        return m.group(1)
    return HEREDOC.sub(cut, cmd), bodies


def strip_comments(text):
    """Remove bash comments: a # outside quotes at the start of a word, up to the end of the line.
    A # inside a word (https://x#.netflix.com) is not a comment."""
    out, i, n, sq, dq = [], 0, len(text), False, False
    while i < n:
        c = text[i]
        if sq:
            sq = c != "'"
        elif c == "\\":
            out.append(text[i:i + 2])
            i += 2
            continue
        elif c == "'" and not dq:
            sq = True
        elif c == '"':
            dq = not dq
        elif c == "#" and not dq and (i == 0 or text[i - 1] in " \t\n;&|()"):
            j = text.find("\n", i)
            i = n if j < 0 else j
            continue
        out.append(c)
        i += 1
    return "".join(out)


def segments(cmd):
    """Simple commands of a shell command line as token lists (quotes removed).
    Splits at ; & | ( ) and newlines; drops redirections (operator, target, fd number)."""
    cmd = re.sub(r"(?<![^\s;&|(])\d+(?=[<>])", "", cmd)  # fd number of a redirection (2>&1)
    cmd = strip_comments(cmd)
    try:
        lex = shlex.shlex(cmd, posix=True, punctuation_chars="();<>|&\n`")
        lex.commenters = ""  # bash: # starts a comment only at the start of a word (strip_comments)
        lex.whitespace = " \t\r"
        lex.whitespace_split = True
        toks = list(lex)
    except ValueError:  # unbalanced quotes (e.g. a heredoc body): plain split
        return [s.split() for s in re.split(r"[;&|\n()`]+", cmd) if s.strip()]
    out, cur, skip = [], [], False
    for t in toks:
        if skip:
            skip = False
        elif SEP.match(t) and not REDIR.match(t):
            if cur:
                out.append(cur)
            cur = []
        elif REDIR.match(t):
            skip = True
        else:
            cur.append(t)
    if cur:
        out.append(cur)
    return out


def first_word(toks):
    for t in toks:
        if not ASSIGN.match(t):
            return t.rsplit("/", 1)[-1]
    return ""


def no_exec(toks):
    """True when the simple command only reads or inspects files: first word in NO_EXEC (find without
    -exec/-execdir/-ok/-okdir), or `command -v` / `command -V`."""
    first = first_word(toks)
    if first == "find":
        return not any(t in ("-exec", "-execdir", "-ok", "-okdir") for t in toks)
    if first == "command":
        rest = toks[[t.rsplit("/", 1)[-1] for t in toks].index("command") + 1:]
        return bool(rest) and rest[0] in ("-v", "-V")
    return first in NO_EXEC


def invocation(toks, strict=False):
    """(player name, its arguments, its index) of the first player run in one simple command, or None.
    strict (a heredoc body, maybe a script, maybe text): only words of WRAPPER before the player."""
    if no_exec(toks):
        return None
    for i, t in enumerate(toks):
        if strict and ("<" in t or ">" in t or not (
                ASSIGN.match(t) or NAME.fullmatch(t.rsplit("/", 1)[-1]) or WRAPPER.match(t.rsplit("/", 1)[-1])
                or (t.isdigit() and i and toks[i - 1] in ("timeout", "-n")))):
            return None
        if (ASSIGN.match(t) or not NAME.fullmatch(t.rsplit("/", 1)[-1])
                or (i and toks[i - 1] in ("-R", "--repo"))):
            continue
        if any(x.rsplit("/", 1)[-1] == "cargo" for x in toks[:i]):  # only cargo run --bin X [-- args] runs it (not build, test, -p omniplay)
            if not (i and toks[i - 1] == "--bin" and "run" in toks[:i]):
                continue
            rest = toks[i + 1:]
            return t, rest[rest.index("--") + 1:] if "--" in rest else [], i
        if i and toks[i - 1] == "--bin":  # a script option value (tools/regress.sh --bin X), not a run
            continue
        return t, toks[i + 1:], i
    return None


def other_netflix_free(target):
    """True only for an http(s) URL with no "netflix.com" anywhere in it (any case): no Netflix
    license request. Conservative on purpose: play.rs parse_target reads the host loosely
    (https://x#.netflix.com/watch/1 is a Netflix id there)."""
    t = target.lower()
    return re.match(r"https?://", t) is not None and "netflix.com" not in t


def options(args, known):
    """(non-option words, ok) of args; ok is False for an option outside `known` (the player then
    stops with a usage error before any window or request). `known`: option -> takes a value."""
    words, it = [], iter(args)
    for a in it:
        if not a.startswith("-"):
            words.append(a)
        elif a not in known:
            return words, False
        elif known[a]:
            next(it, None)
    return words, True


BROWSE_OPTS = {"--fake": True, "--fake-delay-ms": True, "--fake-fail": True, "--cache-dir": True, "--sub-bg-opacity": True}
PLAY_OPTS = {"--fake": False, "--sub-bg-opacity": True}


def classify(args, xargs=False):
    """(window, lease) for the arguments of a player run. xargs: more arguments come from stdin."""
    if not args:
        return True, True
    c, rest = args[0], args[1:]
    if c in ("help", "--help", "-h"):
        return False, False
    if c.startswith("-") or c == "browse":  # the browse window; options only = browse
        words, ok = options(args if c.startswith("-") else rest, BROWSE_OPTS)
        if not ok or words:
            return False, False
        return True, "--fake" not in args
    if c == "play":
        targets, ok = options(rest, PLAY_OPTS)
        if "--fake" in rest:
            return True, False
        if xargs and ok and not targets:  # xargs adds the target
            return True, True
        if not ok or not targets or targets[0].startswith("<"):  # usage error or a <placeholder>
            return False, False
        return True, not other_netflix_free(targets[0])
    return c in GUI_TESTS, False


def under_lease(toks):
    return any(t.endswith("nflease.py") and toks[i + 1:i + 2] == ["run"] for i, t in enumerate(toks))


def substitutions(text):
    """[(inner command, text before it)] for each $(...), <(...), >(...) and `...` outside single quotes,
    also inside double quotes (bash runs $(...) and `...` there too). A backslash escapes the next character."""
    out, i, n, sq, dq = [], 0, len(text), False, False
    while i < n:
        c = text[i]
        if sq:
            sq = c != "'"
        elif c == "\\":
            i += 1
        elif c == "'" and not dq:
            sq = True
        elif c == '"':
            dq = not dq
        elif c == "`":
            j = text.find("`", i + 1)
            j = n if j < 0 else j
            out.append((text[i + 1:j], text[:i]))
            i = j
        elif text.startswith(("$(", "<(", ">("), i) and not text.startswith("$((", i):
            depth, j = 1, i + 2
            while j < n and depth:
                depth += {"(": 1, ")": -1}.get(text[j], 0)
                j += 1
            out.append((text[i + 2:j - 1], text[:i]))
            i = j - 1
        i += 1
    return out


def lease_before(prefix):
    """True when the simple command that holds a substitution runs it after `nflease.py run`."""
    seg = re.split(r"[;&|\n]", prefix)[-1]
    return re.search(r"nflease\.py\s+run\b", seg) is not None


# Fallback: the rules of main before TD-ONEBIN-TOOLS (regex on the raw text), with the new names.
# A hit makes the result stricter, so a gap in the parser above is never wider than main was.
OLD_READONLY = {"rg", "grep", "git", "cat", "sed", "less", "head", "tail", "echo", "printf", "ls", "wc", "awk", "jq",
                "fd", "find", "pgrep", "pkill", "kill"}
OLD_GUI = re.compile(r"\b(omniplay|nfview)(-rc)?\b.*\b(test-video|test-play|test-audio|test-subs-render|play)\b"
                     r"|\bnfplay\b.*\b(play|test-play)\b|^(\S*/)?mpv\b|\bspectacle\b|^grim\b|import\s+-window\s+root")
OLD_LEASE = re.compile(r"\bnfplay(-rc)?\b\S*\s+(.*\s)?play\b|--bin\s+nfplay\b.*\splay\b")


def old_rules(cmd):
    """(window, lease) of main's regex rules."""
    segs = [x.strip().lstrip("(").strip() for x in re.split(r"[;&|\n]+", cmd)]
    segs = [x for x in segs if x and x.split()[0] not in OLD_READONLY]
    window = any(OLD_GUI.search(x) for x in segs)
    lease = any(OLD_LEASE.search(x) for x in segs) and "tools/nflease.py run" not in cmd
    return window, lease


def scan(cmd, depth=0):
    """(window, lease) needed by a whole command line. `sh -c '<cmd>'`, `eval ...`, $(...) and `...`
    are scanned too."""
    window = lease = False
    text, bodies = heredocs(cmd)
    if depth < 3:
        for inner, prefix in substitutions(text) + [x for b, quoted in bodies if not quoted for x in substitutions(b)]:
            w, l = scan(inner, depth + 1)
            window, lease = window or w, lease or (l and not lease_before(prefix))
    lines = [p.strip().lstrip("(").split() for b, quoted in bodies
             for p in re.split(r"[;&|\n]+" if quoted else r"[;&|\n`]+|\$\(", b)]
    for toks, strict in [(t, False) for t in segments(text)] + [(t, True) for t in lines if t]:
        for i, t in enumerate(toks):
            if depth < 3 and i and toks[i - 1] == "-c" and " " in t:
                w, l = scan(t, depth + 1)
                window, lease = window or w, lease or (l and not under_lease(toks[:i]))
        if depth < 3 and not strict and "eval" in toks and not no_exec(toks):
            i = toks.index("eval")
            w, l = scan(" ".join(toks[i + 1:]), depth + 1)
            window, lease = window or w, lease or (l and not under_lease(toks[:i]))
        if not strict and not no_exec(toks) and OTHER_GUI.search(" ".join(toks)):
            window = True
        inv = invocation(toks, strict)
        if inv:
            before = toks[:inv[2]]
            w, l = classify(inv[1], xargs=any(x.rsplit("/", 1)[-1] == "xargs" for x in before))
            window = window or w
            lease = lease or (l and not under_lease(before))
    return window, lease


def decide(cmd, cwd, root):
    """None (allow) or (kind, reason) with kind "lease" or "display". The stricter of the parser
    (`scan`) and main's old regex rules (`old_rules`)."""
    window, lease = scan(cmd)
    ow, ol = old_rules(cmd)
    window, lease = window or ow, lease or ol
    if lease:
        return "lease", (
            "使用者要求：Netflix license 只由 lead 發放，同一時間只能 1 個。播放或開啟帳號的瀏覽頁要先向 lead 申請租約"
            "（herdr agent prompt w1A:p8 \"NETFLIX 申請 <TaskID>\"），收到核准後用 "
            f"{root}/tools/nflease.py run -- {root}/tools/headless.sh omniplay play <id> 執行；播完執行 {root}/tools/nflease.py return。"
            "只有 lead 能執行 nflease.py grant／revoke。公開測試內容用 --fake 或 test-*，不需要租約。")
    ok = root + "/tools/headless.sh" in cmd or (os.path.realpath(cwd or "") == root and "tools/headless.sh" in cmd)
    if not window or ok:
        return None
    return "display", (
        f"使用者要求（一律用主 tree 的 headless.sh，worktree 裡的舊版會把聲音送到喇叭）：測試視窗不可開在使用者桌面，測試聲音不可從喇叭播出。改用 {root}/tools/headless.sh <指令>，"
        f"例如 {root}/tools/headless.sh ./target/release/omniplay test-play 20。"
        "它在私有的無頭 KWin 顯示上跑，仍用 GPU；聲音送到不出聲的 nfnull。不要截桌面的圖。")


def main():
    sys.path.insert(0, os.path.dirname(os.path.realpath(__file__)))
    from common import read_input, is_coordinator
    inp = read_input()
    if is_coordinator(inp):
        return
    root = os.path.dirname(os.path.dirname(os.path.dirname(os.path.realpath(__file__))))
    d = decide(inp.get("tool_input", {}).get("command", ""), inp.get("cwd", ""), root)
    if d:
        print(json.dumps({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny",
                                                 "permissionDecisionReason": d[1]}}, ensure_ascii=False))


if __name__ == "__main__":
    main()
