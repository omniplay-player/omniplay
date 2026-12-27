#!/usr/bin/env python3
"""Tests of tools/pr_queue.py and the notify() exit code check of tools/issue.py (decision 202).
Fake gh output, fake clock and fake herdr: nothing reaches GitHub or a pane.

  python3 -B tools/test_pr_queue.py"""
import contextlib
import importlib.util
import io
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

ROOT = Path(__file__).resolve().parent.parent


def load(name):
    spec = importlib.util.spec_from_file_location(name, ROOT / f"tools/{name}.py")
    m = importlib.util.module_from_spec(spec)
    sys.path.insert(0, str(ROOT / "tools/hooks"))
    spec.loader.exec_module(m)
    return m


pq = load("pr_queue")
issue = load("issue")
H1, H2 = "a" * 40, "b" * 40


def check(at="2026-12-25T01:00:00Z", conclusion="SUCCESS", status="COMPLETED"):
    return {"status": status, "conclusion": conclusion, "completedAt": at}


def pr(n, **kw):
    d = {"number": n, "title": f"t{n}", "isDraft": False, "mergeable": "MERGEABLE", "headRefOid": H1, "labels": [],
         "body": f"Closes #{n + 1000}", "files": [{"path": "src/lib.rs"}], "statusCheckRollup": [check()], "comments": []}
    d.update(kw)
    return d


def verdict(head, v="PASS"):
    return {"body": f"【review】\n\n**Review：** {v}\n**Head：** {head}\n\nok"}


def lab(*names):
    return [{"name": n} for n in names]


class ReadyToMerge(unittest.TestCase):
    def test_four_kinds(self):
        prs = [pr(1, comments=[verdict(H1)]),                                   # PASS, same head: listed
               pr(2, comments=[verdict(H2)]),                                   # PASS for another head
               pr(3, comments=[verdict(H1, "FAIL")]),                           # FAIL
               pr(4, comments=[verdict(H1)], statusCheckRollup=[check(conclusion="FAILURE")]),  # CI failed
               pr(5, comments=[verdict(H1, "FAIL"), verdict(H1)]),              # last verdict wins
               pr(6, comments=[verdict(H1), verdict(H1, "FAIL")]),
               pr(7, comments=[verdict(H1)], isDraft=True)]
        self.assertEqual(pq.ready_to_merge(prs), [(1, "aaaaaaaaa"), (5, "aaaaaaaaa")])

    def test_merge_hold_label_is_skipped(self):
        prs = [pr(1, comments=[verdict(H1)], labels=lab("merge:hold")), pr(2, comments=[verdict(H1)])]
        self.assertEqual(pq.ready_to_merge(prs), [(2, "aaaaaaaaa")])

    def test_command_prints_number_and_head9(self):
        pq_gh = pq.gh
        pq.gh = lambda *a: json.dumps([pr(1, comments=[verdict(H1)]), pr(2)])
        try:
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                self.assertEqual(pq.main(["ready-to-merge"]), 0)
        finally:
            pq.gh = pq_gh
        self.assertEqual(out.getvalue(), "1 aaaaaaaaa\n")


