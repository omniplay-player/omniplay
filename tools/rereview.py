#!/usr/bin/env python3
"""Compare the old and new head of a PR after the author merged main (docs/process/autoflow.md 4.1).

  rereview.py <PR> [--old-head <sha>]

The old head defaults to the `**Head：**` of the last review verdict on the PR. The new head is the PR's
current head. The base of each is `git merge-base <head> origin/main`. Runs
`git range-diff <old base>..<old head> <new base>..<new head>` and prints

  rereview pr=<N> kind=<main-only|author-change>

main-only: every commit of the author has the same patch; only merge commits and main's commits came in.
author-change: a commit of the author changed (or was added or dropped). Then the changed files follow.
Merge commits get their conflict resolution listed (`git show --remerge-diff`, `-` if there is none), so
platform can tell a mechanical conflict (decision 107). It writes no verdict: platform sends it with
`issue.py review`.
"""
import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def die(msg):
    print(f"rereview.py: {msg}", file=sys.stderr)
    sys.exit(1)


def git(*a, check=True, cwd=None):
    r = subprocess.run(["git", *a], cwd=cwd or ROOT, capture_output=True, text=True, encoding="utf-8")
    if check and r.returncode != 0:
        die(f"git {' '.join(a[:3])}: {(r.stderr or r.stdout).strip()[:300]}")
    return r.stdout


def gh_pr(pr):
    r = subprocess.run(["gh", "pr", "view", str(pr), "--json", "comments,headRefOid", "-R", "omniplay-player/omniplay"],
                       capture_output=True, text=True, encoding="utf-8", cwd=ROOT)
    if r.returncode != 0:
        die(f"gh pr view {pr}: {r.stderr.strip()[:300]}")
    return json.loads(r.stdout)


def last_reviewed_head(comments):
    for c in reversed(comments):
        m = re.search(r"\*\*Head：\*\*\s*([0-9a-f]{7,40})", c["body"])
        if m and "**Review：**" in c["body"]:
            return m.group(1)
    return None


def base_of(head, main):
    return git("merge-base", head, main).strip()


def own_commits(base, head):
    """Commits of the author: the non-merge ones between base and head."""
    return git("rev-list", "--no-merges", "--reverse", f"{base}..{head}").split()


def classify(old_base, old_head, new_base, new_head):
    """('main-only' | 'author-change', range-diff text, changed files)."""
    rd = git("range-diff", "--no-color", f"{old_base}..{old_head}", f"{new_base}..{new_head}")
    pairs = [m.groups() for m in map(re.compile(r"^\s*(?:\d+|-):\s+(\S+)\s+([=!<>])\s+(?:\d+|-):\s+(\S+)").match,
                                    rd.splitlines()) if m]
    changed = [p for p in pairs if p[1] != "="]
    same = bool(pairs) and not changed
    # range-diff skips merge commits itself, so equal patches on both sides are the whole story.
    if not pairs and not own_commits(old_base, old_head) and not own_commits(new_base, new_head):
        same = True
    files = set()
    for old_c, _mark, new_c in changed:
        for c in (old_c, new_c):
            if re.fullmatch(r"[0-9a-f]{7,40}", c):
                files.update(git("diff-tree", "--no-commit-id", "--name-only", "-r", "--root", c).split())
    return ("main-only" if same else "author-change"), rd, sorted(files)


def merges(old, new, main):
    """Merge commits new in the new head (not in the old head, not in main)."""
    return git("rev-list", "--merges", "--reverse", new, f"^{old}", f"^{main}").split()


def remerge(commit):
    r = subprocess.run(["git", "show", "--remerge-diff", "--format=", commit], cwd=ROOT,
                       capture_output=True, text=True, encoding="utf-8")
    out = r.stdout.strip() if r.returncode == 0 else ""
    return out or "-"


def merge_lines(m):
    """Output lines for one merge commit; a non-empty remerge-diff adds 1 warning line."""
    lines = [f"  {m[:9]} {git('log', '-1', '--format=%s', m).strip()}"]
    diff = remerge(m)
    if diff != "-":
        lines.append(f"  WARNING: merge commit {m[:9]} has manual conflict resolution; review these hunks.")
    lines.extend("    " + l for l in diff.splitlines())
    return lines


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("pr", type=int)
    p.add_argument("--old-head")
    p.add_argument("--new-head", help="default: the head of the PR")
    p.add_argument("--main", default="origin/main")
    a = p.parse_args()
    old, new = a.old_head, a.new_head
    if not old or not new:
        d = gh_pr(a.pr)
        new = new or d["headRefOid"]
        old = old or last_reviewed_head(d["comments"])
    if not old:
        die(f"PR #{a.pr} has no review verdict with a Head; give --old-head")
    git("fetch", "-q", "origin", check=False)
    old = git("rev-parse", old).strip()
    new = git("rev-parse", new).strip()
    kind, rd, files = classify(base_of(old, a.main), old, base_of(new, a.main), new)
    print(f"rereview pr={a.pr} kind={kind}")
    print(f"old={old[:9]} new={new[:9]}")
    if kind == "author-change":
        print("changed files:")
        for f in files:
            print(f"  {f}")
    print("merge commits:")
    ms = merges(old, new, a.main)
    if not ms:
        print("  -")
    for m in ms:
        print("\n".join(merge_lines(m)))
    print("range-diff:")
    print(rd.rstrip() or "(empty)")


if __name__ == "__main__":
    main()
