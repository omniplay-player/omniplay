#!/usr/bin/env python3
"""Review queue from GitHub (decision 202). The queue is the open PRs that wait for a review, not a herdr prompt.

  python3 -I tools/pr_queue.py list
  python3 -I tools/pr_queue.py watch [--interval 300] [--once]   # prompts platform when the queue grows or a slot frees
  python3 -I tools/pr_queue.py ready-to-merge                     # PASS for the current head and CI of the head passed: "<PR> <head9>"
  python3 -I tools/pr_queue.py claim <PR> <slot>                  # slot: review, review-2, review-3, review-4
  python3 -I tools/pr_queue.py release <PR>                       # remove the review:* label

Waiting means: open, not draft, no conflict with main, every check of the head passed, no verdict for this head.
Order: blocks a release or marked urgent first, then by the time the CI passed.
A high-risk PR with no wt/lead-build/r<PR>.md is marked 等 lead. Set NF_REPO to change the repo."""
import argparse
import json
import os
import re
import subprocess
import sys
import time
import tomllib
from pathlib import Path, PurePosixPath

ROOT = Path(__file__).resolve().parent.parent
REPO = os.environ.get("NF_REPO", "omniplay-player/omniplay")
SLOTS = ("review", "review-2", "review-3", "review-4")
LEAD_DIR = Path(os.environ.get("PR_QUEUE_LEAD_DIR", ROOT.parent / "wt" / "lead-build"))
PLATFORM_PANE = "w1A:pC"
UTF8 = {"encoding": "utf-8", "errors": "replace"}
VERDICT = re.compile(r"\*\*Review：\*\* (PASS|FAIL)\s*\n\*\*Head：\*\* ([0-9a-f]{40})")
# Table of docs/process/autoflow.md section 4 point 4. Under src/ the file name may sit at any depth.
# The table row "new dependency or source" needs the content of the DEP_FILE files: see adds_dependency().
HIGH_RISK = re.compile(
    r"^(src/(?:.*/)?[^/]*(auth|login|cdm|license|msl|drm|decrypt)[^/]*"
    r"|src/platform/windows/(mfplay|mfcontent|mfnetflix)\.rs"
    r"|src/youtube_jsc\.rs"
    r"|src/playguard\.rs"
    r"|vendor/.*"
    r"|tools/nflease\.py"
    r"|tools/hooks/.*"
    r"|tools/(issue|review_run|patrol|release|agent_[^/]*)\.py"
    r"|\.github/workflows/.*)$", re.I)
DEP_FILE = re.compile(r"(^|/)(Cargo\.toml|Cargo\.lock|\.cargo/config(\.toml)?)$")
DEP_TABLES = ("dependencies", "build-dependencies", "dev-dependencies")
SOURCE_KEYS = ("git", "path", "registry", "branch", "rev", "tag")
CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"
CI_OK = {"SUCCESS", "SKIPPED", "NEUTRAL"}
FIELDS = "number,title,isDraft,mergeable,headRefOid,baseRefName,labels,body,files,statusCheckRollup,comments"


def gh(*a):
    """Run gh and return stdout. Tests replace this."""
    repo = [] if a[0] == "api" else ["-R", REPO]          # gh api has no -R: the path names the repo
    r = subprocess.run(["gh", *a, *repo], capture_output=True, **UTF8)
    if r.returncode != 0:
        raise RuntimeError(f"gh {' '.join(a[:3])}: {(r.stderr or r.stdout).strip()[:300]}")
    return r.stdout


def prompt(text):
    """Prompt platform. Tests replace this. Returns True when herdr accepted it."""
    try:
        r = subprocess.run(["herdr", "agent", "prompt", PLATFORM_PANE, text], capture_output=True, timeout=15)
    except (OSError, subprocess.TimeoutExpired) as e:
        print(f"pr_queue: prompt failed: {e}", file=sys.stderr)
        return False
    if r.returncode != 0:
        print(f"pr_queue: prompt failed (exit {r.returncode})", file=sys.stderr)
    return r.returncode == 0


def ci_passed_at(pr):
    """Time the last check finished, or None when a check is missing, running or failed."""
    checks = pr.get("statusCheckRollup") or []
    if not checks:
        return None
    last = ""
    for c in checks:
        if "state" in c and "conclusion" not in c:          # commit status
            if c["state"] != "SUCCESS":
                return None
            continue
        if c.get("status") != "COMPLETED" or c.get("conclusion") not in CI_OK:
            return None
        last = max(last, c.get("completedAt") or "")
    return last


def has_verdict(pr):
    return any((m := VERDICT.search(c.get("body", ""))) and m.group(2) == pr["headRefOid"]
               for c in pr.get("comments") or [])


def last_verdict(pr):
    """(verdict, head) of the last **Review：** comment, or (None, None)."""
    found = (None, None)
    for c in pr.get("comments") or []:
        m = VERDICT.search(c.get("body", ""))
        if m:
            found = (m.group(1), m.group(2))
    return found