class Waiting(unittest.TestCase):
    def nums(self, prs, **kw):
        with tempfile.TemporaryDirectory() as d:
            return [p["number"] for p in pq.waiting(prs, lead_dir=d, **kw)]

    def test_filters(self):
        prs = [pr(1), pr(2, isDraft=True), pr(3, mergeable="CONFLICTING"), pr(4, mergeable="UNKNOWN"),
               pr(5, statusCheckRollup=[check(), check(conclusion="FAILURE")]),
               pr(6, statusCheckRollup=[check(), check(status="IN_PROGRESS", conclusion="")]),
               pr(7, statusCheckRollup=[]),
               pr(8, comments=[verdict(H1)]),
               pr(9, comments=[verdict(H2, "FAIL")]),          # verdict for an older head: waits again
               pr(10, statusCheckRollup=[check(), {"state": "PENDING"}])]
        self.assertEqual(self.nums(prs), [1, 9])

    def test_order(self):
        prs = [pr(1, statusCheckRollup=[check("2026-12-25T03:00:00Z")]),
               pr(2, statusCheckRollup=[check("2026-12-25T02:00:00Z")]),
               pr(3, statusCheckRollup=[check("2026-12-25T05:00:00Z")], labels=lab("release-blocker")),
               pr(4, statusCheckRollup=[check("2026-12-25T06:00:00Z")])]
        self.assertEqual(self.nums(prs, urgent={1004}), [3, 4, 2, 1])   # urgent (label or issue) by CI time, then the rest

    def test_wait_lead(self):
        prs = [pr(1, files=[{"path": "src/cdm_host.rs"}]), pr(2, files=[{"path": "tools/hooks/x.py"}]), pr(3)]
        with tempfile.TemporaryDirectory() as d:
            (Path(d) / "r2.md").write_text("x", encoding="utf-8")
            got = {p["number"]: p["wait_lead"] for p in pq.waiting(prs, lead_dir=d)}
        self.assertEqual(got, {1: True, 2: False, 3: False})


class HighRisk(unittest.TestCase):
    def risk(self, path):
        return pq.is_high_risk({"files": [{"path": path}]})

    def test_table_rows(self):
        for path in ("src/bin/omniplay/commands/login.rs",  # auth, login
                     "src/platform/linux/refresh_auth.rs",
                     "src/hls/cdm_session.rs",  # cdm, license, msl, drm, decrypt
                     "src/platform/license_store.rs",
                     "src/netflix/msl_keys.rs",
                     "src/platform/linux/drm.rs",
                     "src/hls/decrypt.rs",
                     "src/platform/windows/mfplay.rs",
                     "src/platform/windows/mfcontent.rs",
                     "src/platform/windows/mfnetflix.rs",
                     "src/youtube_jsc.rs",
                     "src/playguard.rs",
                     "vendor/boa/src/lib.rs",
                     "tools/nflease.py",
                     "tools/hooks/rm_guard.py",
                     "tools/issue.py",  # workflow tools
                     "tools/claude_run.py",
                     "tools/review_run.py",
                     "tools/qa_run.py",
                     "tools/swe_run.py",
                     "tools/draft_run.py",
                     "tools/cred_browser.py",  # logged-in test browsers
                     "tools/patrol.py",
                     "tools/agent_tab.py",
                     "tools/agent_close.py",
                     "tools/release.py",
                     ".github/workflows/ci.yml"):
            self.assertTrue(self.risk(path), path)

    def test_not_risky(self):
        for path in ("src/lib.rs", "src/platform/windows/mfdash.rs", "src/bin/omniplay/commands/browse.rs",
                     "docs/auth/spec.md", "tools/test_issue.py", "tools/pr_queue.py"):
            self.assertFalse(self.risk(path), path)


