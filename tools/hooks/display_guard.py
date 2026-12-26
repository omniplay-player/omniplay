#!/usr/bin/env python3
"""PreToolUse(Bash): GUI tests must not open windows on the user's desktop, and Netflix playback
needs the lead-granted lease (REQ-CLI-043, 057).

Player names: omniplay, omniplay-rc and the compatibility shells nfview, nfview-rc, nfplay, nfplay-rc
(also the v0.3.x nfview / nfplay binaries). `classify` sorts one player invocation:
  - lease (and window): no arguments, options only, or `browse`, without `--fake` (the account's
    catalog); `play <url|id>` without `--fake` unless the target is an http(s) URL whose host (as
    play.rs parse_target reads it) is sure and is no netflix.com, disneyplus.com or tv.apple.com host
    (public test content: no license); `xargs ... play`. The lease is per service (M4, `target_services`): a
    Netflix target the Netflix lease, a Disney+ target the Disney+ lease
    (`nflease.py run --service disney`), an Apple TV URL the Apple TV lease; a target of unknown service (a variable, `xargs ... play`, an
    unclear URL) is refused under every lease (DEF-HOOK-SVC).
  - window only (tools/headless.sh of the main tree needed): `--fake`, `play --fake`,
    test-video, test-play, test-audio, test-subs-render, test-hls.
  - nothing: help, login, catalog and the other commands.
A player run after `tools/nflease.py run [--service S]` in the same simple command needs no lease
of that service (no --service: netflix).
Fallback (`old_rules`): main's regex rules before this change, with the new names, also apply; the
stricter result wins, so the parser is never wider than main was. mpv and desktop
captures (spectacle, grim, import -window root) also need tools/headless.sh.
Windows (DEF-WIN-HOOKS, `WINDOWS`): the lease rules are the same, also for `omniplay.exe` in any
case and with `\\` or `/`. There is no headless display: a command that opens a window (also
`mfprobe`) runs only when the user has been idle for IDLE_SECS. `mfprobe --netflix` without
`--fake` asks for a license: it also needs the Netflix lease (REQ-XPL-033). PowerShell commands go
to `ps_scan`, which refuses what it cannot read for sure.
`nflease.py receive` / `withdraw` are refused on Windows (TD-NFLEASE-WIN): only lead's machine sends
them, over ssh. The lease message there asks for a lease on the issue (home cannot prompt lead's pane).
A browser started on a profile of tools/cred_browser.py is refused (`cred_browser`, lead decision 261; Linux).
A CR (`\r\n` or alone) is a line break before any parsing (TD-HOOKS-PS-EDGE): PowerShell ends a statement there.
Tests: python3 -I -B tools/hooks/test_display_guard.py"""
import json
import os
import re
import shlex
import sys
import urllib.parse
from pathlib import Path

WINDOWS = sys.platform == "win32"
IDLE_SECS = 300
NAME = re.compile(r"(omniplay|nfview|nfplay)(-rc)?")
GUI_TESTS = {"test-video", "test-play", "test-audio", "test-subs-render", "test-hls"}
WIN_GUI = {"mfprobe"}  # also opens a window; checked on Windows only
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

ROLES = json.loads((Path(__file__).resolve().parent / "roles.json").read_text(encoding="utf-8"))  # panes: only in roles.json
sys.path.insert(0, str(Path(__file__).resolve().parent))  # python -I leaves it out
from notify_roles import override

NOTIFY = override(ROLES)  # only for the pane named in a deny message; no decision reads it


# The delimiter word after << or <<- (quotes and backslashes included).
DELIMITER = re.compile(r"""-?[ \t]*((?:\\.|'[^'\n]*'|"[^"\n]*"|[^\s;&|<>()'"\\`])+)""")


def operators_only(cmd):
    """cmd (same length) with `_` in place of every `<<` that bash does not read as the heredoc operator
    (TD-HOOK-GUARD-HERESTR): a here-string `<<<`, in quotes, in a comment, after a backslash, a shift in
    `((...))`. `"$(cat <<EOF ...)"` is an operator. Heredoc bodies stay as they are, their quotes not read."""
    out, pending, i, n = list(cmd), [], 0, len(cmd)
    stack = [["", 0]]  # [what closes this level, open parentheses]: "" top, ")", "`", '"', "'", "$'", "))"
    while i < n:
        top = stack[-1]
        close, c, two = top[0], cmd[i], cmd[i:i + 2]
        code = close in ("", ")", "`")
        if c == "\\" and close != "'":
            if two == "\\<" and cmd.startswith("<<", i + 1):
                out[i + 1] = "_"
            i += 2
            continue
        if close in ("'", "$'"):
            if c == "'":
                stack.pop()
        elif c == "`":
            stack.pop() if close == "`" else stack.append(["`", 0])
        elif cmd.startswith("$((", i) or (code and two == "((" and (not i or cmd[i - 1] in COMMENT_AFTER)):
            stack.append(["))", 0])
            i += 3 if c == "$" else 2
            continue
        elif two == "$(":
            stack.append([")", 0])
            i += 2
            continue
        elif close == '"':
            if c == '"':
                stack.pop()
        elif two == "$'":
            stack.append(["$'", 0])
            i += 2
            continue
        elif c in "'\"":
            stack.append([c, 0])
        elif c == "(":
            top[1] += 1
        elif c == ")":
            if top[1]:
                top[1] -= 1
            elif close == ")" or (close == "))" and two == "))"):
                stack.pop()
                i += len(close)
                continue
        elif code and c == "#" and (not i or cmd[i - 1] in COMMENT_AFTER):
            j = cmd.find("\n", i)
            j = n if j < 0 else j
            out[i:j] = cmd[i:j].replace("<", "_")
            i = j
            continue
        elif code and cmd.startswith("<<<", i):
            out[i:i + 3] = "___"
            i += 3
            continue
        elif code and two == "<<":
            m = DELIMITER.match(cmd, i + 2)
            if m:
                pending.append((re.sub(r"""['"\\]""", "", m[1]), cmd[i + 2] == "-"))
                i = m.end()
                continue
            i += 2
            continue
        elif code and c == "\n" and pending:
            i += 1
            for word, tabs in pending:
                while i < n:
                    j = cmd.find("\n", i)
                    j = n if j < 0 else j
                    line, i = cmd[i:j], j + 1
                    if (line.lstrip("\t") if tabs else line) == word:
                        break
            pending = []
            continue
        if two == "<<":  # in quotes or in arithmetic
            out[i:i + 2] = "__"
            i += 2
            continue
        i += 1
    return "".join(out)


def heredoc_sub(cut, cmd, real):
    """HEREDOC.sub(cut, cmd). real: only a `<<` operator starts a heredoc (`operators_only`); `cut` then
    gets the match in the masked text, and its groups are read from cmd by position."""
    masked = operators_only(cmd) if real else cmd
    out, pos = [], 0
    for m in HEREDOC.finditer(masked):
        out += [cmd[pos:m.start()], cut(lambda g: cmd[m.start(g):m.end(g)])]
        pos = m.end()
    return "".join(out) + cmd[pos:]


def heredocs(cmd, real=False):
    """(command text without heredoc bodies, [(body, quoted)]). A body that a shell reads stays in the text.
    quoted (<<'EOF'): the body is literal; else `...` and $(...) in it run while the heredoc is read."""
    bodies = []

    def cut(group):
        if SHELL_IN.search(group(1)):
            return group(0)
        bodies.append((group(3), re.search(r"<<-?\s*['\"]", group(1)) is not None))
        return group(1)
    return heredoc_sub(cut, cmd, real), bodies