def ready_to_merge(prs):
    """PRs ready for platform-merge: open, not draft, no merge:hold label, last verdict PASS for the current head, CI of the head passed."""
    out = []
    for pr in prs:
        verdict, head = last_verdict(pr)
        if "merge:hold" in label_names(pr) or pr.get("isDraft") or verdict != "PASS" or head != pr.get("headRefOid") or ci_passed_at(pr) is None:
            continue
        out.append((pr["number"], pr["headRefOid"][:9]))
    return sorted(out)


def label_names(pr):
    return {l["name"] for l in pr.get("labels") or []}


def linked_issue(pr):
    m = re.search(r"Closes #(\d+)", pr.get("body") or "")
    return int(m.group(1)) if m else None


def urgent_issues():
    """Numbers of open issues marked agent:urgent or release-blocker."""
    out = set()
    for lab in ("agent:urgent", "release-blocker"):
        out |= {i["number"] for i in json.loads(gh("issue", "list", "--label", lab, "--state", "open", "--json", "number", "--limit", "100"))}
    return out


def dependencies(doc):
    """{(package, source)} of the dependency tables of a parsed Cargo.toml, the [target.*] and [workspace] ones included.
    source holds the SOURCE_KEYS of the entry; it is empty for crates.io. The version is not part of it."""
    return {(spec.get("package", name), tuple((k, spec[k]) for k in SOURCE_KEYS if k in spec))
            for table in (doc, doc.get("workspace", {}), *doc.get("target", {}).values())
            for key in DEP_TABLES
            for name, spec in ((n, s if isinstance(s, dict) else {}) for n, s in table.get(key, {}).items())}


def member_names(pr, lock_path, read_head):
    """Package names of the workspace that owns this Cargo.lock: its own package, and the members whose Cargo.toml
    is in the PR. A member that is new in the lock but not in the PR is not found, so lead looks at it."""
    root = PurePosixPath(lock_path).parent
    doc = read_head(str(root / "Cargo.toml"))
    names = {doc.get("package", {}).get("name")}
    globs = [root / g for g in doc.get("workspace", {}).get("members", [])]
    for f in (PurePosixPath(f["path"]) for f in pr["files"]):
        if f.name == "Cargo.toml" and any(len(f.parent.parts) == len(g.parts) and f.parent.match(str(g)) for g in globs):
            names.add(read_head(str(f)).get("package", {}).get("name"))
    return names


def adds_dependency(pr, path):
    """True when the PR adds a package or changes where a package comes from. path matches DEP_FILE:
    - Cargo.toml: a new package, a new source of a known package, or a change of [patch] or [replace].
    - Cargo.lock: a new package that is not from crates.io and is not a workspace member.
    - .cargo/config.toml: a change of [patch], [source] or [registries].
    A new version from the same source is not a new dependency.
    True also when a file cannot be read (e.g. a new Cargo.toml), so that lead looks at it."""
    def read(ref, path=path):
        return tomllib.loads(gh("api", "-H", "Accept: application/vnd.github.raw", f"repos/{REPO}/contents/{path}?ref={ref}"))

    def read_or_none(ref):
        try:
            return read(ref)
        except RuntimeError as e:
            if "HTTP 404" in str(e):
                return None
            raise

    def changed(head, base, tables):
        return any(head.get(t) != base.get(t) for t in tables)

    try:
        head_ref, base_ref = pr["headRefOid"], pr.get("baseRefName") or "main"
        name = path.rsplit("/", 1)[-1]
        if name == "Cargo.toml":
            head, base = read(head_ref), read(base_ref)
            return bool(dependencies(head) - dependencies(base)) or changed(head, base, ("patch", "replace"))
        if name == "Cargo.lock":
            head, base = ({(p["name"], p.get("source")) for p in read(ref).get("package", [])} for ref in (head_ref, base_ref))
            new = {(n, src) for n, src in head - base if src != CRATES_IO}
            return any(src for _, src in new) or (
                bool(new) and not {n for n, _ in new} <= member_names(pr, path, lambda p: read(head_ref, p)))
        head, base = read_or_none(head_ref), read_or_none(base_ref)     # a new or deleted config is normal
        if head is None and base is None:
            raise RuntimeError("not in head or base")
        return changed(head or {}, base or {}, ("patch", "source", "registries"))
    except (RuntimeError, tomllib.TOMLDecodeError, AttributeError, KeyError, TypeError) as e:
        print(f"pr_queue: PR #{pr['number']} {path} not read, taken as high risk: {e!r}", file=sys.stderr)
        return True


def is_high_risk(pr):
    paths = [f["path"] for f in pr.get("files") or []]
    return (any(HIGH_RISK.match(p) for p in paths)
            or any(adds_dependency(pr, p) for p in paths if DEP_FILE.search(p)))