class NewDependency(unittest.TestCase):
    BASE = '[package]\nversion = "1.0.0"\n[dependencies]\nurl = "2"\n[target.\'cfg(unix)\'.dependencies]\nlibc = "0.2"\n'

    def risk(self, head, base=BASE):
        def fake(*a):
            self.assertEqual(a[0], "api")
            text = {H1: head, "main": base}[a[-1].rsplit("?ref=", 1)[1]]
            if text is None:
                raise RuntimeError("HTTP 404")
            return text
        with mock.patch.object(pq, "gh", fake), contextlib.redirect_stderr(io.StringIO()):
            return pq.is_high_risk(pr(1, files=[{"path": "Cargo.toml"}]))

    def test_new_package(self):
        for add in ('[build-dependencies]\ncc = "1"\n', '[dev-dependencies]\ncc = "1"\n',
                    '[target.\'cfg(windows)\'.dependencies]\nwindows = { version = "0.62" }\n'):
            self.assertTrue(self.risk(self.BASE + add), add)
        self.assertTrue(self.risk(self.BASE.replace('url = "2"', 'url = "2"\nrand = "0.8"')))
        self.assertTrue(self.risk(self.BASE.replace('url = "2"', 'url = { package = "evil", version = "2" }')))

    def test_no_new_package(self):
        self.assertFalse(self.risk(self.BASE))
        self.assertFalse(self.risk(self.BASE.replace("1.0.0", "1.1.0").replace('"2"', '{ version = "2.5", features = ["x"] }')))
        self.assertFalse(self.risk(self.BASE.replace('url = "2"\n', "")))

    def test_unreadable_is_high_risk(self):
        self.assertTrue(self.risk(self.BASE, base=None))
        self.assertTrue(self.risk("not toml ["))

    def files_risk(self, head, base, changed=None):
        """head and base map path to text. changed is the file list of the PR (default: every path)."""
        def fake(*a):
            path, ref = a[-1].split("/contents/", 1)[1].rsplit("?ref=", 1)
            text = {H1: head, "main": base}[ref].get(path)
            if text is None:
                raise RuntimeError("gh api: Not Found (HTTP 404)")
            return text
        paths = changed or sorted(head.keys() | base.keys())
        with mock.patch.object(pq, "gh", fake), contextlib.redirect_stderr(io.StringIO()):
            return pq.is_high_risk(pr(1, files=[{"path": p} for p in paths]))

    def test_source_change(self):
        url = 'url = "2"'
        for spec in ('git = "https://x/url"', 'path = "../url"', 'version = "2", registry = "mine"'):
            self.assertTrue(self.risk(self.BASE.replace(url, "url = { %s }" % spec)), spec)
        git = self.BASE.replace(url, 'url = { git = "https://x/url", %s }')
        for key in ("branch", "rev", "tag"):
            old, new = f'{key} = "a"', f'{key} = "b"'
            self.assertTrue(self.risk(git % new, base=git % old), new)
            self.assertFalse(self.risk(git % old, base=git % old), old)
        self.assertTrue(self.risk(self.BASE, base=git % 'rev = "a"'))                 # back to crates.io is a change too
        self.assertTrue(self.risk(self.BASE.replace('libc = "0.2"', 'libc = { git = "https://x/libc" }')))   # [target.*]
        self.assertTrue(self.risk(self.BASE + '[workspace.dependencies]\nrand = "0.8"\n'))
        self.assertTrue(self.risk(self.BASE + '[patch.crates-io]\nurl = { path = "../url" }\n'))

    def test_source_change_with_same_package_in_other_table(self):
        base = self.BASE + '[dev-dependencies]\nurl = { git = "https://x/url", rev = "a" }\n'
        self.assertTrue(self.risk(self.BASE + '[dev-dependencies]\nurl = "2"\n', base=base))
        self.assertFalse(self.risk(base.replace('url = "2"', 'url = "2.5"'), base=base))
        base = self.BASE + '[target.\'cfg(windows)\'.dependencies]\nlibc = { git = "https://x/libc" }\n'
        self.assertTrue(self.risk(base.replace('{ git = "https://x/libc" }', '"0.2"'), base=base))      # 2 [target.*] tables

    @staticmethod
    def lock(*pkgs):
        return "version = 4\n" + "".join(
            f'[[package]]\nname = "{n}"\nversion = "{v}"\n' + (f'source = "{src}"\n' if src else "") for n, v, src in pkgs)

    def lock_risk(self, head, base):
        toml = {"Cargo.toml": '[package]\nname = "app"\n'}
        return self.files_risk({**toml, "Cargo.lock": self.lock(*head)}, {**toml, "Cargo.lock": self.lock(*base)}, ["Cargo.lock"])

    def test_lock(self):
        io_, mine, git = pq.CRATES_IO, "registry+https://mine/index", "git+https://x/url?rev=a#a"
        base = [("app", "1.0.0", None), ("url", "2.0.0", io_), ("own", "1.0.0", mine)]
        for add in (("evil", "1.0.0", mine), ("evil", "1.0.0", git), ("evil", "1.0.0", None),
                    ("url", "2.0.0", git), ("url", "2.0.0", None)):
            self.assertTrue(self.lock_risk([*base, add], base), add)
        moved = ("url", "2.0.0", "git+https://x/url?branch=a#b")                      # only the commit differs
        self.assertTrue(self.lock_risk([moved], [("url", "2.0.0", "git+https://x/url?branch=a#a")]))
        self.assertFalse(self.lock_risk([*base, ("idna", "1.0.0", io_)], base))       # indirect package from crates.io
        self.assertFalse(self.lock_risk([("app", "1.1.0", None), ("url", "2.1.0", io_), ("own", "1.1.0", mine)], base))
        self.assertFalse(self.lock_risk([("app", "1.0.0", None)], [("old", "1.0.0", None)]))   # the root package itself

    def test_lock_workspace_member(self):
        root = '[package]\nname = "app"\n[workspace]\nmembers = ["crates/*"]\n'
        old, new = '[package]\nname = "old"\n', '[package]\nname = "new"\n'
        base = {"Cargo.toml": root, "Cargo.lock": self.lock(("app", "1", None), ("old", "1", None)),
                "crates/a/Cargo.toml": old, "other/a/Cargo.toml": old}
        head = {**base, "Cargo.lock": self.lock(("app", "1", None), ("new", "1", None))}
        self.assertFalse(self.files_risk({**head, "crates/a/Cargo.toml": new}, base))
        self.assertTrue(self.files_risk({**head, "other/a/Cargo.toml": new}, base))   # not a member
        self.assertTrue(self.files_risk({**head, "crates/a/Cargo.toml": new}, base, ["Cargo.lock"]))   # member's file not in the PR

    def test_cargo_config(self):
        build, patch = '[build]\njobs = 4\n', '[patch.crates-io]\nurl = { path = "x" }\n'
        source, registries = '[source.crates-io]\nreplace-with = "x"\n', '[registries.x]\nindex = "https://x"\n'
        for path in (".cargo/config.toml", "tools/macos/probe/.cargo/config.toml", ".cargo/config"):
            for text in (build, patch, source, registries):
                self.assertTrue(self.files_risk({path: text}, {}), text)              # new file
                self.assertTrue(self.files_risk({}, {path: text}), text)              # deleted file
                self.assertTrue(self.files_risk({path: "[env]\n" + text}, {path: "[env]\n"}), text)

    def test_odd_shape_is_high_risk(self):
        self.assertTrue(self.risk("dependencies = 3"))
        self.assertTrue(self.risk(self.BASE.replace('"2"', "{ git = [] }")))

    def test_gh_api_has_no_repo_flag(self):
        done = subprocess.CompletedProcess([], 0, "", "")
        with mock.patch.object(pq.subprocess, "run", return_value=done) as run:
            pq.gh("api", "x")
            pq.gh("pr", "list")
        self.assertEqual([c.args[0] for c in run.call_args_list], [["gh", "api", "x"], ["gh", "pr", "list", "-R", pq.REPO]])