def readings(cmd):
    """The ways to cut the heredocs of cmd: as before TD-HOOK-GUARD-HERESTR, and with real operators only when
    that differs. Callers take the stricter result of both, so `operators_only` can only add refusals."""
    old, real = heredocs(cmd), heredocs(cmd, True)
    return [old] if old == real else [old, real]


# Shapes whose stdin text no program runs (TD-HOOK-GUARD-FOLLOWUP, lead decision 165). An allow list: the
# whole command must match one; every other command is scanned as if this list did not exist. Do not widen
# a piece to take in one more command without reading what bash / PowerShell do with every string it matches.
#   Bash: [cd DIR && ] SINK <<'EOF' [2>&1] [| head -N | tail -N]  \n  body  \n  EOF   (nothing else)
#   SINK: cat | gh issue|pr comment|create|edit|review ... --body-file - |
#         [PYTHONUTF8=1] python [-I -B -u -X utf8] .../tools/issue.py open|comment|pr|review ... --body-file -
# A quoted word holds no newline; in "..." also no $, backtick or backslash. A bare word: _BARE only.
_BARE = r"[A-Za-z0-9_./:=,@+~-]+"
# One bare character per repeat: `(?:x+|...)+` backtracks without end on a line that does not match.
_WORD = rf"""(?:{_BARE[:-1]}|'[^'\n]*'|"[^"$`\\\n]*")+"""
_ARGS = rf"(?:[ \t]+{_WORD})*?"
_BODY_FILE = r"[ \t]+--body-file(?:[ \t]+|=)-"
_GH = (rf"gh(?:[ \t]+-R[ \t]+{_BARE})?[ \t]+(?:issue|pr)[ \t]+(?:comment|create|edit|review)"
       rf"{_ARGS}{_BODY_FILE}{_ARGS}")
_ISSUE_PY = (r"(?:PYTHONUTF8=1[ \t]+)?(?:python3?|py)(?:[ \t]+(?:-I|-B|-u|-X[ \t]*utf8))*"
             r"""[ \t]+(?P<q>["']?)(?:[A-Za-z0-9_.:~/-]*/)?tools/issue\.py(?P=q)"""
             rf"[ \t]+(?:open|comment|pr|review){_ARGS}{_BODY_FILE}{_ARGS}")
INERT_LINE = re.compile(
    rf"(?:cd[ \t]+{_WORD}[ \t]*&&[ \t]*)?(?:cat|{_GH}|{_ISSUE_PY})"
    r"""[ \t]*<<[ \t]*(?P<quote>['"]?)(?P<end>EOF|EOT|END|BODY|MD)(?P=quote)"""
    r"(?:[ \t]+2>&1)?(?:[ \t]*\|[ \t]*(?:head|tail)(?:[ \t]+-n)?[ \t]+-?\d+)?[ \t]*")
# PowerShell: @'  body  '@ | SINK [2>&1], nothing else. SINK: gh or tools\issue.py as above, `--body-file -`.
_PS_WORD = r"""(?:[A-Za-z0-9_./\\:~-]+|'[^'\n]*'|"[^"$`\n]*")"""
_PS_ARGS = rf"(?:[ \t]+{_PS_WORD})*?"
_PS_BODY_FILE = r"[ \t]+--body-file[ \t]+-"
PS_INERT = re.compile(
    r"\s*@'\n(?:(?!'@)[^\n]*\n)*'@[ \t]*\|[ \t]*"
    rf"(?:gh(?:[ \t]+-R[ \t]+{_PS_WORD})?[ \t]+(?:issue|pr)[ \t]+(?:comment|create|edit|review)"
    r"|(?:python3?|py)(?:[ \t]+(?:-I|-B|-u|-X[ \t]+utf8))*[ \t]+(?:[A-Za-z0-9_.:~\\/-]*[\\/])?tools[\\/]issue\.py"
    r"[ \t]+(?:open|comment|pr|review))"
    rf"{_PS_ARGS}{_PS_BODY_FILE}{_PS_ARGS}(?:[ \t]+2>&1)?\s*")


def inert_bodies(cmd):
    """True when cmd is exactly one INERT_LINE, its heredoc body and the end line, as bash reads them: the body
    ends at the first line equal to the delimiter, and only empty lines follow. With an unquoted delimiter the
    body also has no $, backtick or backslash (bash runs substitutions there and joins lines)."""
    first, _, rest = cmd.partition("\n")
    m = INERT_LINE.fullmatch(first)
    lines = rest.split("\n")
    if not m or m["end"] not in lines:
        return False
    i = lines.index(m["end"])
    return not any(lines[i + 1:]) and (bool(m["quote"]) or not re.search(r"[$`\\]", "\n".join(lines[:i])))


# A # after one of these (or at the start) starts a comment. Not after ( or ): `$((1))#x`, `$(a)#x`,
# `@(#x)` are one word in bash, the # is no comment. Missing a comment only makes the hook stricter.
COMMENT_AFTER = " \t\n;&|"


def strip_comments(text):
    """Remove bash comments: a # outside quotes at the start of a word, up to the end of the line.
    A # inside a word (https://x#.netflix.com) is not a comment (COMMENT_AFTER). Also removes a line continuation
    (backslash, newline) outside single quotes, as bash does: `omniplay \\<newline>play` is `omniplay play`."""
    out, i, n, sq, dq = [], 0, len(text), False, False
    while i < n:
        c = text[i]
        if sq:
            sq = c != "'"
        elif c == "\\":
            if text[i + 1:i + 2] != "\n":
                out.append(text[i:i + 2])
            i += 2
            continue
        elif c == "'" and not dq:
            sq = True
        elif c == '"':
            dq = not dq
        elif c == "#" and not dq and (i == 0 or text[i - 1] in COMMENT_AFTER):
            j = text.find("\n", i)
            i = n if j < 0 else j
            continue
        out.append(c)
        i += 1
    return "".join(out)


def segments(cmd):
    """Simple commands of a shell command line as token lists (quotes removed).
    Splits at ; & | ( ) and newlines; drops redirections (operator, target, fd number). A heredoc or
    here-string (<<, <<-, <<<) leaves the word STDIN in its place: text on stdin (DEF-HOOK-BACKTICK)."""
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
            if t.startswith("<<"):
                cur.append(STDIN)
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


GH_RUNS = {"alias", "extension", "extensions", "ext"}


def gh_runs(toks):
    """True for `gh alias ...` / `gh extension ...`: they store or run a command (TD-HOOK-GUARD-FOLLOWUP)."""
    names = [t.rsplit("/", 1)[-1].lower().removesuffix(".exe") for t in toks]
    if "gh" not in names:
        return False
    rest = list(toks[names.index("gh") + 1:])
    while rest and rest[0].startswith("-"):
        if rest.pop(0) in ("-R", "--repo") and rest:
            rest.pop(0)
    return bool(rest) and rest[0] in GH_RUNS


def no_exec(toks):
    """True when the simple command only reads or inspects files: first word in NO_EXEC (find without
    -exec/-execdir/-ok/-okdir), or `command -v` / `command -V`."""
    first = first_word(toks)
    if first == "find":
        return not any(t in ("-exec", "-execdir", "-ok", "-okdir") for t in toks)
    if first == "command":
        rest = toks[[t.rsplit("/", 1)[-1] for t in toks].index("command") + 1:]
        return bool(rest) and rest[0] in ("-v", "-V")
    return first in NO_EXEC and not (first == "gh" and gh_runs(toks))