def waiting(prs, urgent=frozenset(), lead_dir=None):
    """The waiting PRs in order, each as a dict with number, title, urgent, wait_lead, ci_at, slot."""
    lead_dir = LEAD_DIR if lead_dir is None else Path(lead_dir)
    out = []
    for pr in prs:
        if pr.get("isDraft") or pr.get("mergeable") != "MERGEABLE":
            continue
        at = ci_passed_at(pr)
        if at is None or has_verdict(pr):
            continue
        labels = label_names(pr)
        hot = bool(labels & {"agent:urgent", "release-blocker"}) or linked_issue(pr) in urgent
        slot = next((l.split(":", 1)[1] for l in sorted(labels) if l.startswith("review:")), None)
        out.append({"number": pr["number"], "title": pr.get("title", ""), "urgent": hot, "ci_at": at, "slot": slot,
                    "wait_lead": not (lead_dir / f"r{pr['number']}.md").exists() and is_high_risk(pr)})
    out.sort(key=lambda p: (not p["urgent"], p["ci_at"], p["number"]))
    return out


def fetch_open():
    return json.loads(gh("pr", "list", "--state", "open", "--json", FIELDS, "--limit", "100"))


def free_slots(prs):
    used = {l["name"].split(":", 1)[1] for pr in prs for l in pr.get("labels") or [] if l["name"].startswith("review:")}
    return [s for s in SLOTS if s not in used]


def fmt(p):
    tags = (["急"] if p["urgent"] else []) + (["等 lead"] if p["wait_lead"] else []) + ([f"review:{p['slot']}"] if p["slot"] else [])
    return f"#{p['number']}\t{p['ci_at']}\t{p['title']}" + (f"\t[{' '.join(tags)}]" if tags else "")


def c_list(a):
    for p in waiting(fetch_open(), urgent_issues()):
        print(fmt(p))
    return 0


def watch_step(seen, prev_free, prs, urgent=frozenset(), lead_dir=None):
    """One check. Returns (text or None, seen, free count). text is set only when platform needs a prompt:
    a new waiting PR that no one claimed, or a slot freed while a PR waits."""
    queue = [p for p in waiting(prs, urgent, lead_dir) if not p["slot"]]
    nums = {p["number"] for p in queue}
    free = len(free_slots(prs))
    new = sorted(nums - seen)
    text = None
    if queue and (new or (prev_free is not None and free > prev_free)):
        why = f"新的待審 PR {', '.join('#%d' % n for n in new)}" if new else "有審查名額空出來"
        text = f"待審佇列：{why}。待審共 {len(queue)} 個，空名額 {free}。請執行 tools/pr_queue.py list"
    return text, nums, free


def c_ready_to_merge(a):
    for n, head in ready_to_merge(fetch_open()):
        print(f"{n} {head}")
    return 0


def c_watch(a, sleep=time.sleep):
    seen, free = set(), None
    while True:
        try:
            text, nseen, nfree = watch_step(seen, free, fetch_open(), urgent_issues())
        except (RuntimeError, ValueError) as e:
            print(f"pr_queue: check failed: {e}", file=sys.stderr)
        else:
            if text is None or prompt(text):       # a failed prompt is tried again at the next check
                seen, free = nseen, nfree
        if a.once:
            return 0
        sleep(a.interval)


def pr_labels(n):
    return json.loads(gh("pr", "view", str(n), "--json", "labels"))["labels"]


def c_claim(a):
    if a.slot not in SLOTS:
        print(f"pr_queue: slot must be one of {', '.join(SLOTS)}", file=sys.stderr)
        return 2
    have = [l["name"] for l in pr_labels(a.pr) if l["name"].startswith("review:")]
    if have:
        print(f"pr_queue: PR #{a.pr} is already claimed ({', '.join(have)})", file=sys.stderr)
        return 1
    gh("label", "create", f"review:{a.slot}", "--color", "fbca04", "--force")
    gh("pr", "edit", str(a.pr), "--add-label", f"review:{a.slot}")
    print(f"PR #{a.pr} claimed by {a.slot}")
    return 0


def c_release(a):
    have = [l["name"] for l in pr_labels(a.pr) if l["name"].startswith("review:")]
    if have:
        gh("pr", "edit", str(a.pr), *[x for h in have for x in ("--remove-label", h)])
    print(f"PR #{a.pr} released ({', '.join(have) or 'no label'})")
    return 0


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    sub.add_parser("list").set_defaults(f=c_list)
    sub.add_parser("ready-to-merge").set_defaults(f=c_ready_to_merge)
    w = sub.add_parser("watch")
    w.add_argument("--interval", type=int, default=300)
    w.add_argument("--once", action="store_true")
    w.set_defaults(f=c_watch)
    c = sub.add_parser("claim")
    c.add_argument("pr", type=int)
    c.add_argument("slot")
    c.set_defaults(f=c_claim)
    r = sub.add_parser("release")
    r.add_argument("pr", type=int)
    r.set_defaults(f=c_release)
    a = p.parse_args(argv)
    try:
        return a.f(a)
    except RuntimeError as e:
        print(f"pr_queue: {e}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