class Claim(unittest.TestCase):
    def run_claim(self, labels, slot="review-2"):
        calls = []

        def fake(*a):
            calls.append(a)
            return json.dumps({"labels": lab(*labels)})
        err = io.StringIO()
        with mock.patch.object(pq, "gh", fake), contextlib.redirect_stderr(err), contextlib.redirect_stdout(io.StringIO()):
            rc = pq.main(["claim", "7", slot])
        return rc, calls

    def test_free(self):
        rc, calls = self.run_claim(["role:review"])
        self.assertEqual(rc, 0)
        self.assertIn(("pr", "edit", "7", "--add-label", "review:review-2"), calls)

    def test_taken(self):
        rc, calls = self.run_claim(["review:review"])
        self.assertNotEqual(rc, 0)
        self.assertFalse([c for c in calls if "edit" in c])

    def test_bad_slot(self):
        rc, calls = self.run_claim([], "review-9")
        self.assertNotEqual(rc, 0)
        self.assertEqual(calls, [])

    def test_release(self):
        calls = []
        fake = lambda *a: calls.append(a) or json.dumps({"labels": lab("review:review-3", "role:review")})
        with mock.patch.object(pq, "gh", fake), contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(pq.main(["release", "7"]), 0)
        self.assertIn(("pr", "edit", "7", "--remove-label", "review:review-3"), calls)


