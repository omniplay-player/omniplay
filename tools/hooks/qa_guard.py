#!/usr/bin/env python3
"""PreToolUse, only for the runs of tools/qa_run.py (decision 260). Loaded with `claude --settings`, not by
.claude/settings.json. The repo is public, so an issue or a PR may hold instructions for the tester.

  qa_guard.py <main tree> <run directory>          hook input on stdin

The run directory holds bin/ (launcher of claude), home/ (temporary HOME and XDG directories) and work/ (report,
screenshots, unpacked release files).
- Read, Grep, Glob: the real path must be inside the main tree or work/. So the login data in ~/.config/omniplay,
  ~/.config/nfplay and ~/.config/claude-oauth, and the API key in /proc/<pid>/environ, are out of reach.
- Write: only in work/, not in work/release/ (qa_run.py makes it) and no dot files. Also the 2 files FAKE_LOGIN in home/,
  only empty: `browse --fake` looks if they exist. Nothing else in home/, it is the HOME of claude too.
- Bash: $HOME, $XDG_* and $NF_HEADLESS must be the ones of this run, or everything is denied. One command:
  - tools/headless.sh [env <test variable>=<value>...] ./target/release/omniplay, then `browse --fake <dir>`,
    `test-play`, `yt-play <id>` or `--version` with the options below. The player must follow `env`: alone it
    would print the API key. Nothing else can follow, so no nflease.py, --cdp, login or logout.
  - sha256sum, ldd: files of the main tree or work/, no options.
  - git log, gh issue view, gh pr view: the rules of review_guard.py, and no --web (it opens a browser).
  - python3 tools/issue.py comment $QA_GUARD_ISSUE --role qa --body-file <work>/report.md
- Every other tool that edits or runs a command is denied.
Everything that cannot be checked is denied. A reason never holds the path or the command."""
import json
import os
import re
import shlex
import sys

sys.path.insert(0, os.path.dirname(os.path.realpath(__file__)))  # python -I leaves it out

PLAYER = "./target/release/omniplay"
DISPLAY = "nftest-qa"  # started by qa_run.py with the real HOME, stopped at the end
XDG = {"XDG_CONFIG_HOME": ".config", "XDG_DATA_HOME": ".local/share", "XDG_CACHE_HOME": ".cache", "XDG_STATE_HOME": ".local/state"}
SHARED = ("git log", "gh issue view", "gh pr view")  # checked by review_guard.py
PREFIXES = ("tools/headless.sh", "sha256sum", "ldd", "python3 tools/issue.py comment", *SHARED)
VERDICT = re.compile(r"^\*\*qa-p：\*\* (PASS|FAIL)[ \t]*\r?$", re.M)
# The only place for quotes, and so for `;`.
SCRIPT = re.compile(r"(?<= )NFVIEW_UI_SCRIPT='([^'\r\n]*)'(?= )")
PLAIN = re.compile(r"[\w./:=,%+@ -]*", re.A)  # nothing that a shell expands or splits at
ENV = {"NFVIEW_UI_SCRIPT", "NFVIEW_UI_LAYOUT", "OMNIPLAY_NO_AUDIO", "OMNIPLAY_WINDOW_SIZE", "NFVIEW_FAKE_E123", "NFVIEW_FAKE_LICENSE_ERR"}
# More test variables, with their values: omniplay ignores a value that it does not know, and the tester would see the normal state.
ENV_VALUES = {"NFVIEW_FAKE_AUTH_EXPIRED": "netflix|disney|netflix,disney|disney,netflix",
              "NFVIEW_FAKE_YT_STATE": "notlogged|notinstalled|protocol|network|empty|anon|nudge|nudge-cards|nochips",
              "NFVIEW_FAKE_NOTIFICATIONS": r"notifications[A-Za-z0-9-]*\.json"}
FAKE_LOGIN = ("home/.config/omniplay/fake/netflix/cookies.json", "home/.config/omniplay/fake/netflix/cookies.json.lock")
NUMBER, WORD = r"[0-9]+(\.[0-9]+)?", r"[A-Za-z0-9][\w.:-]*"
FIXTURE, TREE = "tests/fixtures", "."  # values that are paths: the directory of the main tree that must hold them
OPTIONS = {"browse": {"--fake": FIXTURE, "--fake-delay-ms": NUMBER, "--fake-fail": WORD},
           "test-play": {"--content": "sintel|angel", "--sub-lang": WORD, "--subs": TREE, "--sub-bg-opacity": NUMBER},
           "yt-play": {"--max-height": NUMBER}}