def invocation(toks, strict=False):
    """(player name, its arguments, its index) of the first player run in one simple command, or None.
    strict (a heredoc body, maybe a script, maybe text): only words of WRAPPER before the player."""
    if no_exec(toks):
        return None
    for i, t in enumerate(toks):
        if strict and ("<" in t or ">" in t or not (
                ASSIGN.match(t) or NAME.fullmatch(t.rsplit("/", 1)[-1]) or WRAPPER.match(t.rsplit("/", 1)[-1])
                or MARK in t  # a substitution, as a $word: maybe a wrapper or nothing (DEF-HOOK-BACKTICK)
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


UUID = r"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}"
SERVICES = ("netflix", "disney", "appletv")
ANY = "any"  # service unknown: refused under any lease (DEF-HOOK-SVC, lead decision 2 revised)
# DEF-HOOK-BACKTICK: `scan` puts MARK in place of each `...`, $(...), <(...), >(...) (its words are known only
# when it runs); `segments` puts the word STDIN in place of a heredoc or here-string. No shell text has them.
MARK = "\x00"
STDIN = "\x01"
SERVICE_DOMAIN = {"netflix": "netflix.com", "disney": "disneyplus.com", "appletv": "tv.apple.com"}


def url_clean(arg):
    """play.rs url_clean: no leading and trailing C0 control characters and spaces, no tab, CR, LF."""
    return re.sub(r"[\t\n\r]", "", arg.strip("".join(map(chr, range(33)))))


def has_scheme(arg):
    """play.rs scheme_len: the text before the first `://` is a scheme (a letter, then letters,
    digits, `+`, `-`, `.`)."""
    i = arg.find("://")
    return i > 0 and re.fullmatch(r"[A-Za-z][A-Za-z0-9+.-]*", arg[:i]) is not None


def url_host(arg):
    """Host of an http(s) URL as the `url` crate reads it in play.rs parse_target (no `<scheme>://`
    at the start: `https://` is put in front), percent-decoded, lowercase, without a trailing dot;
    or None when it is not sure: other scheme, a bad %, a byte outside [a-z0-9._-] (non-ASCII: no
    IDNA mapping here; shell words like $X, `{a,b}`), an IP address (also WHATWG IPv4 forms: last
    label a number), an empty host."""
    if not has_scheme(arg):
        arg = "https://" + arg
    try:
        u = urllib.parse.urlsplit(arg.replace("\\", "/"))  # WHATWG: \ is / in http(s) URLs
        if u.scheme not in ("http", "https") or u.netloc.startswith("["):
            return None
        host = u.netloc.rpartition("@")[2].partition(":")[0]  # userinfo up to the last @, then :port
        host = urllib.parse.unquote(host, errors="strict").lower().rstrip(".")
    except (ValueError, UnicodeDecodeError):
        return None
    if "%" in urllib.parse.unquote(u.netloc) or not re.fullmatch(r"[a-z0-9._-]+", host):
        return None
    if re.fullmatch(r"\d+|0x[0-9a-f]*", host.rsplit(".", 1)[-1]):
        return None
    return host


def target_services(target):
    """Services whose lease a `play <target>` needs (M4, REQ-MSV-030; DEF-HOOK-SVC). The lease is the
    default; the rules follow play.rs `parse_target`, `url_clean` and disney_play.rs `parse_id`
    (change them together). On the argument after url_clean:
      - a number: netflix. `entity-<UUID>` or a bare UUID: disney.
      - a sure host (`url_host`, also without a scheme: `https://` in front, as parse_target):
        netflix.com or a subdomain: netflix; disneyplus.com or a subdomain: disney;
        tv.apple.com or a subdomain: appletv; any other host: none (no license of these 3) only with `http(s)://` written in the argument, else ANY.
      - anything else (other scheme, bad %, non-ASCII host, IP, empty host, $ID, $(...), ...): ANY.
      - a MARK anywhere in it (a substitution, also in the middle of a URL): ANY.
    Stricter, as in M4: "netflix.com" / "disneyplus.com" / "tv.apple.com" anywhere in it also asks for that lease.
    ANY is refused under every lease (`uncovered`)."""
    t = url_clean(target)
    low = t.lower()
    if MARK in target:
        need = {ANY}
    elif re.fullmatch(r"\d+", t):
        need = {"netflix"}
    elif re.fullmatch(rf"(entity-)?{UUID}", low):
        need = {"disney"}
    else:
        host = url_host(t)
        need = {s for s, d in SERVICE_DOMAIN.items() if host and (host == d or host.endswith("." + d))}
        if host is None or not (need or has_scheme(t)):
            need.add(ANY)
    return need | {s for s, d in SERVICE_DOMAIN.items() if d in low}


def uncovered(need, held):
    """Leases of `need` that the leases `held` (`nflease.py run --service S`) do not cover. Only a
    real service counts (`--service any` is no lease); ANY is never covered."""
    return need - (held & set(SERVICES))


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


NETFLIX = frozenset({"netflix"})
NONE = frozenset()


def classify(args, xargs=False):
    """(window, services whose lease is needed) for the arguments of a player run.
    xargs: more arguments come from stdin.
    DEF-HOOK-BACKTICK (lead): a substitution (MARK) in the arguments of `play`, or a heredoc or
    here-string on its stdin: ANY. A substitution or a $variable as the command: ANY. One in the
    browse arguments: the browse lease (it may give no words, or options)."""
    stdin = STDIN in args
    args = [a for a in args if a != STDIN]
    dyn = any(MARK in a for a in args)
    if not args:
        return True, NETFLIX
    c, rest = args[0], args[1:]
    if MARK in c or "$" in c:  # the command itself is known only when it runs
        return True, NONE if "--fake" in args else frozenset({ANY})
    if c in ("help", "--help", "-h"):
        return False, NONE
    if c.startswith("-") or c == "browse":  # the browse window; options only = browse
        if any(MARK in a or "$" in a for a in args):
            return True, NONE if "--fake" in args else NETFLIX
        words, ok = options(args if c.startswith("-") else rest, BROWSE_OPTS)
        if not ok or words:
            return False, NONE
        return True, NONE if "--fake" in args else NETFLIX
    if c == "play":
        targets, ok = options(rest, PLAY_OPTS)
        if "--fake" in rest:
            return True, NONE
        if dyn or stdin:
            return True, frozenset({ANY})
        if xargs and ok and not targets:  # xargs adds the target from stdin: the hook cannot see it
            return True, frozenset({ANY})
        if not ok or not targets or targets[0].startswith("<"):  # usage error or a <placeholder>
            return False, NONE
        return True, frozenset(target_services(targets[0]))
    if WINDOWS and c == "mfprobe" and "--fake" not in rest and (
            xargs or "--netflix" in rest or any(MARK in a or "$" in a for a in rest)):  # a word may be --netflix
        return True, NETFLIX
    return c in GUI_TESTS or (WINDOWS and c in WIN_GUI), NONE


def lease_service(words):
    """Service of the words after `nflease.py run`: `--service S` before `--`, else netflix."""
    end = words.index("--") if "--" in words else len(words)
    i = words.index("--service") if "--service" in words[:end] else -1
    return words[i + 1] if 0 <= i < end - 1 else "netflix"


def under_lease(toks):
    """Services whose lease covers what follows: each `nflease.py run [--service S]` in toks."""
    return {lease_service(toks[i + 2:]) for i, t in enumerate(toks)
            if t.endswith("nflease.py") and toks[i + 1:i + 2] == ["run"]}


def substitutions(text, comments=True):
    """[(inner command, text before it, end index)] for each outermost $(...), <(...), >(...) and `...`
    outside single quotes, also inside double quotes (bash runs $(...) and `...` there too). A backslash
    escapes the next character. end index is None when the substitution has no end (`mask` keeps that text).
    comments (command text, not a heredoc body): a comment (`strip_comments`) holds no substitution."""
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
        elif comments and c == "#" and not dq and (i == 0 or text[i - 1] in COMMENT_AFTER):
            j = text.find("\n", i)
            i = n if j < 0 else j
            continue
        elif c == "`":
            j = text.find("`", i + 1)
            out.append((text[i + 1:] if j < 0 else text[i + 1:j], text[:i], None if j < 0 else j + 1))
            i = n if j < 0 else j
        elif text.startswith(("$(", "<(", ">("), i) and not text.startswith("$((", i):
            depth, j = 1, i + 2
            while j < n and depth:
                depth += {"(": 1, ")": -1}.get(text[j], 0)
                j += 1
            out.append((text[i + 2:j - 1] if not depth else text[i + 2:], text[:i], None if depth else j))
            i = j - 1
        i += 1
    return out


def mask(text, subs):
    """text with MARK in place of each substitution of `subs` (`substitutions(text)`) that has an end.
    One without an end (a syntax error) stays: its words stay visible."""
    out, pos = [], 0
    for _, prefix, end in subs:
        if end is None:
            continue
        out += [text[pos:len(prefix)], MARK]
        pos = end
    return "".join(out) + text[pos:]


def lease_before(prefix):
    """Services whose lease covers a substitution: `nflease.py run [--service S]` earlier in the
    simple command that holds it."""
    seg = re.split(r"[;&|\n]", prefix)[-1]
    m = re.search(r"nflease\.py\s+run\b", seg)
    return {lease_service(seg[m.end():].split())} if m else set()


# Fallback: the rules of main before TD-ONEBIN-TOOLS (regex on the raw text), with the new names.
# A hit makes the result stricter, so a gap in the parser above is never wider than main was.
OLD_READONLY = {"rg", "grep", "git", "cat", "sed", "less", "head", "tail", "echo", "printf", "ls", "wc", "awk", "jq",
                "fd", "find", "pgrep", "pkill", "kill"}
OLD_GUI = re.compile(r"\b(omniplay|nfview)(-rc)?\b.*\b(test-video|test-play|test-audio|test-subs-render|play)\b"
                     r"|\bnfplay\b.*\b(play|test-play)\b|^(\S*/)?mpv\b|\bspectacle\b|^grim\b|import\s+-window\s+root")
# TD-HOOK-REPO-NAME: gh and tools/issue.py only send the text they are given (a repo name `-R wusung/<repo>`, a
# --body): old_rules does not read a segment that starts with them. gh is also in NO_EXEC (`scan`).
OLD_TEXT_ONLY = re.compile(r"^(gh(?!(\s+(-R|--repo)\s+\S+)*\s+(alias|extension|extensions|ext)\b)|(\S*/)?python3?(\s+-\S+)*\s+(\S*/)?tools/issue\.py)\s")
OLD_LEASE = re.compile(r"\bnfplay(-rc)?\b\S*\s+(.*\s)?play\b|--bin\s+nfplay\b.*\splay\b")


def reader_text(cmd, real=False):
    """cmd without the heredoc bodies of lines whose commands only read text and print it to stdout
    (`cat <<EOF`, TD-HOOK-REPO-NAME), and all bodies when `inert_bodies`: prose there is no command. A `>` keeps the body: it may be a script file. `scan` still reads such a body as a script, line by line."""
    if inert_bodies(cmd):
        return cmd.partition("\n")[0]
    def cut(group):
        line = group(1)
        segs = segments(line)
        return line if segs and all(no_exec(t) for t in segs) and not SHELL_IN.search(line) and ">" not in line else group(0)
    return heredoc_sub(cut, cmd, real)


def old_rules_read(cmd):
    """`old_rules` of both readings of the heredocs (`readings`), the stricter result."""
    texts = dict.fromkeys((reader_text(cmd), reader_text(cmd, True)))
    window, lease = zip(*map(old_rules, texts))
    return any(window), any(lease)


def old_rules(cmd):
    """(window, lease) of main's regex rules."""
    segs = [x.strip().lstrip("(").strip() for x in re.split(r"[;&|\n]+", cmd)]
    segs = [x for x in segs if x and x.split()[0] not in OLD_READONLY and not OLD_TEXT_ONLY.match(x)]
    window = any(OLD_GUI.search(x) for x in segs)
    lease = any(OLD_LEASE.search(x) for x in segs) and "tools/nflease.py run" not in cmd
    return window, lease


def scan(cmd, depth=0):
    """(window, services whose lease is needed) of a whole command line. `sh -c '<cmd>'`, `eval ...`,
    $(...) and `...` are scanned too. A lease covers only its own service (`nflease.py run --service S`)."""
    window, lease = False, set()
    for text, bodies in readings(cmd):
        w, l = scan_reading(cmd, text, bodies, depth)
        window, lease = window or w, lease | l
    return window, lease


def scan_reading(cmd, text, bodies, depth):
    """`scan` with one reading of the heredocs: text without the bodies, and the bodies."""
    window, lease = False, set()
    subs = substitutions(text) if depth < 3 else []
    for inner, prefix, _ in subs + [x for b, quoted in bodies if not quoted and depth < 3 for x in substitutions(b, False)]:
        w, l = scan(inner, depth + 1)
        window, lease = window or w, lease | uncovered(l, lease_before(prefix))
    # Simple commands as before this change (a substitution splits the words), and again with MARK in
    # place of each substitution (its words are known only when it runs: DEF-HOOK-BACKTICK). Both count,
    # so the result is never wider than before.
    lines = [p.strip().lstrip("(").split() for b, quoted in bodies
             for p in re.split(r"[;&|\n]+" if quoted else r"[;&|\n`]+|\$\(", b)]
    lines += [p.strip().lstrip("(").split() for b, quoted in bodies if not quoted and depth < 3
              for p in re.split(r"[;&|\n]+", mask(b, substitutions(b, False)))]
    # A body that no program runs: a line `run <player> ...` is prose (decision 165). Only for the whole command
    # (depth 0): an inner command may have its output written to a file.
    inert = depth == 0 and inert_bodies(cmd)
    words = [(t, False) for t in segments(text)] + [(t, True) for t in lines if t and not (inert and t[0] == "run")]
    if subs:
        words += [(t, False) for t in segments(mask(text, subs))]
    for toks, strict in dict.fromkeys((tuple(t), strict) for t, strict in words):
        toks = list(toks)
        for i, t in enumerate(toks):
            if depth < 3 and i and toks[i - 1] == "-c" and " " in t:
                w, l = scan(t, depth + 1)
                window, lease = window or w, lease | uncovered(l, under_lease(toks[:i]))
        if depth < 3 and not strict and "eval" in toks and not no_exec(toks):
            i = toks.index("eval")
            w, l = scan(" ".join(toks[i + 1:]), depth + 1)
            window, lease = window or w, lease | uncovered(l, under_lease(toks[:i]))
        if not strict and not no_exec(toks) and OTHER_GUI.search(" ".join(toks)):
            window = True
        if depth < 3 and not strict and gh_runs(toks) and not no_exec(toks):  # an alias value is a command
            for t in toks:
                if " " in t or t.startswith("!"):
                    w, l = scan(t.lstrip("!"), depth + 1)
                    window, lease = window or w, lease | uncovered(l, under_lease(toks))
        if not strict and first_word(toks) == "git":  # git is NO_EXEC, but a pager, alias or -c runs a command
            rest = toks[[t.rsplit("/", 1)[-1] for t in toks].index("git") + 1:]
            if git_runs(rest) and NAME.search(" ".join(git_args(rest))):
                window, lease = True, lease | {ANY}
        inv = invocation(toks, strict)
        if inv:
            before = toks[:inv[2]]
            w, l = classify(inv[1], xargs=any(x.rsplit("/", 1)[-1] == "xargs" for x in before))
            window = window or w
            lease = lease | uncovered(l, under_lease(before))
    return window, lease


LEASE_MSG = {
    "netflix": lambda root: (
        "使用者要求：Netflix license 只由 lead 發放，同一時間只能 1 個。播放或開啟帳號的瀏覽頁要先向 lead 申請租約"
        f"（herdr agent prompt {NOTIFY['lead']} \"NETFLIX 申請 <TaskID>\"），收到核准後用 "
        f"{root}/tools/nflease.py run -- {root}/tools/headless.sh omniplay play <id> 執行；播完執行 {root}/tools/nflease.py return。"
        f"lead 核准第 2 路試用時改用 {root}/tools/nflease.py run --slot trial -- ...，播完執行 {root}/tools/nflease.py return --slot trial。"
        "只有 lead 能執行 nflease.py grant／revoke。公開測試內容用 --fake 或 test-*，不需要租約。"),
    "disney": lambda root: (
        "Disney+ 的播放也要 lead 發放的租約，同一時間只能 1 個。先向 lead 申請 Disney+ 租約"
        f"（herdr agent prompt {NOTIFY['lead']} \"DISNEY+ 申請 <TaskID>\"），收到核准後用 "
        f"{root}/tools/nflease.py run --service disney -- {root}/tools/headless.sh omniplay play <entity-id> 執行；"
        f"播完執行 {root}/tools/nflease.py return --service disney。"
        f"lead 核准第 2 路試用時改用 {root}/tools/nflease.py run --service disney --slot trial -- ...，播完執行 {root}/tools/nflease.py return --service disney --slot trial。"
        "Netflix 的租約不能用來播 Disney+。"),
    "appletv": lambda root: (
        "Apple TV 的播放也要租約，同一時間只能 1 個。先向 lead 申請 Apple TV 租約"
        f"（herdr agent prompt {NOTIFY['lead']} \"APPLE TV 申請 <TaskID>\"），收到核准後用 "
        f"{root}/tools/nflease.py run --service appletv -- {root}/tools/headless.sh omniplay play <tv.apple.com 網址> 執行；"
        f"播完執行 {root}/tools/nflease.py return --service appletv。"
        "其他服務的租約不能用來播 Apple TV。"),
    ANY: lambda root: (
        "無法判斷播放目標的服務。目標請寫成字面的 id 或網址（Netflix 的數字 id 或網址、Disney+ 的 `entity-<UUID>` 或網址、Apple TV 的網址），"
        "不要用變數或指令代換。持有任何服務的租約也不放行。"),
}


# --- Windows (DEF-WIN-HOOKS) ---

# A player file name as the last part of a path: not a directory (`omniplay\tools`), not `omniplay.toml`.
WIN_PLAYER = re.compile(r"(?<![\w-])(omniplay|nfview|nfplay)(-rc)?(\.exe)?(?![\w\\/-]|\.\w)", re.I)
PS_SUBCOMMANDS = {"play", "browse"} | GUI_TESTS | WIN_GUI
PS_EVAL = {"iex", "invoke-expression"}
PS_LAUNCHERS = {"start-process", "saps", "start", "invoke-item", "ii", "set-alias", "sal", "new-alias", "nal",
                "invoke-command", "icm", "start-job", "sajb"}
PS_SHELLS = {"powershell", "pwsh", "cmd"}
PS_PYTHON = {"python", "python3", "py"}
# A line that names a player may only use these (`ps_strict`): they run nothing they are given.
PS_PLAIN = {"get-childitem", "gci", "ls", "dir", "get-item", "gi", "get-itemproperty", "get-process", "gps", "ps",
            "get-content", "gc", "cat", "type", "select-string", "sls", "test-path", "resolve-path", "get-filehash",
            "get-command", "gcm", "where.exe", "cd", "chdir", "sl", "set-location", "pushd", "push-location",
            "popd", "pop-location", "select-object", "select", "where-object", "sort-object", "sort",
            "measure-object", "format-table", "format-list", "out-string", "out-null", "tee-object", "join-path",
            "split-path", "stop-process", "spps", "kill", "taskkill", "write-output", "write-host", "echo", "rg",
            "grep", "findstr", "head", "tail", "jq", "wc", "sleep", "start-sleep"}
# git options whose value is text (a message, a search pattern): it may name a player (TD-HOOKS-PS-EDGE).
GIT_TEXT = {"-m", "--message", "--grep", "--author", "-S", "-G", "-e"}
# git words that run a command they are given (also -c / --config-env: alias.x=!cmd, core.pager).
GIT_RUN = {"bisect", "foreach", "difftool", "mergetool", "filter-branch", "rebase", "-x", "--exec", "--ext-diff",
           "-c", "--config-env"}
PAGER_LONG = "--open-files-in-pager"


def git_args(args):
    """git's arguments without the text value of a GIT_TEXT option. A word that starts with - is no value:
    -G, -e, -m, -S are also flags (`git grep -G -O<pager>`)."""
    return [a for prev, a in zip(["", *args], args) if not (prev in GIT_TEXT and not a.startswith("-"))]


def git_runs(args):
    """True when git's arguments may run a command they are given (Linux `scan` and Windows `ps_harmless`):
    GIT_RUN, an alias `!cmd`, --config-env, the pager option -O also in a group of short options (-iO<cmd>),
    --open-files-in-pager and its abbreviations (--open, --op=<cmd>)."""
    for a in git_args(args):
        name = a.split("=", 1)[0]
        if (a in GIT_RUN or a.startswith(("!", "--config-env")) or re.match(r"-[A-Za-z]*O", a)
                or (len(name) >= 4 and PAGER_LONG.startswith(name))):
            return True
    return False


CARGO_PLAIN = {"build", "b", "check", "c", "test", "t", "clippy", "fmt", "doc", "tree", "metadata"}
SCRIPT_FILE = re.compile(r"\.(ps1|psm1|bat|cmd|vbs|js|sh|py)[. ]*$", re.I)
QUOTES = str.maketrans("\u2018\u2019\u201a\u201b\u201c\u201d\u201e", chr(39) * 4 + chr(34) * 3)
PS_TOKEN = re.compile(r"""(?P<space>[ \t\r,]+)|(?P<sep>&&|\|\||[;\n|])|(?P<comment>(?<![^\s;|])\#[^\n]*)
    |(?P<here>@'\r?\n(?:[^\n]*\n)*?'@|@"\r?\n(?:[^\n]*\n)*?"@)|(?P<single>'(?:[^']|'')*')|(?P<double>"(?:`.|""|[^"`])*")
    |(?P<redirect>[\d*]?>>?(?:&\d)?)|(?P<call>&)|(?P<assign>=)|(?P<other>[(){}<`'"])
    |(?P<bare>(?:[^\s;|,'"`(){}<>&=\#]|(?<=[^\s;|])\#)+)""", re.S | re.X)


def idle_seconds():
    """Seconds since the last keyboard or mouse input of this Windows session, or None."""
    try:
        import ctypes

        class LastInput(ctypes.Structure):
            _fields_ = [("cbSize", ctypes.c_uint), ("dwTime", ctypes.c_uint)]
        info = LastInput(ctypes.sizeof(LastInput), 0)
        if not ctypes.windll.user32.GetLastInputInfo(ctypes.byref(info)) or not info.dwTime:
            return None
        return ((ctypes.windll.kernel32.GetTickCount() - info.dwTime) & 0xFFFFFFFF) / 1000
    except Exception:
        return None


def win_names(cmd):
    """Player file names in lower case without .exe and trailing dots (Windows runs `omniplay.exe.`
    in any case as omniplay.exe)."""
    return re.sub(WIN_PLAYER.pattern + r"\.*", lambda m: (m.group(1) + (m.group(2) or "")).lower(), cmd, flags=re.I)


def ps_name(word):
    """Command name of a PowerShell word: the last path part, lower case, without .exe and without
    the trailing dots and spaces that Windows ignores."""
    return re.split(r"[\\/]", word)[-1].lower().rstrip(". ").removesuffix(".exe").rstrip(". ")


class Word(str):
    quoted = False  # starts with a quote: as the first word without `&`, it is text, not a command


def ps_parse(text):
    """[(called with & or ., [Word])] of a PowerShell command line that names no player. (...), $(...)
    and {...} give MARK in the outer words; their statements are listed too. An assignment keeps only
    its right side."""
    text = text.translate(QUOTES)
    out, n = [], len(text)

    def block(i, end, depth, table=False):
        words, cur, quoted, called, skip = [], None, False, False, False

        def add(s, q=False):
            nonlocal cur, quoted
            if cur is None:
                cur, quoted = "", q
            cur += s

        def flush():
            nonlocal cur, skip
            if cur is not None:
                if not skip:
                    w = Word(cur)
                    w.quoted = quoted
                    words.append(w)
                cur, skip = None, False

        def finish():
            nonlocal words, called, skip
            flush()
            if words:
                out.append((called, words))
            words, called, skip = [], False, False

        while i < n:
            c = text[i]
            if c == end:
                finish()
                return i + 1
            if c in " \t\r,":
                flush()
            elif c in "\n;|":
                finish()
            elif c == "=" and not called and (words or cur is not None) and (
                    table or (not words[0].quoted and words[0][:1] in ("$", "[") if words
                              else not quoted and cur[:1] in ("$", "["))):
                words, cur, skip = [], None, False  # $x =, [type]$x =, $a, $b =, $x.p +=: the right side counts
            elif text.startswith(("&&", "||"), i):  # PowerShell 7 pipeline chain: ends a statement
                finish()
                i += 2
                continue
            elif c == "&":
                if not words and cur is None:
                    called = True
                else:
                    finish()
            elif c == "." and not words and cur is None and text[i + 1:i + 2] in (" ", "\t"):
                called = True
            elif text.startswith("<#", i):
                j = text.find("#>", i + 2)
                i = n if j < 0 else j + 2
                continue
            elif c == "#" and cur is None:
                j = text.find("\n", i)
                i = n if j < 0 else j
                continue
            elif c == "`":
                if text[i + 1:i + 2] in ("\n", "\r"):
                    flush()
                else:
                    add(text[i + 1:i + 2])
                i += 2
                continue
            elif c == "@" and text[i + 1:i + 2] in ("'", '"'):
                j = text.find("\n" + text[i + 1] + "@", i + 2)
                add(text[i + 2:n if j < 0 else j], True)
                i = n if j < 0 else j + 3
                continue
            elif c in "'\"":
                add("", True)
                i += 1
                while i < n:
                    if text[i] == c and text[i + 1:i + 2] == c:
                        add(c)
                        i += 2
                    elif text[i] == c:
                        break
                    elif c == '"' and text[i] == "`":
                        add(text[i + 1:i + 2])
                        i += 2
                    elif c == '"' and text.startswith("$(", i) and depth < 20:
                        i = block(i + 2, ")", depth + 1)
                        add(MARK)
                    else:
                        add(text[i])
                        i += 1
            elif c == "{" and cur == "$" and text.find("}", i) > 0:  # ${name}
                j = text.find("}", i)
                add(text[i + 1:j])
                i = j + 1
                continue
            elif c in "({" and depth < 20:
                hashtable = c == "{" and cur == "@"
                if cur is not None and cur in ("$", "@"):
                    cur = ""
                i = block(i + 1, ")" if c == "(" else "}", depth + 1, hashtable)
                add(MARK)
                continue
            elif c == ">":
                if cur is not None and (cur.isdigit() or cur == "*"):
                    cur = None
                flush()
                while text[i + 1:i + 2] == ">":
                    i += 1
                if text[i + 1:i + 2] == "&":
                    i += 2  # 2>&1
                else:
                    skip = True
            else:
                add(c)
            i += 1
        finish()
        return n

    block(0, None, 0)
    return out


def shell_text(words):
    """The command given to powershell / cmd: the words after its options. None: encoded, not readable."""
    rest = list(words)
    while rest and re.match(r"^(-|//?[a-zA-Z]$)", rest[0]):
        flag = rest.pop(0).lower().lstrip("-/")
        if flag.startswith("e") and "encodedcommand".startswith(flag) or flag == "ec":
            return None
        if flag in ("c", "k") or "command".startswith(flag):
            break
        if flag in ("executionpolicy", "ep", "ex", "windowstyle", "w", "version", "v") and rest:
            rest.pop(0)
    return " ".join(rest)


def ps_mentions(cmd):
    """True when the line names a player anywhere (strings, brackets, comments), also in pieces
    joined by quotes or a backtick (omni''play), or as the value of a short option (git grep -O<P>)."""
    text = cmd.translate(QUOTES)
    texts = (text, re.sub(r"[`'\"]", "", text))
    glued = r"(?<![\w-])-[A-Za-z]*(?=omniplay|nfview|nfplay)"  # -O<P>, -lO<P>: the short options go
    return any(WIN_PLAYER.search(u) for t in texts for u in (t, re.sub(glued, " ", t, flags=re.I)))


def ps_plain(cmd):
    """([(called with a leading &, [Word])], number of statements) of a line of plain commands and
    string assignments, or None when it has anything else: ( ) { } & =, $( in a string, a backtick,
    a redirect into a script file."""
    text = cmd.translate(QUOTES)
    stmts, total, pos = [], 0, 0
    words, cur, quoted, called, assign, redirect = [], None, False, False, None, False
    for m in [*PS_TOKEN.finditer(text), None]:
        if m and m.start() != pos:
            return None
        kind, tok = (m.lastgroup, m.group()) if m else ("sep", "")
        pos = m.end() if m else pos
        if kind in ("single", "double", "here", "bare"):
            if kind == "bare":
                value = tok
            elif kind == "single":
                value = tok[1:-1].replace("''", "'")
            else:
                value = tok[2:-2] if kind == "here" else tok[1:-1]
                if tok.lstrip("@").startswith('"'):
                    if "$(" in value:
                        return None
                    if kind == "double":
                        value = re.sub(r'`(.)|"(")', lambda x: x.group(1) or x.group(2), value, flags=re.S)
            if cur is None:
                cur, quoted = "", kind != "bare"
            cur += value
            continue
        if kind == "other":
            return None
        if kind == "assign":
            left = "".join(words) + (cur or "")
            if (assign or called or quoted or any(w.quoted for w in words)
                    or not re.fullmatch(r"(\[[\w.\[\]]+\])?\$(env:)?\w+", left)):
                return None
            assign, words, cur = left, [], None
            continue
        if cur is not None:
            if redirect:
                if SCRIPT_FILE.search(cur) or "$" in cur:
                    return None
                redirect = False
            else:
                word = Word(cur)
                word.quoted = quoted
                words.append(word)
            cur, quoted = None, False
        if kind == "redirect":
            redirect = "&" not in tok
        elif kind == "call":
            if words or called or assign or total:
                return None
            called = True
        elif kind == "sep":
            if redirect:
                return None
            if assign:  # $x = "text": data, one string and nothing else
                if len(words) != 1 or not words[0].quoted or ("env:" in assign and WIN_PLAYER.search(words[0])):
                    return None
                total += 1
            elif words:
                stmts.append((called, words))
                total += 1
            elif called:
                return None
            words, called, assign = [], False, None
    return stmts, total


def ps_harmless(words):
    """True for a plain command that runs nothing it is given: read-only cmdlets, git, gh, cargo (no
    run), herdr agent messages, python tools/issue.py."""
    first, args = words[0], words[1:]
    if first.quoted or re.search(r"[\\/$*?]", first):
        return False
    base = first.lower().removesuffix(".exe")
    if base == "git":  # quoted words too (TD-HOOKS-PS-EDGE)
        return not git_runs(args) and not any(a.quoted and ps_mentions(a) for a in git_args(args))
    if base == "gh":
        return not gh_runs(words)
    if base == "cargo":
        return next((a for a in args if not a.startswith(("-", "+"))), "") in CARGO_PLAIN
    if base == "herdr":
        return args[:1] in (["agent"], ["pane"]) and args[1:2] in (["prompt"], ["get"], ["list"], ["read"])
    if base in PS_PYTHON:
        rest = list(args)
        while rest and rest[0] in ("-I", "-B", "-u", "-X", "-Xutf8"):
            if rest.pop(0) == "-X" and (not rest or rest.pop(0) != "utf8"):
                return False
        return bool(rest) and re.search(r"(^|/)tools/issue\.py$", rest[0].replace("\\", "/")) is not None
    if base == "tee-object" and any(SCRIPT_FILE.search(a) for a in args):
        return False
    if base == "rg" and any(a.startswith("--pre") for a in args):
        return False
    return base in PS_PLAIN


def ps_strict(cmd):
    """(window, services whose lease is needed) of a PowerShell line that names a player. Allowed
    (review of PR #468, win-lead): (1) one direct player call, judged by `classify`, also behind
    `python tools/nflease.py run ... --`; (2) a line of harmless plain commands and string
    assignments. Everything else: unknown service (ANY), refused."""
    refused = True, {ANY}
    if PS_INERT.fullmatch(cmd.translate(QUOTES)):  # the here-string is sent as text, like a heredoc
        return False, set()
    plain = ps_plain(cmd)
    if plain is None:
        return refused
    stmts, total = plain
    if total == 1 and stmts:
        called, words = stmts[0]
        held = set()
        if "--" in words and words[0].lower().removesuffix(".exe") in PS_PYTHON:
            head = [w.replace("\\", "/") for w in words[1:words.index("--")] if w != "-I"]
            if head[1:2] == ["run"] and head[0].rsplit("/", 1)[-1] == "nflease.py":
                held, words = under_lease(head), words[words.index("--") + 1:]
        if (words and NAME.fullmatch(ps_name(words[0])) and (called or held or not words[0].quoted)
                and not re.search(r"[$*?]", words[0]) and "--%" not in words):
            window, lease = classify([("$" + a[1:]) if a.startswith("@") else str(a) for a in words[1:]])
            return window, uncovered(lease, held)
    if any(called or not ps_harmless(words) for called, words in stmts):
        return refused
    return False, set()


def ps_scan(cmd, depth=0):
    """(window, services whose lease is needed) of a PowerShell command line. A line that names a
    player: `ps_strict`. Else only what can run a player without naming it is looked for: a call of
    a variable, `cargo run`, an encoded or inner command."""
    if ps_mentions(cmd):
        return ps_strict(cmd)
    window, lease = False, set()

    def add(w, l):
        nonlocal window, lease
        window, lease = window or w, lease | l

    for called, words in ps_parse(cmd):
        base = ps_name(words[0])
        if not called and (words[0].quoted or words[0][:1] in ("$", "[", MARK)):
            continue  # an expression (data), not a command
        if called and re.search(rf"[$*?{MARK}]", words[0]):
            if any(w in PS_SUBCOMMANDS or w[:1] in ("$", "@") for w in words[1:]):
                add(True, {ANY})
            continue
        held = set()
        if base in PS_PYTHON and "--" in words:  # nflease.py run ... -- <command>
            names = [w.replace("\\", "/") for w in words]
            held = under_lease(names[:names.index("--")])
            if held:
                words = words[words.index("--") + 1:]
                if not words:
                    continue
                base = ps_name(words[0])
        args = words[1:]
        if base == "cargo":
            opts = args[:args.index("--")] if "--" in args else args
            name = opts[opts.index("--bin") + 1] if "--bin" in opts[:-1] else None
            if ("run" in opts or "r" in opts) and (name is None or NAME.fullmatch(ps_name(name))):
                w, l = classify([str(a) for a in args[args.index("--") + 1:]] if "--" in args else [])
                add(w, uncovered(l, held))
        elif base == "mpv":
            add(True, set())
        else:
            texts = [a for a in args if " " in a or "\n" in a]
            if base in PS_EVAL:
                texts = args
            if base in PS_SHELLS:
                inner = shell_text(args)
                if inner is None:
                    add(True, {ANY})  # encoded: not readable
                    continue
                texts = [inner] + texts
            if base in ("bash", "sh"):
                for t in texts:
                    add(*win_scan(t, "Bash"))
            elif depth < 3 and base in PS_SHELLS | PS_EVAL | PS_LAUNCHERS:
                for t in texts:
                    w, l = ps_scan(t, depth + 1)
                    add(w, uncovered(l, held))
    return window, lease


def win_scan(cmd, tool):
    """(window, services whose lease is needed) on Windows."""
    if tool == "PowerShell":
        return ps_scan(cmd)
    window, lease = False, set()
    named = win_names(cmd)
    # Without the spaces and dots before a closing quote: `"omniplay.exe " play` runs the player.
    trimmed = re.sub(r"""(?:(?<=omniplay)|(?<=nfview)|(?<=nfplay)|(?<=-rc))[. ]+(?=["'](?:$|[\s;&|)]))""", "", named)
    # As bash reads it, and with \ as a path separator (a Windows path): all count.
    for text in dict.fromkeys(t for n in (named, trimmed) for t in (n, re.sub(r"\\(?=[\w.~-])", "/", n))):
        w, l = scan(text)
        ow, ol = old_rules_read(text)
        window, lease = window or w or ow, lease | l | ({"netflix"} if ol else set())
        for toks in segments(text):
            for i, t in enumerate(toks):
                if ps_name(t) in PS_SHELLS and not no_exec(toks):
                    inner = shell_text(toks[i + 1:])
                    unread = inner is None or (inner in ("", "-") and WIN_PLAYER.search(text))  # `'...' | cmd`
                    w, l = (True, {ANY}) if unread else ps_scan(inner)
                    window, lease = window or w, lease | uncovered(l, under_lease(toks[:i]))
                    break
    return window, lease


def lead_only_call(cmd, tool, depth=0):
    """True when the command runs `nflease.py receive` or `withdraw` (they write home's ticket). Also
    inside a quoted command of a shell; not in commands that only read or commit text."""
    if tool == "PowerShell":
        stmts = [w for _, w in ps_parse(cmd) if ps_name(w[0]) not in NO_EXEC | PS_PLAIN]
    else:
        stmts = [w for text, _ in readings(cmd) for w in segments(text) if not no_exec(w)]
    for words in stmts:
        for i, w in enumerate(words):
            if (w.lower().rstrip(". ").endswith("nflease.py")
                    and [x.lower() for x in words[i + 1:i + 2]] in (["receive"], ["withdraw"])):
                return True
            if depth < 3 and " " in w and "nflease" in w.lower():
                if lead_only_call(w, "PowerShell", depth + 1) or lead_only_call(w, "Bash", depth + 1):
                    return True
    return False


# --- The logged-in test browsers (lead decision 261, issue #1049) ---

# The profiles of tools/cred_browser.py SERVICES (change both), also as a part of a path: `cd .../yt-test`.
CRED_PROFILE = re.compile(r"(?<![\w-])(nf-web|yt-test|appletv-test|anon-[\d$*?{\[][^\s/]*)(?![\w-])")
# A browser as a whole word, or inside a longer one (`python3 -c "..."`). A bare `chrome` counts only as
# `chrome`, `./chrome` or in /opt/google: it is also the last part of each profile path.
BROWSER_WORD = re.compile(r"(\./|/opt/\S*/)?chrome|(\S*/)?chrome_netflix\.py")
BROWSER_TEXT = re.compile(r"(?<![\w-])(google-chrome|chromium)|/opt/google/chrome|chrome_netflix\.py")
CRED_MSG = ("登入的測試瀏覽器只能用 tools/cred_browser.py 開（lead 決定 261）：`python3 -I tools/cred_browser.py open "
            "<netflix|youtube|anon|appletv> --task <TaskID>`，要播放時加 `--play`，用完執行 `close <埠>`。"
            "不可直接用這些設定檔啟動 Chrome。只是文字被誤判時，改用 Write 工具寫檔。")


def text_only(toks):
    """True for a simple command that starts nothing it is given: `no_exec` (git only when `git_runs` is
    False), tools/issue.py, `herdr agent prompt`."""
    if first_word(toks) == "git":
        return not git_runs(toks[[t.rsplit("/", 1)[-1] for t in toks].index("git") + 1:])
    return (no_exec(toks) or OLD_TEXT_ONLY.match(" ".join(toks) + " ") is not None
            or (first_word(toks) == "herdr" and toks[1:3] == ["agent", "prompt"]))


def starts_browser(cmd, depth=0):
    """True when cmd runs a browser, or gives any program (`$CHROME`) a --user-data-dir."""
    for text, bodies in readings(cmd):
        subs = substitutions(text) + [x for b, quoted in bodies if not quoted for x in substitutions(b, False)]
        if depth < 3 and any(starts_browser(inner, depth + 1) for inner, _, _ in subs):
            return True
        for toks in segments(text):
            if not text_only(toks) and any("--user-data-dir" in t or BROWSER_WORD.fullmatch(t) or BROWSER_TEXT.search(t) for t in toks):
                return True
        # A heredoc body may be a script or prose: the option, or a line that starts with a browser.
        if bodies and not (depth == 0 and inert_bodies(cmd)):
            for body, _ in bodies:
                if "--user-data-dir" in body:
                    return True
                for toks in (line.split() for line in re.split(r"[;&|\n]+", body)):
                    word = next((t for t in toks if not ASSIGN.match(t) and not WRAPPER.match(t.rsplit("/", 1)[-1])), "")
                    if BROWSER_WORD.fullmatch(word) or BROWSER_TEXT.search(word):
                        return True
    return False


def cred_browser(cmd, cwd):
    """True when the command starts a browser and names a profile of tools/cred_browser.py (or runs in one)."""
    named = f"{cmd}\n{cwd or ''}"
    return any(CRED_PROFILE.search(t) for t in (named, re.sub(r"[`'\"\\]", "", named))) and starts_browser(cmd)


def decide(cmd, cwd, root, tool="Bash"):
    """None (allow) or (kind, reason) with kind "lease", "display" or "cred". The stricter of the parser
    (`scan`) and main's old regex rules (`old_rules`, Netflix only). Windows: `win_scan`, and the
    idle rule in place of headless.sh."""
    cmd = cmd.replace("\r\n", "\n").replace("\r", "\n")  # a CR alone ends a PowerShell statement too
    if WINDOWS and "nflease" in cmd.lower() and lead_only_call(cmd, tool):
        return "lease", "nflease.py receive／withdraw 只由 lead 的本機經 ssh 呼叫，home 上的 agent 不可執行。查狀態用 nflease.py status。"
    if not WINDOWS and cred_browser(cmd, cwd):
        return "cred", CRED_MSG
    if WINDOWS:
        window, lease = win_scan(cmd, tool)
    else:
        window, lease = scan(cmd)
        ow, ol = old_rules_read(cmd)
        window, lease = window or ow, lease | ({"netflix"} if ol else set())
    if lease:
        msg = "".join(LEASE_MSG[s](root) for s in (ANY, *SERVICES) if s in lease)
        if WINDOWS:
            msg = msg.replace(f"{root}/tools/headless.sh ", "").replace(root, root.replace("\\", "/"))
            # home cannot prompt lead's pane (TD-NFLEASE-WIN): ask on the issue
            msg = re.sub(r'（herdr agent prompt \S+ "([^"]+)"）', r"（home 到不了 lead 的 pane，在任務的 issue 留言「\1」申請）", msg)
            if tool == "PowerShell":
                msg += (r"PowerShell 指令提到播放器名稱而無法確定無害時一律擋下。請改成單純的指令：播放器單獨一行直接寫"
                        r" `& .\omniplay.exe <指令> <參數>`；其他只用 git、gh、cargo、herdr、tools\issue.py 與唯讀指令，"
                        "不要用括號、大括號、`&` 或 `=`。")
        return "lease", msg
    if WINDOWS:
        if not window:
            return None
        idle = idle_seconds()
        if idle is not None and idle >= IDLE_SECS:
            return None
        now = "取不到使用者的閒置時間" if idle is None else f"使用者目前只閒置 {int(idle)} 秒"
        return "display", (
            f"Windows 沒有無頭顯示，開視窗的指令只在使用者閒置 {IDLE_SECS} 秒以上時執行。{now}。"
            "等前景沒有人使用時再執行，不要改寫指令來繞過這個檢查。")
    ok = root + "/tools/headless.sh" in cmd or (os.path.realpath(cwd or "") == root and "tools/headless.sh" in cmd)
    if not window or ok:
        return None
    return "display", (
        f"使用者要求（一律用主 tree 的 headless.sh，worktree 裡的舊版會把聲音送到喇叭）：測試視窗不可開在使用者桌面，測試聲音不可從喇叭播出。改用 {root}/tools/headless.sh <指令>，"
        f"例如 {root}/tools/headless.sh ./target/release/omniplay test-play 20。"
        "它在私有的無頭 KWin 顯示上跑，仍用 GPU；聲音送到不出聲的 nfnull。不要截桌面的圖。")


# On a hook error (TD-HOOKS-PS-EDGE, lead): refuse a command that may open a window or play, allow the rest.
RISKY = re.compile(r"omniplay|nfview|nfplay|test-|mfprobe|headless|chrom|user-data-dir", re.I)


def main():
    sys.path.insert(0, os.path.dirname(os.path.realpath(__file__)))
    from common import read_input, is_coordinator
    inp = read_input()
    if is_coordinator(inp):
        return
    root = os.path.dirname(os.path.dirname(os.path.dirname(os.path.realpath(__file__))))
    cmd = None
    try:
        cmd = inp.get("tool_input", {}).get("command", "")
        d = decide(cmd, inp.get("cwd", ""), root, inp.get("tool_name", "Bash"))
    except Exception as e:  # an exit code other than 0 and 2 would allow the command
        if not RISKY.search(re.sub(r"[`'\"\\]", "", str(inp if cmd is None else cmd))):
            return  # a hook error must not stop all work
        print(f"display_guard：hook 內部錯誤，從嚴擋下（{type(e).__name__}）。", file=sys.stderr)
        sys.exit(2)
    if d:
        print(json.dumps({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny",
                                                 "permissionDecisionReason": d[1]}}, ensure_ascii=False))


if __name__ == "__main__":
    main()