class Watch(unittest.TestCase):
    def test_step(self):
        q = [pr(1)]
        text, seen, free = pq.watch_step(set(), None, q)
        self.assertIn("#1", text)
        self.assertEqual((seen, free), ({1}, 4))
        self.assertIsNone(pq.watch_step(seen, free, q)[0])                       # no change
        q2 = [pr(1), pr(2)]
        text, seen, free = pq.watch_step(seen, free, q2)
        self.assertIn("#2", text)
        self.assertNotIn("#1", text.split("。")[0])
        # a claimed PR takes a slot and leaves the queue; no prompt
        q3 = [pr(1, labels=lab("review:review")), pr(2)]
        text, seen, free = pq.watch_step(seen, free, q3)
        self.assertIsNone(text)
        self.assertEqual(free, 3)
        # the slot frees while PR 2 still waits: prompt once
        text, seen, free = pq.watch_step(seen, free, [pr(2)])
        self.assertIn("名額", text)
        self.assertIsNone(pq.watch_step(seen, free, [pr(2)])[0])
        # slot frees but nothing waits: no prompt
        self.assertIsNone(pq.watch_step(seen, 3, [])[0])

    def test_loop(self):
        states = [[pr(1)], [pr(1)], [pr(1)], [pr(1), pr(2)], [pr(1), pr(2)]]
        sent, slept = [], []
        it = iter(states)

        def fake_gh(*a):
            if a[0] == "issue":
                return "[]"
            return json.dumps(next(it))
        n = {"i": 0}

        def fake_sleep(s):
            slept.append(s)
            n["i"] += 1
            if n["i"] >= len(states) - 1:
                raise StopIteration
        with mock.patch.object(pq, "gh", fake_gh), mock.patch.object(pq, "prompt", lambda t: sent.append(t) or True):
            with self.assertRaises(StopIteration):
                pq.c_watch(SimpleNamespace(interval=300, once=False), sleep=fake_sleep)
        self.assertEqual(len(sent), 2)             # first sight of #1, then #2
        self.assertEqual(set(slept), {300})

    def test_prompt_failure_retried(self):
        results = iter([False, True])
        sent = []
        with mock.patch.object(pq, "gh", lambda *a: "[]" if a[0] == "issue" else json.dumps([pr(1)])), \
                mock.patch.object(pq, "prompt", lambda t: sent.append(t) or next(results)):
            sleeps = []

            def fake_sleep(s):
                sleeps.append(s)
                if len(sleeps) >= 3:
                    raise StopIteration
            with self.assertRaises(StopIteration):
                pq.c_watch(SimpleNamespace(interval=1, once=False), sleep=fake_sleep)
        self.assertEqual(len(sent), 2)


class Notify(unittest.TestCase):
    def run_notify(self, rc):
        out, err = io.StringIO(), io.StringIO()
        fake = subprocess.CompletedProcess([], rc, "", "no such workspace")
        with mock.patch.object(issue.subprocess, "run", return_value=fake), \
                contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            ok = issue.notify("platform", "x")
        return ok, out.getvalue(), err.getvalue()

    def test_fail(self):
        ok, out, err = self.run_notify(1)
        self.assertFalse(ok)
        self.assertNotIn("notified", out)
        self.assertIn("NOTIFY FAILED", err)

    def test_ok(self):
        ok, out, err = self.run_notify(0)
        self.assertTrue(ok)
        self.assertIn("notified platform", out)

    def test_missing_herdr(self):
        out, err = io.StringIO(), io.StringIO()
        with mock.patch.object(issue.subprocess, "run", side_effect=FileNotFoundError("herdr")), \
                contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            self.assertFalse(issue.notify("platform", "x"))
        self.assertNotIn("notified", out.getvalue())

    def test_pr_still_succeeds(self):
        """c_pr only calls notify(); a False result must not raise or exit."""
        src = (ROOT / "tools/issue.py").read_text(encoding="utf-8")
        self.assertIn("        notify(a.notify, f\"issue #{a.n}（{task}）PR #{pr} 已送審。", src)
        self.assertNotIn("if not notify(", src)


if __name__ == "__main__":
    unittest.main()