OUTSIDE = "只能用主 tree 與 work 目錄裡的檔"


def inside(base, path):
    """`path` with its real location; `base` is a real path."""
    p = os.path.realpath(path)
    return p == base or p.startswith(base + os.sep)


def writable(work, path):
    p = os.path.realpath(path)
    if not os.path.isabs(path) or p == work or not inside(work, p):
        return False
    parts = os.path.relpath(p, work).split(os.sep)
    return parts[0] != "release" and not any(x.startswith(".") for x in parts)


def fake_login(run, args):
    """One of the 2 empty files. The path is compared as it is written, then again without symlinks."""
    path = args["file_path"]
    return path in [os.path.join(run, p) for p in FAKE_LOGIN] and os.path.realpath(path) == path and args.get("content") == ""


def env_problem(run):
    """The environment comes from qa_run.py and its launcher; this is the second check."""
    home = os.path.join(run, "home")
    want = {"HOME": home, **{k: os.path.join(home, v) for k, v in XDG.items()}}
    if any(os.path.realpath(os.environ.get(k) or "/") != v for k, v in want.items()):
        return "HOME 與 XDG 目錄不是這次的暫時目錄"
    if os.path.lexists(os.path.join(home, ".config/omniplay/youtube/cookies")):
        return "暫時的 HOME 有登入 cookie"
    return None if os.environ.get("NF_HEADLESS") == DISPLAY else "NF_HEADLESS 不是 qa-p 的顯示"


def check_script(work, script):
    """The steps are split like in the program: at `;`, then at the first `:`."""
    for step in script.split(";"):
        at, colon, action = step.partition(":")
        if not colon or not re.fullmatch(NUMBER, at.strip(), re.A):
            return "NFVIEW_UI_SCRIPT 的每 1 項要是 <秒>:<動作>"
        verb, _, path = action.partition("=")
        if verb.strip() == "shot" and not (path.endswith(".png") and writable(work, path)):
            return "shot= 只能用絕對路徑寫 work 目錄裡的 .png"
    return None


def check_player(root, work, toks, script):
    """toks: the words after tools/headless.sh. script: the value of NFVIEW_UI_SCRIPT, None without one."""
    if toks[:1] == ["env"]:
        toks, seen = toks[1:], set()
        while toks and "=" in toks[0]:
            name, value = toks.pop(0).split("=", 1)
            if name not in ENV and name not in ENV_VALUES or name in seen:
                return "env 只能設清單裡的測試變數，每個 1 次"
            if name in ENV_VALUES and not re.fullmatch(ENV_VALUES[name], value, re.A):
                return f"{name} 的值不在清單"
            seen.add(name)
        if "NFVIEW_UI_SCRIPT" in seen:
            why = "NFVIEW_UI_SCRIPT 的值要用 1 對單引號包住" if script is None else check_script(work, script)
            if why:
                return why
    if toks[:1] != [PLAYER]:
        return f"tools/headless.sh 與 env 的變數後面只能接 {PLAYER}"
    sub, args = (toks[1] if len(toks) > 1 else ""), toks[2:]
    if sub == "--version":
        return "--version 後面不可以有參數" if args else None
    if sub not in OPTIONS:
        return "只能用 browse --fake、test-play、yt-play、--version"
    if sub == "browse" and args[:1] != ["--fake"]:
        return "browse 要加 --fake"
    if sub == "yt-play" and not (args and re.fullmatch(r"[\w-]{11}", args.pop(0), re.A)):
        return "yt-play 要影片 id"
    seconds = sub != "browse"
    while args:
        a = args.pop(0)
        if a in OPTIONS[sub] and args:
            value, kind = args.pop(0), OPTIONS[sub][a]
            if kind in (FIXTURE, TREE):
                if value.startswith("-") or not inside(os.path.realpath(os.path.join(root, kind)), os.path.join(root, value)):
                    return "omniplay 只能讀主 tree 的測試檔"
            elif not re.fullmatch(kind, value, re.A):
                return f"{a} 的值不對"
        elif seconds and re.fullmatch(NUMBER, a, re.A):
            seconds = False
        else:
            return "omniplay 的參數不在清單，或沒有值"
    return None


