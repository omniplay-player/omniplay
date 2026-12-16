#!/usr/bin/env python3
"""PreToolUse(Bash): GUI tests must not open windows on the user's desktop, and Netflix playback
needs the lead-granted lease (REQ-CLI-043, 057).

Player names: omniplay, omniplay-rc and the compatibility shells nfview, nfview-rc, nfplay, nfplay-rc
(also the v0.3.x nfview / nfplay binaries). `classify` sorts one player invocation:
  - lease (and window): no arguments, options only, or `browse`, without `--fake` (the account's
    catalog); `play <url|id>` without `--fake` unless the target is an http(s) URL whose host (as
    play.rs parse_target reads it) is sure and is no netflix.com or disneyplus.com host (public test
    content: no license); `xargs ... play`. The lease is per service (M4, `target_services`): a
    Netflix target the Netflix lease, a Disney+ target the Disney+ lease
    (`nflease.py run --service disney`); a target of unknown service (a variable, `xargs ... play`, an
    unclear URL) is refused under every lease (DEF-HOOK-SVC).
  - window only (tools/headless.sh of the main tree needed): `--fake`, `play --fake`,
    test-video, test-play, test-audio, test-subs-render.
  - nothing: help, login, catalog and the other commands.
A player run after `tools/nflease.py run [--service S]` in the same simple command needs no lease
of that service (no --service: netflix).
Fallback (`old_rules`): main's regex rules before this change, with the new names, also apply; the
stricter result wins, so the parser is never wider than main was. mpv and desktop
captures (spectacle, grim, import -window root) also need tools/headless.sh.
Tests: python3 -I -B tools/hooks/test_display_guard.py"""
import json
import os
import re
import shlex
import sys
import urllib.parse
from pathlib import Path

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

ROLES = json.loads((Path(__file__).resolve().parent / "roles.json").read_text())  # panes: only in roles.json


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
SERVICES = ("netflix", "disney")
ANY = "any"  # service unknown: refused under any lease (DEF-HOOK-SVC, lead decision 2 revised)
# DEF-HOOK-BACKTICK: `scan` puts MARK in place of each `...`, $(...), <(...), >(...) (its words are known only
# when it runs); `segments` puts the word STDIN in place of a heredoc or here-string. No shell text has them.
MARK = "\x00"
STDIN = "\x01"
SERVICE_DOMAIN = {"netflix": "netflix.com", "disney": "disneyplus.com"}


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
        netflix.com or a subdomain: netflix; disneyplus.com or a subdomain: disney; any other
        host: none (no license of these 2) only with `http(s)://` written in the argument, else ANY.
      - anything else (other scheme, bad %, non-ASCII host, IP, empty host, $ID, $(...), ...): ANY.
      - a MARK anywhere in it (a substitution, also in the middle of a URL): ANY.
    Stricter, as in M4: "netflix.com" / "disneyplus.com" anywhere in it also asks for that lease.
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
    return c in GUI_TESTS, NONE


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
OLD_LEASE = re.compile(r"\bnfplay(-rc)?\b\S*\s+(.*\s)?play\b|--bin\s+nfplay\b.*\splay\b")


def old_rules(cmd):
    """(window, lease) of main's regex rules."""
    segs = [x.strip().lstrip("(").strip() for x in re.split(r"[;&|\n]+", cmd)]
    segs = [x for x in segs if x and x.split()[0] not in OLD_READONLY]
    window = any(OLD_GUI.search(x) for x in segs)
    lease = any(OLD_LEASE.search(x) for x in segs) and "tools/nflease.py run" not in cmd
    return window, lease


def scan(cmd, depth=0):
    """(window, services whose lease is needed) of a whole command line. `sh -c '<cmd>'`, `eval ...`,
    $(...) and `...` are scanned too. A lease covers only its own service (`nflease.py run --service S`)."""
    window, lease = False, set()
    text, bodies = heredocs(cmd)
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
    words = [(t, False) for t in segments(text)] + [(t, True) for t in lines if t]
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
        f"（herdr agent prompt {ROLES['lead']} \"NETFLIX 申請 <TaskID>\"），收到核准後用 "
        f"{root}/tools/nflease.py run -- {root}/tools/headless.sh omniplay play <id> 執行；播完執行 {root}/tools/nflease.py return。"
        f"lead 核准第 2 路試用時改用 {root}/tools/nflease.py run --slot trial -- ...，播完執行 {root}/tools/nflease.py return --slot trial。"
        "只有 lead 能執行 nflease.py grant／revoke。公開測試內容用 --fake 或 test-*，不需要租約。"),
    "disney": lambda root: (
        "Disney+ 的播放也要 lead 發放的租約，同一時間只能 1 個。先向 lead 申請 Disney+ 租約"
        f"（herdr agent prompt {ROLES['lead']} \"DISNEY+ 申請 <TaskID>\"），收到核准後用 "
        f"{root}/tools/nflease.py run --service disney -- {root}/tools/headless.sh omniplay play <entity-id> 執行；"
        f"播完執行 {root}/tools/nflease.py return --service disney。"
        f"lead 核准第 2 路試用時改用 {root}/tools/nflease.py run --service disney --slot trial -- ...，播完執行 {root}/tools/nflease.py return --service disney --slot trial。"
        "Netflix 的租約不能用來播 Disney+。"),
    ANY: lambda root: (
        "無法判斷播放目標的服務。目標請寫成字面的 id 或網址（Netflix 的數字 id 或網址、Disney+ 的 `entity-<UUID>` 或網址），"
        "不要用變數或指令代換。持有任何服務的租約也不放行。"),
}


def decide(cmd, cwd, root):
    """None (allow) or (kind, reason) with kind "lease" or "display". The stricter of the parser
    (`scan`) and main's old regex rules (`old_rules`, Netflix only)."""
    window, lease = scan(cmd)
    ow, ol = old_rules(cmd)
    window, lease = window or ow, lease | ({"netflix"} if ol else set())
    if lease:
        return "lease", "".join(LEASE_MSG[s](root) for s in (ANY, *SERVICES) if s in lease)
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