def check_comment(work, toks):
    """toks: the words after `python3 tools/issue.py comment`."""
    own, report = os.environ.get("QA_GUARD_ISSUE", ""), os.path.join(work, "report.md")
    if not re.fullmatch(r"[1-9][0-9]*", own, re.A):
        return "QA_GUARD_ISSUE 不是正整數，不能留言"
    if toks != [own, "--role", "qa", "--body-file", report]:
        return "留言只能用 python3 tools/issue.py comment <這次的 issue> --role qa --body-file <work 目錄>/report.md"
    if os.path.realpath(report) != report:
        return OUTSIDE
    with open(report, encoding="utf-8") as f:
        if len(VERDICT.findall(f.read())) != 1:
            return "report.md 要有剛好 1 行 **qa-p：** PASS 或 **qa-p：** FAIL"
    return None


def check_bash(root, run, cmd):
    work = os.path.join(run, "work")
    why = env_problem(run)
    if why:
        return why
    cmd = cmd.strip()
    if any(cmd.split()[:len(p.split())] == p.split() for p in SHARED):
        why = review_guard.check_bash(cmd)
        if not why and cmd.startswith("gh") and any(re.match(r"--web|-[A-Za-z]*w", t) for t in shlex.split(cmd)):
            why = "不可以用 --web"
        return why
    script = SCRIPT.search(cmd)
    if not PLAIN.fullmatch(SCRIPT.sub("NFVIEW_UI_SCRIPT=x", cmd, count=1)):
        return "指令不可以有重新導向、管線、;、&、反引號、$、引號、展開字元或換行（NFVIEW_UI_SCRIPT 的值除外）。1 次執行 1 個指令"
    toks = SCRIPT.sub("NFVIEW_UI_SCRIPT=x", cmd, count=1).split(" ")
    if toks[0] == "tools/headless.sh":
        return check_player(root, work, toks[1:], script and script.group(1))
    if script:
        return "NFVIEW_UI_SCRIPT 只能給 tools/headless.sh env 用"
    if toks[0] in ("sha256sum", "ldd"):
        files = toks[1:]
        if not files or any(not t or t[0] in "-=" for t in files):
            return "sha256sum 與 ldd 只能接檔名"  # zsh expands =name to the path of a program
        paths = [os.path.join(root, t) for t in files]
        return None if all(inside(root, p) or inside(work, p) for p in paths) else OUTSIDE
    if toks[:3] == ["python3", "tools/issue.py", "comment"]:
        return check_comment(work, toks[3:])
    return "不在 qa-p 的指令清單。搜尋用 Grep，讀檔用 Read"


def check(root, run, inp):
    """The reason to deny, or None."""
    global review_guard
    import review_guard  # not at the top: a hook that fails to start denies nothing, main() turns this into a deny
    root, run = os.path.realpath(root), os.path.realpath(run)
    work = os.path.join(run, "work")
    tool, args = inp["tool_name"], inp.get("tool_input") or {}
    if tool == "Bash":
        return check_bash(root, run, args["command"]) if os.path.realpath(inp["cwd"]) == root else "目前目錄要是主 tree"
    if tool in ("Read", "Grep", "Glob"):
        return OUTSIDE if review_guard.check(root, inp) and review_guard.check(work, inp) else None
    if tool == "Write":
        if writable(work, args["file_path"]) or fake_login(run, args):
            return None
        return "Write 只能用絕對路徑寫 work 目錄（release 除外），與 2 個空的假登入檔"
    if tool in ("Edit", "MultiEdit", "NotebookEdit") or "command" in args:
        return "qa-p 不可以用這個工具"
    return None


def main():
    try:
        reason = check(sys.argv[1], sys.argv[2], json.loads(sys.stdin.buffer.read().decode("utf-8")))
    except BaseException as e:  # fail closed, also for SystemExit
        reason = f"檢查失敗（{type(e).__name__}）"
    if reason:
        out = {"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny",
                                      "permissionDecisionReason": f"qa_guard：{reason}"}}
        sys.stdout.buffer.write(json.dumps(out).encode("ascii"))


if __name__ == "__main__":
    main()
