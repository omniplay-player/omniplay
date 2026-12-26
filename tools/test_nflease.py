#!/usr/bin/env python3
"""Tests of tools/nflease.py (REQ-MSV-030, 031). Plays nothing: the "playback" is a fake Python
program that prints the license lines. Uses a temporary NF_LEASE_DIR (never ~/.local/state/nfplay)
and a fake herdr (HERDR_BIN_PATH) that writes its arguments to a file.

  NF_LEASE_DIR=$(mktemp -d) python3 -I tools/test_nflease.py

`Home` (TD-NFLEASE-WIN) runs both ends on one machine: a fake ssh runs the home side of the tool with
its own temporary directory. It runs on Linux and Windows; the other classes are for lead's Linux
machine and are skipped on Windows.

Compatibility (REQ-MSV-031): `Compat` runs the same Netflix steps with the tool before M4
(`git show 3dcadcc2:tools/nflease.py`) and with this one, and compares the output (times, pids
and paths replaced). It is skipped when git cannot show that file."""
import contextlib
import json
import os
import re
import shlex
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

WIN = sys.platform == "win32"
LINUX_ONLY = unittest.skipIf(WIN, "the side of lead's Linux machine (flock, /proc, sh)")
ROOT = Path(__file__).resolve().parent.parent
TOOL = ROOT / "tools/nflease.py"
BASE = "3dcadcc2"  # main before M4
REAL = (Path.home() / ".local/state/nfplay").resolve()
TOP = Path(os.environ.get("NF_LEASE_DIR") or tempfile.mkdtemp(prefix="nflease-test-")).resolve()
if TOP == REAL or REAL in TOP.parents:
    sys.exit(f"refusing to use the real lease state {REAL}; set NF_LEASE_DIR to a temporary directory")
ROLES = json.loads((ROOT / "tools/hooks/roles.json").read_text(encoding="utf-8"))  # panes: only in roles.json
A, B, LEAD, COORD = ROLES["qa"], ROLES["platform"], ROLES["lead"], ROLES["coordinator"]
os.environ.pop("NF_ROLES_FILE", None)  # the expected panes are the repo's; RolesFile sets its own

FAKE_PLAY = """import sys
for w in sys.argv[1:]:
    print({"ok": "license ok: 3 usable key(s)", "dok": "[disney] license 1234 bytes (service certificate: no)",
           "aok": "[appletv] license 1234 bytes", "areq": "[appletv] license requested", "rel": "license released"}[w], file=sys.stderr, flush=True)
"""
FAKE_HERDR = """#!/bin/sh
printf '%s\\n' "$*" >> "$HERDR_LOG"
"""


class Env:
    """One temporary lease directory with a fake herdr and a fake player."""

    def __init__(self, name, gap="0", tool=TOOL):
        self.dir = TOP / name
        shutil.rmtree(self.dir, ignore_errors=True)
        (self.dir / "state").mkdir(parents=True)
        self.tool = tool
        (self.dir / "play.py").write_text(FAKE_PLAY)
        herdr = self.dir / "herdr"
        herdr.write_text(FAKE_HERDR)
        herdr.chmod(0o755)
        self.log = self.dir / "herdr.log"
        self.env = {**os.environ, "NF_LEASE_DIR": str(self.dir / "state"), "NF_LEASE_GAP": gap,
                    "HERDR_BIN_PATH": str(herdr), "HERDR_LOG": str(self.log)}
        self.env.pop("NF_LEASE_ADMIN", None)

    def run(self, *args, pane=A, admin=False):
        env = {**self.env, "HERDR_PANE_ID": pane}
        if admin:
            env["NF_LEASE_ADMIN"] = "1"
        r = subprocess.run([sys.executable, "-I", str(self.tool), *args], env=env, capture_output=True, text=True, timeout=60)
        return r.returncode, r.stdout, r.stderr

    def play(self, *words):
        return [sys.executable, "-I", str(self.dir / "play.py"), *words]

    def state(self, service="netflix"):
        f = self.dir / "state" / ("lease.json" if service == "netflix" else f"lease-{service}.json")
        return json.loads(f.read_text()) if f.exists() else {}

    def messages(self):
        return self.log.read_text(encoding="utf-8").splitlines() if self.log.exists() else []


@LINUX_ONLY
class Services(unittest.TestCase):
    """REQ-MSV-030: one lease per service; the leases of different services at the same time."""

    def test_two_services(self):
        e = Env("two")
        rc, out, _ = e.run("grant", "M4-A", A, admin=True)
        self.assertEqual(rc, 0, out)
        self.assertRegex(out, rf"^granted M4-A to {A} until \d\d:\d\d\n$")
        rc, out, _ = e.run("grant", "M4-B", B, "--service", "disney", admin=True)
        self.assertEqual(rc, 0, out)
        self.assertRegex(out, rf"^granted M4-B to {B} until \d\d:\d\d \(disney\)\n$")
        rc, out, _ = e.run("grant", "M4-C", B, admin=True)
        self.assertEqual(rc, 1)
        self.assertRegex(out, rf"^LEASE FAIL lease already held by M4-A {A} since ")
        rc, out, _ = e.run("grant", "M4-D", A, "--service", "disney", admin=True)
        self.assertEqual(rc, 1)
        self.assertIn(f"lease already held by M4-B {B}", out)
        rc, out, _ = e.run("status")
        self.assertEqual(rc, 0)
        lines = out.splitlines()
        self.assertRegex(lines[0], rf"^holder: M4-A {A} since .* expires \d\d:\d\d$")
        self.assertRegex(lines[1], rf"^disney holder: M4-B {B} since .* expires \d\d:\d\d$")
        self.assertEqual(lines[2:], ["appletv holder: none"], out)
        self.assertEqual(e.run("status", "--service", "disney")[1].splitlines(), lines[1:2])
        self.assertEqual(e.run("status", "--service", "netflix")[1].splitlines(), lines[:1])
        self.assertEqual(sorted(p.name for p in (e.dir / "state").glob("lease*.json")), ["lease-disney.json", "lease.json"])
        msgs = e.messages()
        self.assertTrue(msgs[0].startswith(f"agent prompt {A} NETFLIX 核准 M4-A"), msgs)
        self.assertNotIn("--service", msgs[0])
        self.assertTrue(msgs[1].startswith(f"agent prompt {B} DISNEY+ 核准 M4-B"), msgs)
        self.assertIn("nflease.py run --service disney --", msgs[1])
        self.assertIn("nflease.py return --service disney", msgs[1])

    def test_same_holder_both(self):
        e = Env("same")
        self.assertEqual(e.run("grant", "M4-A", A, admin=True)[0], 0)
        self.assertEqual(e.run("grant", "M4-B", A, "--service", "disney", admin=True)[0], 0)
        rc, out, err = e.run("run", "--service", "disney", "--", *e.play("dok", "rel"))
        self.assertEqual(rc, 0, out + err)
        rc, out, err = e.run("run", "--", *e.play("ok", "rel"))
        self.assertEqual(rc, 0, out + err)
        rc, out, _ = e.run("return", "--service", "disney")
        self.assertEqual((rc, out), (0, "returned M4-B\n"))
        self.assertIn("holder", e.state("netflix"))
        self.assertNotIn("holder", e.state("disney"))
        self.assertTrue(e.messages()[-1].startswith(f"agent prompt {LEAD} DISNEY+ 歸還 M4-B"))

    def test_service_option(self):
        e = Env("opt")
        for args in (["status", "--service", "hulu"], ["grant", "T", A, "--service"], ["run", "--service", "x", "--", "true"]):
            with self.subTest(args=args):
                rc, out, _ = e.run(*args, admin=True)
                self.assertEqual(rc, 1)
                self.assertEqual(out, "LEASE FAIL --service needs one of: netflix, disney, appletv\n")
        # `--service` after `--` belongs to the command, not to nflease.py
        self.assertEqual(e.run("grant", "T", A, admin=True)[0], 0)
        rc, out, err = e.run("run", "--", sys.executable, "-c", "import sys; print(sys.argv[1:])", "--service", "disney")
        self.assertEqual(rc, 0, out + err)
        self.assertEqual(out, "['--service', 'disney']\n")

    def test_lead_only(self):
        e = Env("lead")
        rc, out, _ = e.run("grant", "T", A, "--service", "disney")
        self.assertEqual((rc, out), (1, f"LEASE FAIL only lead ({LEAD}) grants or revokes the lease; you are {A}\n"))
        self.assertEqual(e.run("grant", "T", A, "--service", "disney", pane=LEAD)[0], 0)
        rc, out, _ = e.run("revoke", "done", "--service", "disney", pane=LEAD)
        self.assertEqual((rc, out), (0, f"revoked T from {A}\n"))
        self.assertTrue(e.messages()[-1].startswith(f"agent prompt {A} DISNEY+ 租約 T 已收回（done）"), e.messages())


@LINUX_ONLY
class PlatformMergeNoLease(unittest.TestCase):
    """TD-ROLES-PLATFORM-MERGE: platform-merge is in roles.json but gets no lease right (same as platform)."""

    PM = ROLES["platform-merge"]

    def outcome(self, name, pane, *args):
        e = Env(name)
        rc, out, _ = e.run(*args, pane=pane)
        return rc, out.replace(pane, "<pane>"), e

    def test_cannot_grant_run_or_self_grant(self):
        cases = {"grant": ("grant", "T-1", A), "self": ("grant", "--self", "T-1", "--minutes", "10"),
                 "run": ("run", "--", "true")}
        for key, args in cases.items():
            with self.subTest(key):
                rc, out, e = self.outcome("pm-" + key, self.PM, *args)
                rc_b, out_b, _ = self.outcome("pf-" + key, B, *args)  # platform: no lease right either
                self.assertEqual(rc, 1, out)
                self.assertEqual((rc, out), (rc_b, out_b))
                self.assertNotIn("holder", e.state())
                self.assertEqual(e.messages(), [])
        self.assertIn("only lead", self.outcome("pm-g", self.PM, *cases["grant"])[1])
        self.assertIn("may use --self", self.outcome("pm-s", self.PM, *cases["self"])[1])
        self.assertIn("no lease", self.outcome("pm-r", self.PM, *cases["run"])[1])


@LINUX_ONLY
class SelfGrant(unittest.TestCase):
    """`grant --self`: qa takes the lease itself (autoflow 6.1)."""

    def test_allowed(self):
        e = Env("self-ok")
        rc, out, _ = e.run("grant", "--self", "T-1", "--minutes", "30", pane=A)
        self.assertEqual(rc, 0, out)
        self.assertRegex(out, rf"^granted T-1 to {A} until \d\d:\d\d\n$")
        self.assertTrue(e.state()["holder"]["self"])
        self.assertIn("self", (e.dir / "state/grants.log").read_text(encoding="utf-8"))
        msgs = e.messages()
        self.assertTrue(msgs[0].startswith(f"agent prompt {LEAD} NETFLIX T-1 自領租約"), msgs)
        self.assertEqual(e.run("run", "--", *e.play("ok", "rel"))[0], 0)

    def test_other_holder(self):
        e = Env("self-held")
        self.assertEqual(e.run("grant", "T-0", B, admin=True)[0], 0)
        rc, out, _ = e.run("grant", "--self", "T-1", "--minutes", "10", pane=A)
        self.assertEqual(rc, 1)
        self.assertIn(f"lease already held by T-0 {B}", out)
        self.assertEqual(e.state()["holder"]["task"], "T-0")

    def test_over_30(self):
        e = Env("self-long")
        rc, out, _ = e.run("grant", "--self", "T-1", "--minutes", "31", pane=A)
        self.assertEqual(rc, 1)
        self.assertIn("at most 30 minutes", out)
        self.assertNotIn("holder", e.state())

    def test_not_for_home(self):
        e = Env("self-home")
        rc, out, _ = e.run("grant", "--self", "T-1", "--minutes", "10", "--machine", "home", pane=A)
        self.assertEqual(rc, 1)
        self.assertIn("--self is not for --machine home", out)
        self.assertNotIn("holder", e.state())

    def test_not_for_trial_slot(self):
        e = Env("self-trial")
        rc, out, _ = e.run("grant", "--self", "T-1", "--minutes", "10", "--slot", "trial", pane=A)
        self.assertEqual(rc, 1)
        self.assertIn("--self has no trial slot", out)
        self.assertNotIn("holder", e.state())
        self.assertFalse((e.dir / "state/lease-trial.json").exists())
        self.assertEqual(e.messages(), [])

    def test_coordinator_local_refused(self):
        e = Env("self-coord")
        for args in (("grant", "T-1", A), ("grant", "--self", "T-1", "--minutes", "10")):
            rc, out, _ = e.run(*args, pane=COORD)
            self.assertEqual(rc, 1)
            self.assertNotIn("holder", e.state())
        self.assertIn("only lead", e.run("grant", "T-1", A, pane=COORD)[1])

    def test_other_pane(self):
        e = Env("self-pane")
        for pane in (B, LEAD, COORD):
            rc, out, _ = e.run("grant", "--self", "T-1", "--minutes", "10", pane=pane)
            self.assertEqual(rc, 1)
            self.assertIn("may use --self", out)
        self.assertNotIn("holder", e.state())
        self.assertEqual(e.messages(), [])


@LINUX_ONLY
class Run(unittest.TestCase):
    """`run` per service: holder, lock, NF_LEASE_GAP, unreleased license."""

    def test_unreleased_both(self):
        """Issue #169 AC 3: the license line without `license released`: `unreleased` for both services."""
        e = Env("unrel")
        self.assertEqual(e.run("grant", "M4-A", A, admin=True)[0], 0)
        self.assertEqual(e.run("grant", "M4-B", A, "--service", "disney", admin=True)[0], 0)
        rc, out, err = e.run("run", "--", *e.play("ok"))
        self.assertEqual(rc, 0)
        self.assertIn("LEASE WARN NETFLIX 警告：M4-A", err)
        self.assertIn("license ok without license released", e.state()["unreleased"])
        rc, out, err = e.run("run", "--service", "disney", "--", *e.play("dok"))
        self.assertEqual(rc, 0)
        self.assertIn("LEASE WARN DISNEY+ 警告：M4-B", err)
        self.assertIn("[disney] license without license released", e.state("disney")["unreleased"])
        out = e.run("status")[1]
        self.assertRegex(out, r"(?m)^UNRELEASED: M4-A ")
        self.assertRegex(out, r"(?m)^disney UNRELEASED: M4-B ")
        # both reach lead and the coordinator
        self.assertEqual(sum(m.startswith((f"agent prompt {LEAD} DISNEY+ 警告", f"agent prompt {ROLES['coordinator']} DISNEY+ 警告")) for m in e.messages()), 2)
        self.assertEqual(sum(m.startswith((f"agent prompt {LEAD} NETFLIX 警告", f"agent prompt {ROLES['coordinator']} NETFLIX 警告")) for m in e.messages()), 2)

    def test_released_and_other_lines(self):
        e = Env("rel")
        self.assertEqual(e.run("grant", "M4-B", A, "--service", "disney", admin=True)[0], 0)
        for words in (["dok", "rel"], ["rel"], [], ["ok"]):  # "license ok" is not the Disney+ license line
            with self.subTest(words=words):
                rc, _, err = e.run("run", "--service", "disney", "--", *e.play(*words))
                self.assertEqual(rc, 0)
                self.assertNotIn("LEASE WARN", err)
        self.assertNotIn("unreleased", e.state("disney"))

    def test_gap_per_service(self):
        e = Env("gap", gap="300")
        self.assertEqual(e.run("grant", "M4-A", A, admin=True)[0], 0)
        self.assertEqual(e.run("grant", "M4-B", A, "--service", "disney", admin=True)[0], 0)
        self.assertEqual(e.run("run", "--", *e.play("ok", "rel"))[0], 0)
        rc, out, _ = e.run("run", "--", *e.play("ok", "rel"))
        self.assertEqual(rc, 1)
        self.assertRegex(out, r"^LEASE FAIL previous playback ended \d+ s ago; wait \d+ s \(NF_LEASE_GAP=300\)")
        # the Netflix gap does not hold Disney+ back
        self.assertEqual(e.run("run", "--service", "disney", "--", *e.play("dok", "rel"))[0], 0)
        self.assertEqual(e.run("run", "--service", "disney", "--", *e.play("dok", "rel"))[0], 1)

    def test_holder_and_lock(self):
        e = Env("hold")
        rc, out, _ = e.run("run", "--service", "disney", "--", "true")
        self.assertEqual((rc, out), (1, f'LEASE FAIL no lease; ask lead: herdr agent prompt {LEAD} "DISNEY+ 申請 <TaskID>"\n'))
        self.assertEqual(e.run("grant", "M4-A", A, admin=True)[0], 0)
        rc, out, _ = e.run("run", "--service", "disney", "--", "true")  # a Netflix lease is not a Disney+ lease
        self.assertEqual(rc, 1, out)
        self.assertEqual(e.run("grant", "M4-B", A, "--service", "disney", admin=True)[0], 0)
        rc, out, _ = e.run("run", "--service", "disney", "--", "true", pane=B)
        self.assertEqual((rc, out), (1, f"LEASE FAIL lease is held by M4-B {A}, not you ({B})\n"))
        # a running Disney+ playback holds only the Disney+ lock
        slow = [sys.executable, "-c", "import time; time.sleep(3)"]
        p = subprocess.Popen([sys.executable, "-I", str(TOOL), "run", "--service", "disney", "--", *slow],
                             env={**e.env, "HERDR_PANE_ID": A}, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        try:
            for _ in range(40):
                if e.state("disney").get("running"):
                    break
                time.sleep(0.1)
            rc, out, _ = e.run("run", "--service", "disney", "--", "true")
            self.assertEqual(rc, 1)
            self.assertTrue(out.startswith("LEASE FAIL another Disney+ playback is running: M4-B "), out)
            self.assertEqual(e.run("run", "--", *e.play("ok", "rel"))[0], 0)
        finally:
            p.communicate(timeout=30)
        self.assertEqual(p.returncode, 0)


@LINUX_ONLY
class AppleTv(unittest.TestCase):
    """TD-LEASE-APPLETV (issue #1006): --service appletv has its own lease, lock and gap (REQ-MSV-030)."""

    SVC = ("--service", "appletv")

    def test_three_services(self):
        e = Env("atv-three")
        self.assertEqual(e.run("grant", "M4-A", A, admin=True)[0], 0)
        self.assertEqual(e.run("grant", "M4-B", B, "--service", "disney", admin=True)[0], 0)
        before = e.state(), e.state("disney")
        rc, out, _ = e.run("grant", "--self", "ATV-1", "--minutes", "30", *self.SVC)
        self.assertEqual(rc, 0, out)
        self.assertRegex(out, rf"^granted ATV-1 to {A} until \d\d:\d\d \(appletv\)\n$")
        self.assertTrue(any(m.startswith(f"agent prompt {LEAD} APPLE TV ATV-1 自領租約") for m in e.messages()), e.messages())
        rc, out, _ = e.run("grant", "ATV-2", B, *self.SVC, admin=True)
        self.assertEqual(rc, 1)
        self.assertIn(f"lease already held by ATV-1 {A}", out)
        lines = e.run("status")[1].splitlines()
        self.assertEqual(len(lines), 3, lines)
        for line, start in zip(lines, ("holder: M4-A ", "disney holder: M4-B ", "appletv holder: ATV-1 ")):
            self.assertTrue(line.startswith(start), line)
        self.assertEqual(e.run("status", *self.SVC)[1].splitlines(), lines[2:])
        self.assertEqual(sorted(p.name for p in (e.dir / "state").glob("lease*.json")),
                         ["lease-appletv.json", "lease-disney.json", "lease.json"])
        self.assertEqual(e.run("return", *self.SVC), (0, "returned ATV-1\n", ""))
        self.assertTrue(e.messages()[-1].startswith(f"agent prompt {LEAD} APPLE TV 歸還 ATV-1"), e.messages())
        self.assertEqual(e.run("grant", "ATV-2", A, *self.SVC, admin=True)[0], 0)
        self.assertEqual(e.run("revoke", "done", *self.SVC, admin=True), (0, f"revoked ATV-2 from {A}\n", ""))
        self.assertNotIn("holder", e.state("appletv"))
        self.assertEqual((e.state(), e.state("disney")), before)  # never touched

    def test_run(self):
        e = Env("atv-run")
        self.assertEqual(e.run("grant", "M4-A", A, admin=True)[0], 0)
        rc, out, _ = e.run("run", *self.SVC, "--", "true")  # a Netflix lease is not an Apple TV lease
        self.assertEqual((rc, out), (1, f'LEASE FAIL no lease; ask lead: herdr agent prompt {LEAD} "APPLE TV 申請 <TaskID>"\n'))
        self.assertEqual(e.run("grant", "ATV-1", A, *self.SVC, admin=True)[0], 0)
        self.assertEqual(e.run("run", *self.SVC, "--", *PlayOnly.ENV)[:2], (0, "only='appletv'\n"))
        for words in (["aok", "rel"], ["ok"], ["dok"]):  # the license lines of the other services do not count
            with self.subTest(words=words):
                rc, _, err = e.run("run", *self.SVC, "--", *e.play(*words))
                self.assertEqual(rc, 0, err)
                self.assertNotIn("LEASE WARN", err)
        self.assertNotIn("unreleased", e.state("appletv"))
        rc, _, err = e.run("run", *self.SVC, "--", *e.play("aok"))
        self.assertEqual(rc, 0)
        self.assertIn("LEASE WARN APPLE TV 警告：ATV-1", err)
        self.assertIn("[appletv] license without license released", e.state("appletv")["unreleased"])
        self.assertNotIn("unreleased", e.state())
        locks = {p.name for p in (e.dir / "state").glob("*.lock")}
        self.assertLessEqual({"lease-appletv.lock", "state-appletv.lock"}, locks)
        self.assertNotIn("lease.lock", locks)  # the Netflix playback lock was never taken

    def test_license_requested(self):
        """Issue #1062: "license requested" without a later "license released" is unreleased. Only Apple TV."""
        e = Env("atv-asked")
        for svc in ("netflix", "disney", "appletv"):
            self.assertEqual(e.run("grant", "ATV-1", A, "--service", svc, admin=True)[0], 0)
        for svc, words in (("appletv", ["areq", "rel"]), ("appletv", ["areq", "aok", "rel"]),
                           ("netflix", ["areq"]), ("disney", ["areq"])):
            with self.subTest(svc=svc, words=words):
                rc, _, err = e.run("run", "--service", svc, "--", *e.play(*words))
                self.assertEqual(rc, 0, err)
                self.assertNotIn("LEASE WARN", err)
                self.assertNotIn("unreleased", e.state(svc))
        for words in (["areq"], ["areq", "rel", "areq"]):  # the 2nd: a retry in the same process
            with self.subTest(words=words):
                n = len(e.messages())
                rc, _, err = e.run("run", *self.SVC, "--", *e.play(*words))
                self.assertEqual(rc, 0, err)
                self.assertIn("LEASE WARN APPLE TV 警告：ATV-1", err)
                self.assertIn("[appletv] license without license released", e.state("appletv")["unreleased"])
                for pane, m in zip((LEAD, COORD), e.messages()[n:], strict=True):
                    self.assertTrue(m.startswith(f"agent prompt {pane} APPLE TV 警告：ATV-1"), m)
                self.assertEqual(e.run("confirm", *self.SVC, admin=True)[0], 0)

    def test_gap(self):
        e = Env("atv-gap", gap="300")
        plays = {"netflix": "ok", "disney": "dok", "appletv": "aok"}
        for svc in plays:
            self.assertEqual(e.run("grant", "M4-A", A, "--service", svc, admin=True)[0], 0)
        for svc in ("appletv", "netflix", "disney"):  # the gap of one service does not hold the others back
            with self.subTest(svc=svc):
                rc, out, err = e.run("run", "--service", svc, "--", *e.play(plays[svc], "rel"))
                self.assertEqual(rc, 0, out + err)
        rc, out, _ = e.run("run", *self.SVC, "--", *e.play("aok", "rel"))
        self.assertEqual(rc, 1)
        self.assertRegex(out, r"^LEASE FAIL previous playback ended \d+ s ago")


@LINUX_ONLY
class PlayOnly(unittest.TestCase):
    """DEF-LEASE-SVC-GUARD: `run --service S` gives the playback OMNIPLAY_PLAY_ONLY=S (main and trial slot)."""

    ENV = [sys.executable, "-c", "import os; print('only=' + repr(os.environ.get('OMNIPLAY_PLAY_ONLY')))"]

    def test_main_slots(self):
        e = Env("only")
        e.env["OMNIPLAY_PLAY_ONLY"] = "stale"  # the caller's value does not reach the playback
        self.assertEqual(e.run("grant", "M4-A", A, admin=True)[0], 0)
        self.assertEqual(e.run("grant", "M4-B", A, "--service", "disney", admin=True)[0], 0)
        self.assertEqual(e.run("run", "--", *self.ENV)[:2], (0, "only='netflix'\n"))
        self.assertEqual(e.run("run", "--service", "netflix", "--", *self.ENV)[:2], (0, "only='netflix'\n"))
        self.assertEqual(e.run("run", "--service", "disney", "--", *self.ENV)[:2], (0, "only='disney'\n"))

    def test_trial_slot(self):
        e = Env("only-trial")
        self.assertEqual(e.run("grant", "USER-BROWSE", UB, admin=True)[0], 0)
        self.assertEqual(e.run("trial", "on", admin=True)[0], 0)
        self.assertEqual(e.run("grant", "QA-T", "qa", "--slot", "trial", admin=True)[0], 0)
        self.assertEqual(e.run("run", "--slot", "trial", "--", *self.ENV)[:2], (0, "only='netflix'\n"))


# NF-LEASE-TRIAL (REQ-MSV-032). The trial "playback" is a fake program: words print the license lines,
# E123, write its pid, or wait (a SIGINT ends the wait; "intrel" then prints "license released").
FAKE_TRIAL = """import os, signal, sys, time
stop = []
signal.signal(signal.SIGINT, lambda *a: stop.append(time.time()))
for w in sys.argv[1:]:
    if w.startswith("pid="):
        open(w[4:], "w").write(str(os.getpid()))
    elif w.startswith("wait="):
        end = time.time() + float(w[5:])
        while not stop and time.time() < end:
            time.sleep(0.02)
    elif w.startswith("mark="):
        if stop:
            open(w[5:], "w").write("SIGINT")
    elif w == "intrel":
        if stop:
            print("license released", file=sys.stderr, flush=True)
    else:
        print({"ok": "license ok: 3 usable key(s)", "rel": "license released",
               "e123": "license failed: E123 CONCURRENT_STREAM_QUOTA_EXCEEDED",
               "dok": "[disney] license 1234 bytes (service certificate: no)",
               "aok": "[appletv] license 1234 bytes", "areq": "[appletv] license requested", "aquota": "[appletv] quota: too many streams",
               "quota": "[engine] 同時播放的裝置數已達上限，已停止播放。請先停止其他裝置上的播放，再重新播放。"}[w],
              file=sys.stderr, flush=True)
"""
UB, COORD = "w1A:pZZ", ROLES["coordinator"]  # USER-BROWSE's pane (fake), coordinator
OLD = "9c1df85a"  # main before NF-LEASE-TRIAL (the tool an old process still runs)


@LINUX_ONLY
class Trial(unittest.TestCase):
    """REQ-MSV-032 cases (1)-(10), plus the 30 s limit. Fake herdr, fake player, temporary state."""

    def env(self, name, trial=True, ub_minutes="120", **kw):
        e = Env(name, **kw)
        (e.dir / "trial.py").write_text(FAKE_TRIAL)
        if ub_minutes:
            self.assertEqual(e.run("grant", "USER-BROWSE", UB, "--minutes", ub_minutes, admin=True)[0], 0)
        if trial:
            self.assertEqual(e.run("trial", "on", admin=True), (0, "Netflix trial on\n", ""))
        return e

    def fake(self, e, *words):
        return [sys.executable, "-I", str(e.dir / "trial.py"), *words]

    def trial(self, e):
        return json.loads((e.dir / "state/lease-trial.json").read_text()) if (e.dir / "state/lease-trial.json").exists() else {}

    def bg(self, e, args, pane):
        return subprocess.Popen([sys.executable, "-I", str(TOOL), *args], env={**e.env, "HERDR_PANE_ID": pane},
                                stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)

    def wait_pid(self, f):
        for _ in range(200):
            if f.exists() and f.read_text():
                return int(f.read_text())
            time.sleep(0.05)
        self.fail(f"no pid in {f}")

    def test_01_off(self):
        """(1) Trial not enabled: as REQ-MSV-031 (Compat covers the output); no trial lease, no 2nd lease."""
        e = self.env("t1", trial=False)
        rc, out, _ = e.run("grant", "QA-T", "qa", "--slot", "trial", admin=True)
        self.assertEqual((rc, out), (1, "LEASE FAIL Netflix trial is off; lead runs: nflease.py trial on\n"))
        rc, out, _ = e.run("grant", "QA-T", "qa", admin=True)
        self.assertEqual(rc, 1)
        self.assertIn(f"lease already held by USER-BROWSE {UB}", out)
        rc, out, _ = e.run("run", "--slot", "trial", "--", *self.fake(e, "ok", "rel"))
        self.assertEqual(rc, 1)
        self.assertEqual(sorted(p.name for p in (e.dir / "state").glob("*.json")), ["lease.json"])  # no trial state
        self.assertEqual(len(e.run("status")[1].splitlines()), 3)  # holder + disney and appletv holder, no trial lines
        # `trial off` after `on`: refused again, status shows it
        self.assertEqual(e.run("trial", "on", admin=True)[0], 0)
        self.assertEqual(e.run("trial", "off", admin=True)[0], 0)
        self.assertEqual(e.run("grant", "QA-T", "qa", "--slot", "trial", admin=True)[0], 1)
        self.assertIn("trial: off", e.run("status")[1])
        rc, out, _ = e.run("trial", "on")  # qa is not lead
        self.assertEqual(rc, 1)
        self.assertIn("only lead", out)
        rc, out, _ = e.run("grant", "X", "qa", "--slot", "trial", "--service", "disney", admin=True)  # off per service
        self.assertEqual((rc, out), (1, "LEASE FAIL Disney+ trial is off; lead runs: nflease.py trial on --service disney\n"))

    def test_02_old_process(self):
        """(2) An old nflease.py holds the main lock: the trial is granted and runs; the old one updates and returns."""
        old = TOP / "old-trial"
        shutil.rmtree(old, ignore_errors=True)
        (old / "tools/hooks").mkdir(parents=True)
        r = subprocess.run(["git", "-C", str(ROOT), "show", f"{OLD}:tools/nflease.py"], capture_output=True, text=True)
        if r.returncode:
            self.skipTest(f"git show {OLD}:tools/nflease.py failed")
        (old / "tools/nflease.py").write_text(r.stdout)
        shutil.copy(ROOT / "tools/hooks/roles.json", old / "tools/hooks/roles.json")
        e = Env("t2", tool=old / "tools/nflease.py")
        (e.dir / "trial.py").write_text(FAKE_TRIAL)
        self.assertEqual(e.run("grant", "USER-BROWSE", UB, admin=True)[0], 0)  # old tool
        pid = e.dir / "main.pid"
        p = subprocess.Popen([sys.executable, "-I", str(e.tool), "run", "--", *self.fake(e, f"pid={pid}", "ok", "wait=4", "rel")],
                             env={**e.env, "HERDR_PANE_ID": UB}, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        self.wait_pid(pid)
        e.tool = TOOL
        self.assertEqual(e.run("trial", "on", admin=True)[0], 0)
        rc, out, _ = e.run("grant", "QA-T", "qa", "--slot", "trial", admin=True)
        self.assertEqual(rc, 0, out)
        rc, out, err = e.run("run", "--slot", "trial", "--", *self.fake(e, "ok", "rel"))
        self.assertEqual(rc, 0, out + err)
        self.assertNotIn("LEASE WARN", err)
        self.assertIn("running", e.state())  # the old run still holds the main slot
        out, err = p.communicate(timeout=30)
        self.assertEqual(p.returncode, 0, out + err)
        e.tool = old / "tools/nflease.py"
        st = e.state()
        self.assertNotIn("running", st)
        self.assertIn("last_end", st)
        self.assertEqual(e.run("return", "done", pane=UB), (0, "returned USER-BROWSE\n", ""))
        self.assertEqual(e.run("status")[1], "holder: none\n" + re.sub(r"(?s)^holder: none\n", "", e.run("status")[1]))
        self.assertTrue(self.trial(e).get("holder"))  # the trial slot is its own

    def test_03_not_user_browse(self):
        """(3) The main holder is not a USER- task (or none): no trial lease."""
        e = self.env("t3", ub_minutes=None)
        rc, out, _ = e.run("grant", "QA-T", "qa", "--slot", "trial", admin=True)
        self.assertEqual((rc, out), (1, "LEASE FAIL the trial slot needs the main Netflix lease held by a USER- task; main holder: none\n"))
        self.assertEqual(e.run("grant", "QA-X", "platform", admin=True)[0], 0)
        rc, out, _ = e.run("grant", "QA-T", "qa", "--slot", "trial", admin=True)
        self.assertEqual((rc, out), (1, "LEASE FAIL the trial slot needs the main Netflix lease held by a USER- task; main holder: QA-X\n"))
        self.assertEqual(self.trial(e), {})

    def test_04_third(self):
        """(4) Both slots held: a 3rd Netflix lease is refused in both slots, also after the main return."""
        e = self.env("t4")
        self.assertEqual(e.run("grant", "QA-T", "qa", "--slot", "trial", admin=True)[0], 0)
        rc, out, _ = e.run("grant", "QA-U", "qa", "--slot", "trial", admin=True)
        self.assertEqual(rc, 1)
        self.assertIn(f"trial slot already held by QA-T {A}", out)
        rc, out, _ = e.run("grant", "QA-V", "platform", admin=True)
        self.assertIn(f"lease already held by USER-BROWSE {UB}", out)
        self.assertEqual(e.run("return", pane=UB)[0], 0)
        rc, out, _ = e.run("grant", "QA-V", "platform", admin=True)
        self.assertEqual(rc, 1)
        self.assertIn("Netflix trial slot is held by QA-T", out)
        self.assertNotIn("holder", e.state())

    def test_05_refusals(self):
        """(5) Wrong pane, expired, a 2nd run, no slot given."""
        e = self.env("t5")
        rc, out, _ = e.run("grant", "QA-T", "platform", "--slot", "trial", admin=True)
        self.assertEqual((rc, out), (1, f"LEASE FAIL the trial slot is only for the qa pane ({A}); not {B}\n"))
        self.assertEqual(e.run("grant", "QA-T", "qa", "--slot", "trial", admin=True)[0], 0)
        rc, out, _ = e.run("run", "--slot", "trial", "--", *self.fake(e, "ok", "rel"), pane=B)
        self.assertEqual((rc, out), (1, f"LEASE FAIL trial lease is held by QA-T {A}, not you ({B})\n"))
        self.assertEqual(e.run("return", "--slot", "trial", pane=B)[1], "LEASE FAIL you do not hold the Netflix trial lease\n")
        # no slot given: the qa pane does not hold the main lease
        rc, out, _ = e.run("run", "--", *self.fake(e, "ok", "rel"))
        self.assertEqual((rc, out), (1, f"LEASE FAIL lease is held by USER-BROWSE {UB}, not you ({A})\n"))
        self.assertEqual(e.run("return"), (1, "LEASE FAIL you do not hold the lease\n", ""))
        self.assertEqual(e.state()["holder"]["task"], "USER-BROWSE")
        rc, out, err = e.run("run", "--slot", "trial", "--", *self.fake(e, "ok", "rel"))
        self.assertEqual(rc, 0, out + err)
        rc, out, _ = e.run("run", "--slot", "trial", "--", *self.fake(e, "ok", "rel"))
        self.assertEqual((rc, out), (1, "LEASE FAIL the trial allows one playback; it already ran. Return it: nflease.py return --slot trial\n"))
        self.assertEqual(e.run("return", "--slot", "trial"), (0, "returned QA-T (trial)\n", ""))
        self.assertEqual(e.run("grant", "QA-T2", "qa", "--slot", "trial", "--minutes", "0", admin=True)[0], 0)
        rc, out, _ = e.run("run", "--slot", "trial", "--", *self.fake(e, "ok", "rel"))
        self.assertEqual(rc, 1)
        self.assertRegex(out, r"^LEASE FAIL trial lease expired at \d\d:\d\d; run nflease.py return --slot trial\n$")
        rc, out, _ = e.run("run", "--slot", "x", "--", "true")
        self.assertEqual((rc, out), (1, "LEASE FAIL --slot needs one of: main, trial\n"))

    def test_06_cross_slots(self):
        """(6) Returns and revokes in turn: each touches only its slot; the main playback gets no signal."""
        e = self.env("t6")
        self.assertEqual(e.run("grant", "QA-T", "qa", "--slot", "trial", admin=True)[0], 0)
        mpid, mmark, tpid, tmark = (e.dir / n for n in ("m.pid", "m.mark", "t.pid", "t.mark"))
        pm = self.bg(e, ["run", "--", *self.fake(e, f"pid={mpid}", "ok", "wait=8", f"mark={mmark}", "rel")], UB)
        pt = self.bg(e, ["run", "--slot", "trial", "--", *self.fake(e, f"pid={tpid}", "ok", "wait=20", f"mark={tmark}", "intrel")], A)
        self.wait_pid(mpid), self.wait_pid(tpid)
        rc, out, _ = e.run("return", "--slot", "trial")  # running: the holder stays
        self.assertEqual((rc, out), (1, "LEASE FAIL the trial playback is still running; wait for it to end (or lead revokes it)\n"))
        self.assertEqual(self.trial(e)["holder"]["task"], "QA-T")
        rc, out, _ = e.run("revoke", "test", "--slot", "trial", admin=True)
        self.assertEqual(rc, 0, out)
        self.assertIn("sent SIGINT to trial playback pid", out)
        self.assertIn(f"revoked QA-T from {A} (trial)", out)
        pt.communicate(timeout=30)
        self.assertTrue(tmark.exists())
        self.assertIsNone(pm.poll())  # the main playback still runs
        self.assertEqual(e.state()["holder"]["task"], "USER-BROWSE")
        self.assertIn("running", e.state())
        out, err = pm.communicate(timeout=30)
        self.assertEqual(pm.returncode, 0, out + err)
        self.assertFalse(mmark.exists())  # no SIGINT reached the main playback
        self.assertNotIn("blocked", self.trial(e))  # the revoked trial released its license
        # a trial return leaves the main holder; a main return leaves the trial holder
        self.assertEqual(e.run("grant", "QA-T2", "qa", "--slot", "trial", admin=True)[0], 0)
        self.assertEqual(e.run("return", "--slot", "trial")[0], 0)
        self.assertEqual(e.state()["holder"]["task"], "USER-BROWSE")
        self.assertEqual(e.run("grant", "QA-T3", "qa", "--slot", "trial", admin=True)[0], 0)
        self.assertEqual(e.run("return", pane=UB)[0], 0)
        self.assertEqual(self.trial(e)["holder"]["task"], "QA-T3")
        rc, out, _ = e.run("revoke", "--slot", "trial", admin=True)
        self.assertEqual((rc, out), (0, f"revoked QA-T3 from {A} (trial)\n"))
        msgs = e.messages()
        self.assertTrue(any(m.startswith(f"agent prompt {A} NETFLIX 試用租約 QA-T 已收回（test）") for m in msgs), msgs)
        self.assertFalse(any(m.startswith(f"agent prompt {UB} NETFLIX 租約") for m in msgs), msgs)

    def test_06b_main_revoke(self):
        """(6) A main revoke signals only the main playback, never the trial one."""
        e = self.env("t6b")
        self.assertEqual(e.run("grant", "QA-T", "qa", "--slot", "trial", admin=True)[0], 0)
        mpid, mmark, tpid, tmark = (e.dir / n for n in ("m.pid", "m.mark", "t.pid", "t.mark"))
        pm = self.bg(e, ["run", "--", *self.fake(e, f"pid={mpid}", "ok", "wait=20", f"mark={mmark}", "intrel")], UB)
        pt = self.bg(e, ["run", "--slot", "trial", "--", *self.fake(e, f"pid={tpid}", "ok", "wait=4", f"mark={tmark}", "rel")], A)
        self.wait_pid(mpid), self.wait_pid(tpid)
        rc, out, _ = e.run("revoke", "main-test", admin=True)
        self.assertEqual(rc, 0, out)
        pm.communicate(timeout=30)
        self.assertTrue(mmark.exists())
        out, err = pt.communicate(timeout=30)
        self.assertEqual(pt.returncode, 0, out + err)
        self.assertFalse(tmark.exists())
        self.assertEqual(self.trial(e)["holder"]["task"], "QA-T")

    def test_07_main_expired_running(self):
        """(7) The main lease expired but plays on: the main slot stays (holder, running, no signal)."""
        e = self.env("t7")
        mpid, mmark = e.dir / "m.pid", e.dir / "m.mark"
        pm = self.bg(e, ["run", "--", *self.fake(e, f"pid={mpid}", "ok", "wait=6", f"mark={mmark}", "rel")], UB)
        self.wait_pid(mpid)
        st = e.state()
        st["holder"]["expires_ts"] = time.time() - 60  # expired while it plays
        (e.dir / "state/lease.json").write_text(json.dumps(st))
        self.assertIn("(EXPIRED)", e.run("status")[1])
        self.assertEqual(e.run("grant", "QA-T", "qa", "--slot", "trial", admin=True)[0], 0)
        rc, out, err = e.run("run", "--slot", "trial", "--", *self.fake(e, "ok", "rel"))
        self.assertEqual(rc, 0, out + err)
        self.assertEqual(e.run("return", "--slot", "trial")[0], 0)
        st = e.state()
        self.assertEqual(st["holder"]["task"], "USER-BROWSE")
        self.assertIn("running", st)
        pm.communicate(timeout=30)
        self.assertEqual(pm.returncode, 0)
        self.assertFalse(mmark.exists())
        self.assertEqual(e.state()["holder"]["task"], "USER-BROWSE")

    def test_07b_main_return_running(self):
        """REQ-FML-044: `return` is refused while the main playback runs (both services); the state file is unchanged."""
        for svc, name in ((), "lease.json"), (("--service", "disney"), "lease-disney.json"):
            with self.subTest(file=name):
                e = self.env("t7b-" + name, trial=False, ub_minutes=None)
                self.assertEqual(e.run("grant", "QA-R", A, *svc, admin=True)[0], 0)
                f, mpid, mark = e.dir / "state" / name, e.dir / "m.pid", e.dir / "m.mark"
                p = self.bg(e, ["run", *svc, "--", *self.fake(e, f"pid={mpid}", "wait=30", f"mark={mark}")], A)
                child = self.wait_pid(mpid)
                try:
                    for _ in range(100):  # the wrapper records the pid just after the start
                        if json.loads(f.read_text()).get("running_pid"):
                            break
                        time.sleep(0.05)
                    before = f.read_bytes()
                    rc, out, _ = e.run("return", *svc)
                    self.assertEqual(rc, 1, out)
                    self.assertTrue(out.startswith(f"LEASE FAIL the playback is still running (pid {child}; QA-R "), out)
                    self.assertEqual(f.read_bytes(), before)
                    self.assertFalse(any("歸還" in m for m in e.messages()))
                    self.assertFalse(mark.exists())  # return sends no signal
                finally:
                    os.kill(child, signal.SIGINT)
                    p.communicate(timeout=30)
                self.assertEqual(e.run("return", *svc), (0, "returned QA-R\n", ""))
                self.assertNotIn("holder", json.loads(f.read_text()))

    def test_07c_main_return_wrapper_gone(self):
        """REQ-FML-044: the wrapper is killed: refused while the player lives, returned after it ends or when
        its pid belongs to another process."""
        for reuse in (False, True):
            with self.subTest(reuse=reuse):
                e = self.env(f"t7c-{reuse}", trial=False, ub_minutes=None)
                self.assertEqual(e.run("grant", "QA-R", A, admin=True)[0], 0)
                f, mpid = e.dir / "state/lease.json", e.dir / "m.pid"
                p = self.bg(e, ["run", "--", *self.fake(e, f"pid={mpid}", "wait=30")], A)
                child = self.wait_pid(mpid)
                try:
                    for _ in range(100):
                        if e.state().get("running_pid"):
                            break
                        time.sleep(0.05)
                    p.kill()
                    p.communicate(timeout=10)
                    before = f.read_bytes()
                    rc, out, _ = e.run("return")
                    self.assertEqual(rc, 1, out)
                    self.assertIn(f"still running (pid {child};", out)
                    self.assertEqual(f.read_bytes(), before)
                    if reuse:  # the pid lives, but it is not the recorded process
                        f.write_text(json.dumps({**e.state(), "running_start": 1}))
                        self.assertEqual(e.run("return"), (0, "returned QA-R\n", ""))
                finally:
                    os.kill(child, signal.SIGINT)
                if not reuse:
                    for _ in range(100):
                        if start_time(child) is None:
                            break
                        time.sleep(0.05)
                    self.assertEqual(e.run("return"), (0, "returned QA-R\n", ""))
                self.assertFalse({"holder", "running", "running_pid", "running_start"} & e.state().keys())

    def test_07d_main_return_holder_changed(self):
        """Review #916: lead revokes (and grants to another pane) while `return` runs: the new lease stays."""
        import fcntl
        for new in (None, {"task": "QA-NEW", "pane": B}):
            with self.subTest(new=new):
                e = self.env(f"t7d-{bool(new)}", trial=False, ub_minutes=None)
                self.assertEqual(e.run("grant", "QA-R", A, admin=True)[0], 0)
                f, sl = e.dir / "state/lease.json", e.dir / "state/state.lock"
                with open(sl, "a") as lk:  # `return` passes its first checks, then waits here
                    fcntl.flock(lk, fcntl.LOCK_EX)
                    p = self.bg(e, ["return"], A)
                    for _ in range(200):
                        if any(os.path.realpath(x) == str(sl) for x in Path(f"/proc/{p.pid}/fd").iterdir()):
                            break
                        time.sleep(0.05)
                    else:
                        p.kill()
                        self.fail("return did not reach state.lock")
                    st = e.state()
                    holder = st.pop("holder")
                    if new:
                        st["holder"] = {**holder, **new}
                    f.write_text(json.dumps(st))
                    before, told = f.read_bytes(), e.messages()
                out, _ = p.communicate(timeout=30)
                self.assertEqual((p.returncode, out), (1, "LEASE FAIL you do not hold the lease any more; nothing changed\n"))
                self.assertEqual(f.read_bytes(), before)
                self.assertEqual(e.messages(), told)

    def test_08_pid_reuse(self):
        """(8) The trial wrapper died; the recorded pid now names another process: it gets no signal."""
        e = self.env("t8")
        self.assertEqual(e.run("grant", "QA-T", "qa", "--slot", "trial", admin=True)[0], 0)
        tpid = e.dir / "t.pid"
        pt = self.bg(e, ["run", "--slot", "trial", "--", *self.fake(e, f"pid={tpid}", "ok", "wait=30", "intrel")], A)
        child = self.wait_pid(tpid)
        pt.kill()  # the wrapper dies without recording the end
        pt.communicate(timeout=10)
        os.kill(child, 9)
        other = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(30)"])  # stands for a reused pid
        try:
            t = self.trial(e)
            self.assertEqual(t["running_pid"], child)
            t["running_pid"] = other.pid  # the recorded start time stays the dead child's
            (e.dir / "state/lease-trial.json").write_text(json.dumps(t))
            # a new run: blocked (abnormal end), nothing signalled
            rc, out, _ = e.run("run", "--slot", "trial", "--", *self.fake(e, "ok", "rel"))
            self.assertEqual((rc, out), (1, "LEASE FAIL the previous trial playback ended abnormally; blocked until lead unblocks it\n"))
            self.assertEqual(self.trial(e)["blocked"]["reason"], "abnormal")
            self.assertEqual(sum(m.startswith((f"agent prompt {LEAD} NETFLIX 試用異常結束", f"agent prompt {COORD} NETFLIX 試用異常結束"))
                                 for m in e.messages()), 2)
            # a revoke while another process holds the trial lock: the pid does not match, no signal
            import fcntl
            import threading
            lk = open(e.dir / "state/lease-trial.lock", "w")
            fcntl.flock(lk, fcntl.LOCK_EX)
            threading.Timer(1.5, lk.close).start()
            rc, out, _ = e.run("revoke", "--slot", "trial", admin=True)
            self.assertEqual(rc, 0, out)
            self.assertIn(f"trial pid {other.pid} does not match the recorded playback; no signal", out)
            self.assertIsNone(other.poll())
            # without the lock (nothing runs): no signal either
            self.assertEqual(e.run("unblock", "--slot", "trial", admin=True)[0], 0)
            self.assertEqual(e.run("grant", "QA-T2", "qa", "--slot", "trial", admin=True)[0], 0)
            t = self.trial(e)
            t.update(running_pid=other.pid, running_start=1)
            (e.dir / "state/lease-trial.json").write_text(json.dumps(t))
            rc, out, _ = e.run("revoke", "--slot", "trial", admin=True)
            self.assertEqual(rc, 0, out)
            self.assertTrue(out.startswith(f"revoked QA-T2 from {A} (trial)\ntrial stays blocked (abnormal)"), out)
            self.assertNotIn("SIGINT", out)
            self.assertEqual(self.trial(e)["blocked"]["reason"], "abnormal")
            self.assertIsNone(other.poll())
            self.assertEqual(e.state()["holder"]["task"], "USER-BROWSE")
        finally:
            other.kill()
            other.wait()

    def test_09_e123(self):
        """(9) E123: the trial stops at once, lead and the coordinator get the message, no new trial for 10 min."""
        e = self.env("t9")
        self.assertEqual(e.run("grant", "QA-T", "qa", "--slot", "trial", admin=True)[0], 0)
        t0 = time.time()
        rc, out, err = e.run("run", "--slot", "trial", "--", *self.fake(e, "e123", "wait=20", "intrel"))
        self.assertLess(time.time() - t0, 10)
        self.assertIn("LEASE WARN NETFLIX 試用 E123", err)
        b = self.trial(e)["blocked"]
        self.assertEqual(b["reason"], "E123")
        self.assertIn("stopped: E123", b["note"])
        msgs = e.messages()
        for pane in (LEAD, COORD):
            self.assertTrue(any(m.startswith(f"agent prompt {pane} NETFLIX 試用 E123：QA-T") for m in msgs), msgs)
        self.assertEqual(e.run("return", "--slot", "trial")[0], 0)
        rc, out, _ = e.run("grant", "QA-T2", "qa", "--slot", "trial", admin=True)
        self.assertEqual(rc, 1)
        self.assertIn("trial blocked by E123", out)
        rc, out, _ = e.run("unblock", "--slot", "trial", admin=True)
        self.assertEqual(rc, 1)
        self.assertRegex(out, r"wait until \d\d:\d\d:\d\d \(10 min\)")
        self.assertIn("trial BLOCKED: E123", e.run("status")[1])
        t = self.trial(e)
        t["blocked"]["ts"] -= 601  # 10 min later
        (e.dir / "state/lease-trial.json").write_text(json.dumps(t))
        self.assertEqual(e.run("unblock", "--slot", "trial", admin=True), (0, "cleared trial block (E123)\n", ""))
        self.assertEqual(e.run("grant", "QA-T2", "qa", "--slot", "trial", admin=True)[0], 0)
        self.assertEqual(e.state()["holder"]["task"], "USER-BROWSE")

    def test_10_unreleased(self):
        """(10) License not released in the trial: new trials refused; the main playback goes on."""
        e = self.env("t10")
        self.assertEqual(e.run("grant", "QA-T", "qa", "--slot", "trial", admin=True)[0], 0)
        mpid, mmark = e.dir / "m.pid", e.dir / "m.mark"
        pm = self.bg(e, ["run", "--", *self.fake(e, f"pid={mpid}", "ok", "wait=5", f"mark={mmark}", "rel")], UB)
        self.wait_pid(mpid)
        rc, out, err = e.run("run", "--slot", "trial", "--", *self.fake(e, "ok"))
        self.assertEqual(rc, 0)
        self.assertIn("LEASE WARN NETFLIX 試用警告", err)
        t = self.trial(e)
        self.assertEqual(t["blocked"]["reason"], "unreleased")
        self.assertIn("license ok without license released", t["unreleased"])
        self.assertEqual(sum(m.startswith((f"agent prompt {LEAD} NETFLIX 試用警告", f"agent prompt {COORD} NETFLIX 試用警告"))
                             for m in e.messages()), 2)
        self.assertEqual(e.run("return", "--slot", "trial")[0], 0)
        rc, out, _ = e.run("grant", "QA-T2", "qa", "--slot", "trial", admin=True)
        self.assertEqual(rc, 1)
        self.assertIn("trial blocked by unreleased", out)
        self.assertRegex(e.run("status")[1], r"(?m)^trial BLOCKED: unreleased .*\n(.*\n)*trial UNRELEASED: ")
        out, err = pm.communicate(timeout=30)
        self.assertEqual(pm.returncode, 0, out + err)
        self.assertFalse(mmark.exists())
        self.assertNotIn("unreleased", e.state())
        self.assertEqual(e.run("unblock", "--slot", "trial", pane=A)[0], 1)  # lead only
        self.assertEqual(e.run("unblock", "--slot", "trial", admin=True), (0, "cleared trial block (unreleased)\n", ""))
        self.assertEqual(e.run("grant", "QA-T2", "qa", "--slot", "trial", admin=True)[0], 0)

    def test_11_limit(self):
        """One trial playback lasts at most NF_TRIAL_MAX s (30 by default); then SIGINT, license released."""
        e = self.env("t11")
        e.env["NF_TRIAL_MAX"] = "2"
        self.assertEqual(e.run("grant", "QA-T", "qa", "--slot", "trial", admin=True)[0], 0)
        t0 = time.time()
        rc, out, err = e.run("run", "--slot", "trial", "--", *self.fake(e, "ok", "wait=30", "intrel"))
        self.assertLess(time.time() - t0, 10)
        self.assertNotIn("LEASE WARN", err)
        self.assertNotIn("blocked", self.trial(e))
        self.assertRegex(e.run("status")[1], rf"(?m)^trial holder: QA-T {A} since .* runs 1$")
        self.assertIn('TRIAL_MAX = int(os.environ.get("NF_TRIAL_MAX", "30"))', TOOL.read_text())
        rc, out, _ = e.run("clear", "--slot", "trial", admin=True)  # `clear` is `unblock`
        self.assertEqual((rc, out), (1, "LEASE FAIL the trial slot is not blocked\n"))

    def wait_file(self, f, secs=10):
        for _ in range(int(secs / 0.05)):
            if f.exists():
                return True
            time.sleep(0.05)
        return False

    def test_12_wrapper_killed(self):
        """Review #215: the wrapper is SIGKILLed: the playback gets SIGINT (death signal); return is
        refused, the slot is blocked (abnormal), lead and the coordinator are told, no new trial."""
        e = self.env("t12")
        self.assertEqual(e.run("grant", "QA-T", "qa", "--slot", "trial", admin=True)[0], 0)
        tpid, tmark = e.dir / "t.pid", e.dir / "t.mark"
        pt = self.bg(e, ["run", "--slot", "trial", "--", *self.fake(e, f"pid={tpid}", "ok", "wait=30", f"mark={tmark}", "intrel")], A)
        child = self.wait_pid(tpid)
        pt.kill()  # only the wrapper; the playback is not killed here
        pt.communicate(timeout=10)
        self.assertTrue(self.wait_file(tmark, 5), "the playback got no SIGINT after its wrapper died")
        for _ in range(100):
            if start_time(child) is None:
                break
            time.sleep(0.05)
        rc, out, err = e.run("return", "--slot", "trial")
        self.assertEqual(rc, 1)
        self.assertIn("the trial playback ended abnormally (no end record); the slot is blocked. Ask lead", out)
        self.assertIn("LEASE WARN NETFLIX 試用異常結束", err)
        t = self.trial(e)
        self.assertEqual((t["blocked"]["reason"], t["holder"]["task"]), ("abnormal", "QA-T"))
        self.assertEqual(sum(m.startswith((f"agent prompt {LEAD} NETFLIX 試用異常結束", f"agent prompt {COORD} NETFLIX 試用異常結束"))
                             for m in e.messages()), 2)
        rc, out, _ = e.run("revoke", "--slot", "trial", admin=True)
        self.assertEqual(rc, 0, out)
        self.assertNotIn("SIGINT", out)  # the playback is gone: nothing to signal
        self.assertIn("trial stays blocked (abnormal)", out)
        rc, out, _ = e.run("grant", "QA-T2", "qa", "--slot", "trial", admin=True)
        self.assertEqual(rc, 1)
        self.assertIn("trial blocked by abnormal", out)
        self.assertEqual(sum("試用異常結束" in m for m in e.messages()), 2)  # told once
        self.assertEqual(e.run("unblock", "--slot", "trial", admin=True), (0, "cleared trial block (abnormal)\n", ""))
        self.assertEqual(e.run("grant", "QA-T2", "qa", "--slot", "trial", admin=True)[0], 0)
        self.assertEqual(e.state()["holder"]["task"], "USER-BROWSE")

    def test_13_orphan_alive(self):
        """Review #215: a playback that outlived its wrapper (same pid and start time): return and a new
        trial are refused, unblock is refused while it runs, revoke sends it SIGINT; the block stays."""
        e = self.env("t13")
        self.assertEqual(e.run("grant", "QA-T", "qa", "--slot", "trial", admin=True)[0], 0)
        tpid, tmark = e.dir / "t.pid", e.dir / "t.mark"
        orphan = subprocess.Popen(self.fake(e, f"pid={tpid}", "ok", "wait=30", f"mark={tmark}", "intrel"),
                                  stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
        try:
            self.wait_pid(tpid)
            t = self.trial(e)
            t["holder"]["runs"] = 1
            t.update(running=f"QA-T {A} pid 1 since x", running_pid=orphan.pid, running_start=start_time(orphan.pid))
            (e.dir / "state/lease-trial.json").write_text(json.dumps(t))
            rc, out, _ = e.run("return", "--slot", "trial")
            self.assertEqual(rc, 1)
            self.assertIn("ended abnormally", out)
            self.assertIn("still runs", self.trial(e)["blocked"]["note"])
            rc, out, _ = e.run("unblock", "--slot", "trial", admin=True)
            self.assertEqual((rc, out), (1, "LEASE FAIL the trial playback still runs; revoke it first: nflease.py revoke --slot trial\n"))
            self.assertIsNone(orphan.poll())
            rc, out, _ = e.run("revoke", "--slot", "trial", admin=True)
            self.assertEqual(rc, 0, out)
            self.assertIn(f"sent SIGINT to trial playback pid {orphan.pid} (its wrapper is gone)", out)
            self.assertIn("trial stays blocked (abnormal)", out)
            orphan.wait(timeout=10)
            self.assertTrue(tmark.exists())
            t = self.trial(e)
            self.assertNotIn("holder", t)
            self.assertNotIn("running_pid", t)
            self.assertEqual(t["blocked"]["reason"], "abnormal")
            self.assertEqual(e.run("grant", "QA-T2", "qa", "--slot", "trial", admin=True)[0], 1)
            self.assertEqual(e.run("unblock", "--slot", "trial", admin=True)[0], 0)
            self.assertEqual(e.run("grant", "QA-T2", "qa", "--slot", "trial", admin=True)[0], 0)
        finally:
            orphan.kill()
            orphan.wait()

    def test_14_wrapper_sigterm(self):
        """Review #215: SIGTERM (or SIGHUP) to the wrapper is the normal stop: SIGINT, end record."""
        for sig in (signal.SIGTERM, signal.SIGHUP):
            with self.subTest(sig=sig.name):
                e = self.env(f"t14-{sig.name}")
                e.env["NF_TRIAL_MAX"] = "20"
                self.assertEqual(e.run("grant", "QA-T", "qa", "--slot", "trial", admin=True)[0], 0)
                tpid, tmark = e.dir / "t.pid", e.dir / "t.mark"
                pt = self.bg(e, ["run", "--slot", "trial", "--", *self.fake(e, f"pid={tpid}", "ok", "wait=30", f"mark={tmark}", "intrel")], A)
                self.wait_pid(tpid)
                t0 = time.time()
                pt.send_signal(sig)
                out, err = pt.communicate(timeout=30)
                self.assertLess(time.time() - t0, 10)
                self.assertTrue(tmark.exists())
                t = self.trial(e)
                self.assertNotIn("running_pid", t)
                self.assertNotIn("blocked", t)  # it released the license
                self.assertEqual(t["holder"]["runs"], 1)
                self.assertEqual(e.run("return", "--slot", "trial")[0], 0)

    def test_15_start_fails(self):
        """Review #215: a command that cannot start leaves no `running` and uses no run."""
        e = self.env("t15")
        self.assertEqual(e.run("grant", "QA-T", "qa", "--slot", "trial", admin=True)[0], 0)
        rc, out, _ = e.run("run", "--slot", "trial", "--", str(e.dir / "no-such-player"))
        self.assertEqual(rc, 1)
        self.assertTrue(out.startswith(f"LEASE FAIL cannot start {e.dir / 'no-such-player'}: "), out)
        t = self.trial(e)
        self.assertNotIn("running", t)
        self.assertEqual(t["holder"]["runs"], 0)
        self.assertEqual(e.run("run", "--slot", "trial", "--", *self.fake(e, "ok", "rel"))[0], 0)

    def test_16_main_warnings(self):
        """Review #215: the main slot is the user's playback: not held back by the trial, but warned."""
        e = self.env("t16", gap="300")
        self.assertEqual(e.run("grant", "QA-T", "qa", "--slot", "trial", admin=True)[0], 0)
        self.assertEqual(e.run("run", "--slot", "trial", "--", *self.fake(e, "ok"))[0], 0)  # unreleased: blocked
        self.assertEqual(e.run("return", "--slot", "trial")[0], 0)
        rc, out, err = e.run("run", "--", *self.fake(e, "ok", "rel"), pane=UB)
        self.assertEqual(rc, 0, out + err)
        self.assertRegex(err, r"LEASE WARN Netflix trial playback ended \d+ s ago \(NF_LEASE_GAP=300\); the main slot is not held back")
        self.assertEqual(e.run("return", pane=UB)[0], 0)
        rc, out, err = e.run("grant", "QA-X", "platform", admin=True)
        self.assertEqual(rc, 0, out)
        self.assertIn("LEASE WARN NETFLIX 原路核准 QA-X，但第 2 路有未解除的警示", err)
        self.assertTrue(any(m.startswith(f"agent prompt {LEAD} NETFLIX 原路核准 QA-X，但第 2 路") for m in e.messages()), e.messages())


    # LEASE-2WAY (lead decision 98, issue #229): a USER- main holder; the Disney+ trial slot.
    def denv(self, name, trial=True, holder="USER-DSN", **kw):
        """Disney+: main lease of `holder` (pane UB), trial on --service disney (Netflix trial stays off)."""
        e = Env(name, **kw)
        (e.dir / "trial.py").write_text(FAKE_TRIAL)
        if holder:
            self.assertEqual(e.run("grant", holder, UB, "--service", "disney", admin=True)[0], 0)
        if trial:
            self.assertEqual(e.run("trial", "on", "--service", "disney", admin=True), (0, "Disney+ trial on\n", ""))
        return e

    def dtrial(self, e):
        f = e.dir / "state/lease-disney-trial.json"
        return json.loads(f.read_text()) if f.exists() else {}

    def test_17_user_prefix(self):
        """#229 (1): a main holder whose task starts with USER- (USER-DSN) gets a Netflix trial; others not."""
        e = self.env("t17", ub_minutes=None)
        self.assertEqual(e.run("grant", "USER-DSN", UB, admin=True)[0], 0)
        self.assertEqual(e.run("grant", "QA-T", "qa", "--slot", "trial", admin=True)[0], 0)
        rc, out, err = e.run("run", "--slot", "trial", "--", *self.fake(e, "ok", "rel"))
        self.assertEqual(rc, 0, out + err)
        self.assertNotIn("LEASE WARN", err)
        self.assertEqual(e.run("return", "--slot", "trial"), (0, "returned QA-T (trial)\n", ""))
        self.assertEqual(e.run("return", pane=UB)[0], 0)
        for task in ("QA-X", "BROWSE-USER-1", "user-dsn", "USER"):
            with self.subTest(task=task):
                self.assertEqual(e.run("grant", task, UB, admin=True)[0], 0)
                rc, out, _ = e.run("grant", "QA-T", "qa", "--slot", "trial", admin=True)
                self.assertEqual((rc, out), (1, f"LEASE FAIL the trial slot needs the main Netflix lease held by a USER- task; main holder: {task}\n"))
                self.assertEqual(e.run("return", pane=UB)[0], 0)
        self.assertEqual(sorted(p.name for p in (e.dir / "state").glob("*-disney*")), [])  # Disney+ untouched

    def test_18_disney_two(self):
        """#229 (2): Disney+ trial: off by default, own files; main and trial play at once; a 3rd is refused."""
        e = self.denv("t18", trial=False)
        rc, out, _ = e.run("grant", "QA-D", "qa", "--slot", "trial", "--service", "disney", admin=True)
        self.assertEqual((rc, out), (1, "LEASE FAIL Disney+ trial is off; lead runs: nflease.py trial on --service disney\n"))
        self.assertEqual(e.run("trial", "on", "--service", "disney")[0], 1)  # qa is not lead
        self.assertEqual(e.run("trial", "on", "--service", "disney", admin=True), (0, "Disney+ trial on\n", ""))
        rc, out, _ = e.run("grant", "QA-D", "platform", "--slot", "trial", "--service", "disney", admin=True)
        self.assertEqual((rc, out), (1, f"LEASE FAIL the trial slot is only for the qa pane ({A}); not {B}\n"))
        rc, out, _ = e.run("grant", "QA-D", "qa", "--slot", "trial", "--service", "disney", admin=True)
        self.assertRegex(out, rf"^granted QA-D to {A} until \d\d:\d\d \(trial, disney\)\n$")
        msg = e.messages()[-1]
        self.assertTrue(msg.startswith(f"agent prompt {A} DISNEY+ 試用核准 QA-D"), msg)
        self.assertIn("nflease.py run --service disney --slot trial --", msg)
        self.assertIn("nflease.py return --service disney --slot trial", msg)
        # the Netflix trial is still off and has no state; the Disney+ files are its own
        rc, out, _ = e.run("grant", "QA-T", "qa", "--slot", "trial", admin=True)
        self.assertEqual((rc, out), (1, "LEASE FAIL Netflix trial is off; lead runs: nflease.py trial on\n"))
        self.assertEqual(sorted(p.name for p in (e.dir / "state").glob("*.json")),
                         ["lease-disney-trial.json", "lease-disney.json", "trial-disney.json"])
        # main and trial at once; the trial ends, the main playback gets no signal
        mpid, mmark = e.dir / "m.pid", e.dir / "m.mark"
        pm = self.bg(e, ["run", "--service", "disney", "--", *self.fake(e, f"pid={mpid}", "dok", "wait=6", f"mark={mmark}", "rel")], UB)
        self.wait_pid(mpid)
        rc, out, err = e.run("run", "--service", "disney", "--slot", "trial", "--", *self.fake(e, "dok", "rel"))
        self.assertEqual(rc, 0, out + err)
        self.assertNotIn("LEASE WARN", err)
        self.assertIsNone(pm.poll())
        st = e.run("status")[1]
        self.assertIn("disney running: USER-DSN", st)
        self.assertRegex(st, rf"(?m)^disney trial holder: QA-D {A} since .* runs 1$")
        self.assertIn("disney trial: on", st)
        self.assertNotIn("\ntrial", "\n" + st)  # no Netflix trial lines
        # a 3rd Disney+ lease: refused in both slots
        rc, out, _ = e.run("grant", "QA-E", "qa", "--slot", "trial", "--service", "disney", admin=True)
        self.assertEqual(rc, 1)
        self.assertIn(f"trial slot already held by QA-D {A} since", out)
        self.assertIn("at most 2 Disney+ leases", out)
        rc, out, _ = e.run("grant", "QA-E", "platform", "--service", "disney", admin=True)
        self.assertIn(f"lease already held by USER-DSN {UB}", out)
        out, err = pm.communicate(timeout=30)
        self.assertEqual(pm.returncode, 0, out + err)
        self.assertFalse(mmark.exists())
        self.assertEqual(e.run("return", "--service", "disney", pane=UB)[0], 0)
        rc, out, _ = e.run("grant", "QA-E", "platform", "--service", "disney", admin=True)
        self.assertEqual((rc, out), (1, "LEASE FAIL Disney+ trial slot is held by QA-D " + A +
                                     "; at most 2 Disney+ leases: return or revoke it (--slot trial) first\n"))
        # Netflix: a 2nd lease is independent of the Disney+ slots
        self.assertEqual(e.run("grant", "QA-N", "platform", admin=True)[0], 0)
        self.assertEqual(e.run("return", "--service", "disney", "--slot", "trial"), (0, "returned QA-D (trial)\n", ""))
        self.assertTrue(any(m.startswith(f"agent prompt {LEAD} DISNEY+ 試用歸還 QA-D") for m in e.messages()))

    def test_19_disney_quota(self):
        """#229 (3): PlayError::Quota in the Disney+ trial: stop at once, block, tell lead and the
        coordinator, no unblock for 10 min; the main slot and Netflix are not affected."""
        e = self.denv("t19")
        self.assertEqual(e.run("grant", "QA-D", "qa", "--slot", "trial", "--service", "disney", admin=True)[0], 0)
        t0 = time.time()
        rc, out, err = e.run("run", "--service", "disney", "--slot", "trial", "--", *self.fake(e, "quota", "wait=20", "intrel"))
        self.assertLess(time.time() - t0, 10)
        self.assertIn("LEASE WARN DISNEY+ 試用 Quota：QA-D", err)
        b = self.dtrial(e)["blocked"]
        self.assertEqual(b["reason"], "Quota")
        self.assertIn("stopped: Quota", b["note"])
        msgs = e.messages()
        for pane in (LEAD, COORD):
            self.assertTrue(any(m.startswith(f"agent prompt {pane} DISNEY+ 試用 Quota：QA-D") and
                                "unblock --service disney --slot trial" in m for m in msgs), msgs)
        self.assertEqual(e.run("return", "--service", "disney", "--slot", "trial")[0], 0)
        rc, out, _ = e.run("grant", "QA-D2", "qa", "--slot", "trial", "--service", "disney", admin=True)
        self.assertEqual(rc, 1)
        self.assertIn("trial blocked by Quota", out)
        self.assertIn("unblock --service disney --slot trial", out)
        rc, out, _ = e.run("unblock", "--slot", "trial", "--service", "disney", admin=True)
        self.assertEqual(rc, 1)
        self.assertRegex(out, r"^LEASE FAIL Quota at \d\d:\d\d:\d\d; wait until \d\d:\d\d:\d\d \(10 min\)")
        self.assertRegex(e.run("status")[1], r"(?m)^disney trial BLOCKED: Quota at .*; lead may clear after ")
        self.assertEqual(e.state("disney")["holder"]["task"], "USER-DSN")  # the main slot stays
        self.assertNotIn("blocked", e.state("disney"))
        # Netflix: not blocked by the Disney+ quota (a USER- main holder, trial on)
        self.assertEqual(e.run("grant", "USER-BROWSE", UB, admin=True)[0], 0)
        self.assertEqual(e.run("trial", "on", admin=True)[0], 0)
        self.assertEqual(e.run("grant", "QA-T", "qa", "--slot", "trial", admin=True)[0], 0)
        t = self.dtrial(e)
        t["blocked"]["ts"] -= 601  # 10 min later
        (e.dir / "state/lease-disney-trial.json").write_text(json.dumps(t))
        self.assertEqual(e.run("unblock", "--slot", "trial", "--service", "disney", admin=True), (0, "cleared trial block (Quota)\n", ""))
        self.assertEqual(e.run("grant", "QA-D2", "qa", "--slot", "trial", "--service", "disney", admin=True)[0], 0)
        self.assertNotIn("blocked", self.trial(e))  # the Netflix trial slot has no block

    def test_20_disney_unreleased(self):
        """#229 (4): the Disney+ license line without "license released" blocks the Disney+ trial."""
        e = self.denv("t20")
        self.assertEqual(e.run("grant", "QA-D", "qa", "--slot", "trial", "--service", "disney", admin=True)[0], 0)
        rc, out, err = e.run("run", "--service", "disney", "--slot", "trial", "--", *self.fake(e, "dok"))
        self.assertEqual(rc, 0, out + err)
        self.assertIn("LEASE WARN DISNEY+ 試用警告", err)
        t = self.dtrial(e)
        self.assertEqual(t["blocked"]["reason"], "unreleased")
        self.assertIn("[disney] license without license released", t["unreleased"])
        self.assertRegex(e.run("status")[1], r"(?m)^disney trial BLOCKED: unreleased .*\n(.*\n)*disney trial UNRELEASED: ")
        # the main grant still works but warns lead
        self.assertEqual(e.run("return", "--service", "disney", "--slot", "trial")[0], 0)
        self.assertEqual(e.run("return", "--service", "disney", pane=UB)[0], 0)
        rc, out, err = e.run("grant", "USER-DSN", UB, "--service", "disney", admin=True)
        self.assertEqual(rc, 0, out)
        self.assertIn("LEASE WARN DISNEY+ 原路核准 USER-DSN，但第 2 路有未解除的警示", err)
        self.assertEqual(e.run("unblock", "--slot", "trial", "--service", "disney", admin=True), (0, "cleared trial block (unreleased)\n", ""))
        # Netflix lines in a Disney+ trial: no license seen (dok missing), no block
        self.assertEqual(e.run("grant", "QA-D2", "qa", "--slot", "trial", "--service", "disney", admin=True)[0], 0)
        rc, out, err = e.run("run", "--service", "disney", "--slot", "trial", "--", *self.fake(e, "ok"))
        self.assertEqual(rc, 0, out + err)
        self.assertNotIn("blocked", self.dtrial(e))

    def test_21_disney_cross(self):
        """#229 (5): Disney+ returns and revokes in turn, expiry, the main slot gets no signal."""
        e = self.denv("t21")
        self.assertEqual(e.run("grant", "QA-D", "qa", "--slot", "trial", "--service", "disney", admin=True)[0], 0)
        mpid, mmark, tpid, tmark = (e.dir / n for n in ("m.pid", "m.mark", "t.pid", "t.mark"))
        pm = self.bg(e, ["run", "--service", "disney", "--", *self.fake(e, f"pid={mpid}", "dok", "wait=8", f"mark={mmark}", "rel")], UB)
        pt = self.bg(e, ["run", "--service", "disney", "--slot", "trial", "--",
                         *self.fake(e, f"pid={tpid}", "dok", "wait=20", f"mark={tmark}", "intrel")], A)
        self.wait_pid(mpid), self.wait_pid(tpid)
        rc, out, _ = e.run("return", "--service", "disney", "--slot", "trial")
        self.assertEqual((rc, out), (1, "LEASE FAIL the trial playback is still running; wait for it to end (or lead revokes it)\n"))
        rc, out, _ = e.run("revoke", "test", "--service", "disney", "--slot", "trial", admin=True)
        self.assertEqual(rc, 0, out)
        self.assertIn("sent SIGINT to trial playback pid", out)
        self.assertIn(f"revoked QA-D from {A} (trial)", out)
        pt.communicate(timeout=30)
        self.assertTrue(tmark.exists())
        self.assertIsNone(pm.poll())
        out, err = pm.communicate(timeout=30)
        self.assertEqual(pm.returncode, 0, out + err)
        self.assertFalse(mmark.exists())
        self.assertNotIn("blocked", self.dtrial(e))
        self.assertTrue(any(m.startswith(f"agent prompt {A} DISNEY+ 試用租約 QA-D 已收回（test）") for m in e.messages()))
        # the main holder returns: the trial holder stays but cannot play (no USER- main holder)
        self.assertEqual(e.run("grant", "QA-D2", "qa", "--slot", "trial", "--service", "disney", admin=True)[0], 0)
        self.assertEqual(e.run("return", "--service", "disney", pane=UB)[0], 0)
        self.assertEqual(self.dtrial(e)["holder"]["task"], "QA-D2")
        rc, out, _ = e.run("run", "--service", "disney", "--slot", "trial", "--", *self.fake(e, "dok", "rel"))
        self.assertEqual((rc, out), (1, "LEASE FAIL the trial slot needs the main Disney+ lease held by a USER- task; main holder: none\n"))
        self.assertEqual(e.run("revoke", "--service", "disney", "--slot", "trial", admin=True), (0, f"revoked QA-D2 from {A} (trial)\n", ""))
        # expiry
        self.assertEqual(e.run("grant", "USER-DSN", UB, "--service", "disney", admin=True)[0], 0)
        self.assertEqual(e.run("grant", "QA-D3", "qa", "--slot", "trial", "--service", "disney", "--minutes", "0", admin=True)[0], 0)
        rc, out, _ = e.run("run", "--service", "disney", "--slot", "trial", "--", *self.fake(e, "dok", "rel"))
        self.assertRegex(out, r"^LEASE FAIL trial lease expired at \d\d:\d\d; run nflease.py return --service disney --slot trial\n$")
        self.assertIn("(EXPIRED)", e.run("status", "--service", "disney", "--slot", "trial")[1])
        self.assertEqual(e.run("return", "--service", "disney", "--slot", "trial")[0], 0)
        self.assertEqual(e.state("disney")["holder"]["task"], "USER-DSN")

    def test_22_disney_abnormal(self):
        """#229 (5): the Disney+ trial wrapper is SIGKILLed: death signal, blocked, told; a reused pid gets nothing."""
        e = self.denv("t22")
        self.assertEqual(e.run("grant", "QA-D", "qa", "--slot", "trial", "--service", "disney", admin=True)[0], 0)
        mpid, mmark, tpid, tmark = (e.dir / n for n in ("m.pid", "m.mark", "t.pid", "t.mark"))
        pm = self.bg(e, ["run", "--service", "disney", "--", *self.fake(e, f"pid={mpid}", "dok", "wait=6", f"mark={mmark}", "rel")], UB)
        pt = self.bg(e, ["run", "--service", "disney", "--slot", "trial", "--",
                         *self.fake(e, f"pid={tpid}", "dok", "wait=30", f"mark={tmark}", "intrel")], A)
        self.wait_pid(mpid)
        child = self.wait_pid(tpid)
        pt.kill()
        pt.communicate(timeout=10)
        self.assertTrue(self.wait_file(tmark, 5), "the playback got no SIGINT after its wrapper died")
        for _ in range(100):
            if start_time(child) is None:
                break
            time.sleep(0.05)
        rc, out, _ = e.run("return", "--service", "disney", "--slot", "trial")
        self.assertEqual(rc, 1)
        self.assertIn(f'"DISNEY+ 試用異常 QA-D" (lead runs revoke --service disney --slot trial)', out)
        self.assertEqual(self.dtrial(e)["blocked"]["reason"], "abnormal")
        self.assertEqual(sum(m.startswith((f"agent prompt {LEAD} DISNEY+ 試用異常結束", f"agent prompt {COORD} DISNEY+ 試用異常結束"))
                             for m in e.messages()), 2)
        other = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(30)"])  # stands for a reused pid
        try:
            t = self.dtrial(e)
            t["running_pid"] = other.pid  # the recorded start time stays the dead child's
            (e.dir / "state/lease-disney-trial.json").write_text(json.dumps(t))
            rc, out, _ = e.run("revoke", "--service", "disney", "--slot", "trial", admin=True)
            self.assertEqual(rc, 0, out)
            self.assertNotIn("SIGINT", out)
            self.assertIn("trial stays blocked (abnormal)", out)
            self.assertIn("unblock --service disney --slot trial", out)
            self.assertIsNone(other.poll())
        finally:
            other.kill()
            other.wait()
        out, err = pm.communicate(timeout=30)
        self.assertEqual(pm.returncode, 0, out + err)
        self.assertFalse(mmark.exists())  # the main playback got no signal
        self.assertEqual(e.run("grant", "QA-D2", "qa", "--slot", "trial", "--service", "disney", admin=True)[0], 1)
        self.assertEqual(e.run("unblock", "--service", "disney", "--slot", "trial", admin=True), (0, "cleared trial block (abnormal)\n", ""))
        self.assertEqual(e.run("grant", "QA-D2", "qa", "--slot", "trial", "--service", "disney", admin=True)[0], 0)
        self.assertEqual(e.state("disney")["holder"]["task"], "USER-DSN")
        self.assertEqual(sorted(p.name for p in (e.dir / "state").glob("*.lock")),
                         ["account-disney.lock", "lease-disney-trial.lock", "lease-disney.lock",
                          "state-disney-trial.lock", "state-disney.lock"])

    # TD-LEASE-APPLETV (issue #1006): the Apple TV trial slot, the same rules as Disney+.
    def test_23_appletv_quota(self):
        """The "[appletv] quota:" line stops the Apple TV trial and blocks only the Apple TV trial slot."""
        svc = ("--service", "appletv")
        e = self.env("t23", trial=False)  # Netflix: USER-BROWSE holds the main slot
        self.assertEqual(e.run("grant", "USER-ATV", UB, *svc, admin=True)[0], 0)
        self.assertEqual(e.run("grant", "QA-V", "qa", "--slot", "trial", *svc, admin=True),
                         (1, "LEASE FAIL Apple TV trial is off; lead runs: nflease.py trial on --service appletv\n", ""))
        self.assertEqual(e.run("trial", "on", *svc, admin=True), (0, "Apple TV trial on\n", ""))
        self.assertEqual(e.run("grant", "QA-V", "qa", "--slot", "trial", *svc, admin=True)[0], 0)
        t0 = time.time()
        rc, out, err = e.run("run", *svc, "--slot", "trial", "--", *self.fake(e, "aok", "aquota", "wait=20", "intrel"))
        self.assertLess(time.time() - t0, 10)
        self.assertIn("LEASE WARN APPLE TV 試用 Quota：QA-V", err)
        t = json.loads((e.dir / "state/lease-appletv-trial.json").read_text())
        self.assertEqual(t["blocked"]["reason"], "Quota")
        self.assertIn("stopped: Quota", t["blocked"]["note"])
        self.assertEqual(e.run("return", *svc, "--slot", "trial")[0], 0)
        self.assertRegex(e.run("status")[1], r"(?m)^appletv trial BLOCKED: Quota at ")
        rc, out, _ = e.run("unblock", *svc, "--slot", "trial", admin=True)
        self.assertEqual(rc, 1)
        self.assertIn("(10 min)", out)
        self.assertEqual(e.state("appletv")["holder"]["task"], "USER-ATV")  # the main slot stays
        self.assertEqual(sorted(p.name for p in (e.dir / "state").glob("*.json")),
                         ["lease-appletv-trial.json", "lease-appletv.json", "lease.json", "trial-appletv.json"])
        self.assertEqual(sorted(p.name for p in (e.dir / "state").glob("*-appletv*.lock")),
                         ["account-appletv.lock", "lease-appletv-trial.lock", "state-appletv-trial.lock"])


def start_time(pid):
    try:
        return int(Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()[19])
    except (OSError, IndexError, ValueError):
        return None


def norm(text, root):
    text = text.replace(str(root), "<ROOT>")
    text = re.sub(r"\d{4}-\d\d-\d\d \d\d:\d\d:\d\d", "<TIME>", text)
    text = re.sub(r"\b\d\d:\d\d(:\d\d)?\b", "<HM>", text)
    text = re.sub(r"pid \d+", "pid <N>", text)
    return re.sub(r"\b\d+ s\b", "<N> s", text)


def steps(e):
    """The Netflix usage before M4 (no --service): grant, run, return, status, revoke."""
    out = []

    def r(label, *a, **k):
        rc, so, se = e.run(*a, **k)
        out.append(f"## {label} rc={rc}\n{so}{se}")
    r("status empty", "status")
    r("run no lease", "run", "--", *e.play("ok", "rel"))
    r("grant not lead", "grant", "M4-A", "qa")
    r("grant", "grant", "M4-A", "qa", admin=True)
    r("grant second", "grant", "M4-B", "platform", admin=True)
    r("status held", "status")
    r("run other pane", "run", "--", *e.play("ok", "rel"), pane=B)
    r("run released", "run", "--", *e.play("ok", "rel"))
    r("run gap", "run", "--", *e.play("ok", "rel"))
    r("status after run", "status")
    r("return other pane", "return", pane=B)
    r("return", "return", "done")
    r("status returned", "status")
    r("grant minutes", "grant", "M4-C", "qa", "--minutes", "5", admin=True)
    r("revoke", "revoke", "test", admin=True)
    r("revoke none", "revoke", admin=True)
    r("status end", "status")
    out.append("## herdr\n" + "\n".join(e.messages()))
    return out


@LINUX_ONLY
class Compat(unittest.TestCase):
    """REQ-MSV-031: Netflix without --service: the same output as before M4."""

    def test_same_as_before(self):
        old = TOP / "old"
        shutil.rmtree(old, ignore_errors=True)
        (old / "tools/hooks").mkdir(parents=True)
        r = subprocess.run(["git", "-C", str(ROOT), "show", f"{BASE}:tools/nflease.py"], capture_output=True, text=True)
        if r.returncode:
            self.skipTest(f"git show {BASE}:tools/nflease.py failed")
        (old / "tools/nflease.py").write_text(r.stdout)
        shutil.copy(ROOT / "tools/hooks/roles.json", old / "tools/hooks/roles.json")
        before = steps(Env("compat-old", gap="300", tool=old / "tools/nflease.py"))
        after = steps(Env("compat-new", gap="300"))
        # the old tool wrote the lead pane into its "no lease" hint; now it comes from roles.json (LEAD-PANE)
        before = [norm(x, old).replace("herdr agent prompt w1A:p8 ", f"herdr agent prompt {LEAD} ") for x in before]
        # the one intended change: `status` without --service also lists the other services ("disney ...", "appletv ...")
        after = [re.sub(r"(?m)^(disney|appletv) .*\n", "", norm(x, ROOT)) for x in after]
        if os.environ.get("NF_LEASE_COMPAT_OUT"):
            Path(os.environ["NF_LEASE_COMPAT_OUT"]).write_text("\n".join(after) + "\n")
        for b, a in zip(before, after):
            self.assertEqual(a, b)
        self.assertEqual(len(before), len(after))


# TD-NFLEASE-WIN (issue #469). Fake ssh: runs the home side of the tool on this machine. Files in its
# directory make it fail: `offline` (ssh cannot connect), `drop` (cut before the command runs),
# `mute` (the command runs, the reply is lost). The word before the command is the host; its ticket is
# in the directory of that name (no host: home).
FAKE_SSH = """import os, shlex, subprocess, sys
from pathlib import Path
here = Path(__file__).parent
remote = sys.argv[-1]
host = sys.argv[-2] if len(sys.argv) > 2 else "home"
with open(here / "ssh.log", "a", encoding="utf-8") as f:
    f.write(host + ": " + remote + "\\n")
if (here / "offline").exists() or (here / "drop").exists():
    sys.exit(255)
words = shlex.split(remote)
rest = words[next(i for i, w in enumerate(words) if w.endswith("nflease.py")) + 1:]
env = {**os.environ, "NF_LEASE_DIR": str(here / host), "NF_LEASE_ROLE": "home"}
env.pop("HERDR_PANE_ID", None)
r = subprocess.run([sys.executable, "-I", os.environ["FAKE_TOOL"], *rest], env=env, input=sys.stdin.buffer.read(),
                   capture_output=True, timeout=60)
if (here / "mute").exists():
    sys.exit(255)
sys.stdout.buffer.write(r.stdout)
sys.stderr.buffer.write(r.stderr)
sys.exit(r.returncode)
"""
FAKE_HERDR_PY = """import os, sys
with open(os.environ["HERDR_LOG"], "a", encoding="utf-8") as f:
    f.write(" ".join(sys.argv[1:]).replace("\\n", " ") + "\\n")
"""
# The fake player of home: CTRL_BREAK (SIGINT elsewhere) ends a wait; "intrel" then releases the
# license; "deaf" ignores the signal; "pid=F" writes its pid.
FAKE_HOME_PLAY = """import os, signal, sys, time
stop = []
sig = signal.SIGBREAK if sys.platform == "win32" else signal.SIGINT
signal.signal(sig, lambda *a: stop.append(1))
for w in sys.argv[1:]:
    if w == "deaf":
        signal.signal(sig, signal.SIG_IGN)
    elif w.startswith("pid="):
        open(w[4:], "w").write(str(os.getpid()))
    elif w.startswith("wait="):
        end = time.time() + float(w[5:])
        while not stop and time.time() < end:
            time.sleep(0.02)
    elif w == "intrel":
        if stop:
            print("license released", flush=True)
    else:
        print({"ok": "license ok: 3 usable key(s)", "rel": "license released", "e123": "license failed: E123"}[w],
              file=sys.stderr, flush=True)
"""
HP = "w9:p1"  # the holder's pane on home
# The home tool with a player start that takes long and then fails: <starting> <go> <keep|lost> <tool> args.
# `lost` removes the revoke mark just before the failure.
FAKE_SLOW_START = """import json, os, runpy, subprocess, sys, time
from pathlib import Path
starting, go, mode, tool = sys.argv[1:5]

def popen(*a, **k):
    Path(starting).write_text("")
    while not os.path.exists(go):
        time.sleep(0.05)
    if mode == "lost":
        f = Path(os.environ["NF_LEASE_DIR"]) / "ticket-netflix.json"
        t = json.loads(f.read_text(encoding="utf-8"))
        del t["revoke"]
        f.write_text(json.dumps(t), encoding="utf-8")
    raise OSError("fake start failure")

subprocess.Popen = popen
sys.argv = [tool, *sys.argv[5:]]
runpy.run_path(tool, run_name="__main__")
"""


def alive(pid):
    if not WIN:
        return start_time(pid) is not None
    import ctypes
    k = ctypes.windll.kernel32
    k.OpenProcess.restype = ctypes.c_void_p
    k.WaitForSingleObject.argtypes = [ctypes.c_void_p, ctypes.c_uint]
    k.CloseHandle.argtypes = [ctypes.c_void_p]
    h = k.OpenProcess(0x100000, False, pid)  # SYNCHRONIZE
    if not h:
        return False
    try:
        return k.WaitForSingleObject(h, 0) == 0x102  # WAIT_TIMEOUT
    finally:
        k.CloseHandle(h)


class Home(unittest.TestCase):
    """TD-NFLEASE-WIN: the holder is recorded on the local side, home plays with a one-time ticket."""

    def setUp(self):
        self.dir = TOP / f"home-{self._testMethodName}"
        shutil.rmtree(self.dir, ignore_errors=True)
        (self.dir / "local").mkdir(parents=True)
        (self.dir / "home").mkdir()
        (self.dir / "x1").mkdir()
        for name, text in (("ssh.py", FAKE_SSH), ("herdr.py", FAKE_HERDR_PY), ("play.py", FAKE_HOME_PLAY)):
            (self.dir / name).write_text(text, encoding="utf-8")
        self.env = {**os.environ, "NF_LEASE_GAP": "0", "NF_STOP_WAIT": "2", "NF_REVOKE_WAIT": "15",
                    "NF_HOME_SSH": shlex.join([Path(sys.executable).as_posix(), "-I", (self.dir / "ssh.py").as_posix()]),
                    "NF_HOME_ROOT": "some dir/omniplay", "NF_HOME_PYTHON": "py-on-home", "FAKE_TOOL": str(TOOL),
                    "HERDR_BIN_PATH": str(self.dir / "herdr.py"), "HERDR_LOG": str(self.dir / "herdr.log"),
                    "NF_WATCHDOG_DIR": str(self.dir / "watchdog")}  # not the real one: a real paused-home refuses
        self.env.update(NF_X1_SSH=self.env["NF_HOME_SSH"] + " x1", NF_X1_ROOT="x1 dir/omniplay", NF_X1_PYTHON="py-on-x1")
        self.env.pop("NF_LEASE_ADMIN", None)

    def tool(self, side, args, pane):
        env = {**self.env, "NF_LEASE_DIR": str(self.dir / side), "NF_LEASE_ROLE": "local" if side == "local" else "home"}
        env.pop("HERDR_PANE_ID", None)
        if pane:
            env["HERDR_PANE_ID"] = pane
        return [sys.executable, "-I", str(TOOL), *args], env

    def call(self, side, args, pane, data=None):
        cmd, env = self.tool(side, args, pane)
        r = subprocess.run(cmd, env=env, input=data, capture_output=True, encoding="utf-8", errors="replace", timeout=90)
        return r.returncode, r.stdout, r.stderr

    def lead(self, *args):
        return self.call("local", args, LEAD)

    def home(self, *args, pane=HP):
        return self.call("home", args, pane)

    def grant(self, *more, task="QA-H"):
        rc, out, err = self.lead("grant", task, HP, "--machine", "home", *more)
        self.assertEqual(rc, 0, out + err)
        return out

    def play(self, *words):
        return ["run", "--", sys.executable, "-I", str(self.dir / "play.py"), *words]

    def coord(self, *args):
        return self.call("local", args, COORD)

    def test_00_coordinator_grant(self):
        rc, out, err = self.coord("grant", "QA-H", HP, "--machine", "home", "--minutes", "30")
        self.assertEqual(rc, 0, out + err)
        self.assertRegex(out, rf"^granted QA-H to home {HP} until \d\d:\d\d, 120 s\n$")
        self.assertEqual(self.json("local/lease.json")["holder"]["by"], "coordinator")
        self.assertIn("coordinator", (self.dir / "local/grants.log").read_text(encoding="utf-8"))
        self.assertIn(f"agent prompt {LEAD} NETFLIX QA-H 自領租約", (self.dir / "herdr.log").read_text(encoding="utf-8"))

    def test_00_coordinator_other_holder(self):
        self.grant()
        rc, out, _ = self.coord("grant", "QA-X", "w9:p2", "--machine", "home", "--minutes", "10")
        self.assertEqual(rc, 1)
        self.assertIn("lease already held by QA-H", out)

    def test_00_coordinator_over_30(self):
        rc, out, _ = self.coord("grant", "QA-H", HP, "--machine", "home", "--minutes", "31")
        self.assertEqual(rc, 1)
        self.assertIn("at most 30 minutes", out)
        self.assertNotIn("holder", self.json("local/lease.json") if (self.dir / "local/lease.json").exists() else {})

    def bg(self, *words):
        """A running playback on home: (wrapper process, the player's pid)."""
        f = self.dir / "play.pid"
        cmd, env = self.tool("home", self.play(f"pid={f}", *words), HP)
        p = subprocess.Popen(cmd, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, encoding="utf-8", errors="replace")
        self.addCleanup(lambda: (p.poll() is None and p.kill(), p.communicate()))
        for _ in range(200):
            if f.exists() and f.read_text():
                return p, int(f.read_text())
            time.sleep(0.05)
        self.fail("the playback did not start: " + str(p.communicate(timeout=10)))

    def json(self, rel):
        f = self.dir / rel
        return json.loads(f.read_text(encoding="utf-8")) if f.exists() else {}

    def local(self):
        return self.json("local/lease.json")

    def ticket(self):
        return self.json("home/ticket-netflix.json")

    def edit(self, rel, fn):
        d = self.json(rel)
        fn(d)
        (self.dir / rel).write_text(json.dumps(d), encoding="utf-8")

    def test_01_flow(self):
        out = self.grant()
        self.assertRegex(out, rf"^granted QA-H to home {HP} until \d\d:\d\d, 120 s\n$")
        h = self.local()["holder"]
        self.assertEqual((h["machine"], h["max_seconds"], h["delivered"]), ("home", 120, True))
        self.assertAlmostEqual(h["expires_ts"], time.time() + 1800, delta=60)
        self.assertEqual(self.ticket()["state"], "ready")
        self.assertIn('py-on-home -I -X utf8 "some dir/omniplay/tools/nflease.py" receive --service netflix',
                      (self.dir / "ssh.log").read_text(encoding="utf-8"))
        self.assertIn(f"--machine home agent prompt {HP} NETFLIX 核准 QA-H", (self.dir / "herdr.log").read_text(encoding="utf-8"))
        self.assertRegex(self.lead("status")[1], rf"(?m)^holder: QA-H {HP} .* machine=home state=ready$")
        self.assertRegex(self.home("status")[1], rf"(?m)^ticket: QA-H {HP} state=ready expires \d\d:\d\d:\d\d max 120 s$")
        rc, out, err = self.home(*self.play("ok", "rel"))
        self.assertEqual(rc, 0, out + err)
        self.assertIn("playback ended (license released)", out)
        rc, out, _ = self.home(*self.play("ok", "rel"))  # one ticket plays once
        self.assertEqual(rc, 1)
        self.assertIn("the ticket of QA-H is ended", out)
        rc, out, _ = self.home("return", "done")
        self.assertEqual(rc, 0, out)
        self.assertIn("comment on the task's issue", out)
        self.assertEqual(self.local()["holder"]["task"], "QA-H")  # only lead releases
        rc, out, err = self.lead("collect")
        self.assertEqual((rc, out), (0, f"collected QA-H from home {HP}: ticket returned, license released\n"), err)
        d = self.local()
        self.assertNotIn("holder", d)
        self.assertNotIn("home_unreleased", d)
        self.assertAlmostEqual(d["last_end"], time.time(), delta=60)

    def test_02_refusals(self):
        rc, out, _ = self.home(*self.play("ok", "rel"))
        self.assertEqual(rc, 1)
        self.assertIn("no ticket", out)
        self.grant()
        self.assertIn(f"not you (w9:p2)", self.home(*self.play("ok"), pane="w9:p2")[1])
        self.assertIn("no ticket", self.home("run", "--service", "disney", "--", "x")[1])
        self.assertIn("home has no trial slot", self.home("run", "--slot", "trial", "--", "x")[1])
        rc, out, _ = self.home("run", "--", str(self.dir / "no-such-player"))
        self.assertEqual(rc, 1)
        self.assertIn("cannot start", out)
        self.assertEqual(self.ticket()["state"], "ready")  # nothing ran
        self.edit("home/ticket-netflix.json", lambda t: t.update(expires_ts=time.time() - 1))
        self.assertIn("the ticket expired", self.home(*self.play("ok"))[1])
        for cmd in (["grant", "T", HP], ["revoke"], ["collect"], ["confirm"], ["trial", "on"], ["unblock"]):
            rc, out, _ = self.home(*cmd, pane=LEAD)
            self.assertEqual((rc, out), (1, f"LEASE FAIL {cmd[0]} runs only on lead's machine, not on home\n"))
        self.assertEqual(self.lead("receive")[1], "LEASE FAIL receive runs only on home\n")
        for cmd in ("receive", "report", "withdraw"):  # not for a pane on home
            self.assertIn("only for lead's machine", self.home(cmd)[1])

    def test_03_one_playback_across_machines(self):
        self.grant()
        rc, out, _ = self.lead("grant", "QA-L", A)
        self.assertEqual(rc, 1)
        self.assertIn(f"lease already held by QA-H {HP}", out)
        self.assertIn("lease is held by QA-H on home", self.call("local", ["run", "--", "x"], HP)[1])
        self.assertIn("lead runs: nflease.py collect", self.call("local", ["return"], HP)[1])
        self.assertEqual(self.lead("trial", "on")[0], 0)
        self.assertEqual(self.lead("collect")[0], 0)  # unused: withdrawn, then released
        self.assertEqual(self.ticket()["state"], "revoked")
        self.assertIn("the ticket of QA-H is revoked", self.home(*self.play("ok"))[1])
        self.assertNotIn("last_end", self.local())
        self.assertEqual(self.lead("grant", "QA-L", A)[0], 0)
        rc, out, _ = self.lead("grant", "QA-H2", HP, "--machine", "home")
        self.assertEqual(rc, 1)
        self.assertIn("1 playback across the 2 machines", out)
        self.assertIn("role of this machine", self.lead("grant", "QA-H2", "qa", "--machine", "home")[1])
        rc, out, _ = self.call("local", ["grant", "QA-H2", HP, "--machine", "home"], A)
        self.assertEqual(rc, 1)
        self.assertIn("only lead", out)

    def test_04_time_limit(self):
        self.grant("--seconds", "2")
        t0 = time.time()
        rc, out, err = self.home(*self.play("ok", "wait=60", "intrel"))
        self.assertLess(time.time() - t0, 20)
        self.assertIn("stopping the playback (time limit)", err)
        self.assertIn("playback ended (license released)", out, err)
        self.assertEqual(self.ticket()["result"]["stopped"], "time limit")

    def test_05_expiry_while_playing(self):
        self.grant()
        self.edit("home/ticket-netflix.json", lambda t: t.update(expires_ts=time.time() + 3))
        rc, out, err = self.home(*self.play("ok", "wait=60", "intrel"))
        self.assertIn("playback ended (license released)", out, err)

    def test_06_revoke_while_playing(self):
        self.grant()
        p, pid = self.bg("ok", "wait=60", "intrel")
        rc, out, _ = self.lead("collect")
        self.assertEqual(rc, 1)
        self.assertIn("still runs on home; holder kept", out)
        self.assertIn("holder", self.local())
        rc, out, err = self.lead("revoke", "test")
        self.assertEqual((rc, out), (0, f"revoked QA-H from home {HP}: ticket ended, license released, stopped: revoked: test\n"), err)
        out, err = p.communicate(timeout=30)
        self.assertIn("stopping the playback (revoked: test)", err)
        self.assertFalse(alive(pid))
        self.assertNotIn("holder", self.local())
        self.assertNotIn("home_unreleased", self.local())

    def test_07_deaf_player_is_terminated(self):
        self.grant("--seconds", "1")
        rc, out, err = self.home(*self.play("deaf", "ok", "wait=60", "rel"))
        self.assertIn("playback ended (license unreleased)", out, err)
        self.assertEqual(self.ticket()["result"]["stopped"], "time limit (terminated)")
        rc, out, err = self.lead("collect")
        self.assertEqual(rc, 0, out + err)
        self.assertIn("LEASE WARN NETFLIX 警告：QA-H home", err)
        self.assertIn("license unreleased", self.local()["home_unreleased"])
        self.assertIn("UNRELEASED (home", self.lead("status")[1])
        for args in (["grant", "QA-L", A], ["grant", "QA-H2", HP, "--machine", "home"]):
            rc, out, _ = self.lead(*args)
            self.assertEqual(rc, 1, out)
            self.assertIn("unreleased", out)
        self.assertEqual(self.call("local", ["confirm"], A)[0], 1)
        self.assertEqual(self.lead("confirm", "checked")[0], 0)
        self.grant(task="QA-H2")

    def test_08_wrapper_killed(self):
        self.grant()
        p, pid = self.bg("ok", "wait=60", "intrel")
        p.kill()
        p.wait(timeout=10)
        for _ in range(100):
            if not alive(pid):
                break
            time.sleep(0.1)
        self.assertFalse(alive(pid), "the playback outlived its wrapper")
        rc, out, err = self.lead("collect")
        self.assertEqual(rc, 0, out + err)
        self.assertEqual(self.ticket()["result"]["stopped"], "wrapper gone")
        self.assertIn("license unreleased", self.local()["home_unreleased"])

    def test_09_license_lines_and_quota(self):
        self.grant()
        self.assertIn("license unverified", self.home(*self.play())[1])  # neither line: not "released"
        self.assertEqual(self.lead("collect")[0], 0)
        self.assertIn("license unverified", self.local()["home_unreleased"])
        self.assertEqual(self.lead("confirm")[0], 0)
        self.grant()
        t0 = time.time()
        rc, out, err = self.home(*self.play("e123", "wait=60", "intrel"))
        self.assertLess(time.time() - t0, 20)
        self.assertIn("stopping the playback (E123)", err)

    def test_10_grant_cut(self):
        """The connection breaks during `grant`: the holder is kept until `collect` asked home."""
        for flag, state in (("mute", "ready"), ("drop", None)):
            with self.subTest(flag=flag):
                (self.dir / "home/ticket-netflix.json").unlink(missing_ok=True)
                (self.dir / flag).write_text("")
                rc, out, _ = self.lead("grant", "QA-H", HP, "--machine", "home")
                self.assertEqual(rc, 1)
                self.assertIn("the holder is kept", out)
                self.assertIn("holder", self.local())
                self.assertEqual(self.ticket().get("state"), state)
                grant_id = self.local()["holder"]["grant_id"]
                (self.dir / flag).unlink()
                rc, out, err = self.lead("collect")
                self.assertEqual(rc, 0, out + err)
                self.assertNotIn("holder", self.local())
                self.assertEqual(self.ticket()["state"], "revoked")
        # a `receive` of that grant arriving late is refused
        late = {"grant_id": grant_id, "task": "QA-H", "pane": HP, "expires_ts": time.time() + 60,
                "max_seconds": 1, "now": time.time()}
        self.assertIn('"ok": false', self.call("home", ["receive"], None, json.dumps(late))[1])
        late.update(grant_id="other", now=time.time() - 100)
        self.assertIn("the clocks differ", self.call("home", ["receive"], None, json.dumps(late))[1])
        self.assertEqual(self.ticket()["state"], "revoked")

    def test_11_home_unreachable(self):
        self.grant()
        (self.dir / "offline").write_text("")
        for args in (["collect"], ["revoke"], ["revoke", "--force"]):
            with self.subTest(args=args):
                rc, out, _ = self.lead(*args)
                self.assertEqual(rc, 1)
                self.assertIn("the holder is kept", out)
                self.assertIn("holder", self.local())
        self.edit("local/lease.json", lambda d: d["holder"].update(expires_ts=time.time() - 120 - 60 - 5))
        self.assertEqual(self.lead("revoke")[0], 1)  # still needs --force
        rc, out, err = self.lead("revoke", "--force")
        self.assertEqual(rc, 0, out + err)
        self.assertNotIn("holder", self.local())
        self.assertIn("home unreachable", self.local()["home_unreleased"])

    def test_12_lost_ticket_and_gap(self):
        self.grant()
        (self.dir / "home/ticket-netflix.json").unlink()  # home lost a delivered ticket
        self.assertEqual(self.lead("revoke")[0], 0)
        self.assertIn("home lost the ticket", self.local()["home_unreleased"])
        self.assertEqual(self.lead("confirm")[0], 0)
        self.env["NF_LEASE_GAP"] = "300"
        rc, out, _ = self.lead("grant", "QA-H2", HP, "--machine", "home")
        self.assertEqual(rc, 1)
        self.assertRegex(out, r"previous playback ended \d+ s ago")

    def test_13_start_fails_while_revoked(self):
        """Review #473: the player cannot start while `revoke` runs. `keep`: the mark survives the
        failed start. `lost`: home says `ready` again, so `revoke` withdraws once more."""
        for mode in ("keep", "lost"):
            with self.subTest(mode=mode):
                starting, go = self.dir / f"starting-{mode}", self.dir / f"go-{mode}"
                (self.dir / "slow.py").write_text(FAKE_SLOW_START, encoding="utf-8")
                self.grant(task=f"QA-{mode}")
                cmd, env = self.tool("home", self.play(), HP)
                cmd[2:3] = [str(self.dir / "slow.py"), str(starting), str(go), mode, str(TOOL)]
                run = subprocess.Popen(cmd, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
                self.addCleanup(lambda p=run: (p.poll() is None and p.kill(), p.communicate()))
                self.wait_until(starting.exists)
                cmd, env = self.tool("local", ["revoke", "test"], LEAD)
                revoke = subprocess.Popen(cmd, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, encoding="utf-8",
                                          errors="replace")
                self.addCleanup(lambda p=revoke: (p.poll() is None and p.kill(), p.communicate()))
                self.wait_until(lambda: self.ticket().get("revoke"))
                go.write_text("")
                out, err = revoke.communicate(timeout=60)
                self.assertEqual((revoke.returncode, out), (0, f"revoked QA-{mode} from home {HP}: ticket revoked, not used\n"), err)
                self.assertIn(b"cannot start", run.communicate(timeout=30)[0])
                self.assertEqual(self.ticket()["state"], "revoked")
                self.assertNotIn("holder", self.local())
                self.assertIn("is revoked", self.home(*self.play())[1])

    def wait_until(self, ok):
        for _ in range(200):
            with contextlib.suppress(OSError, ValueError):
                if ok():
                    return
            time.sleep(0.05)
        self.fail("timed out")

    def test_14_report_marks_delivered(self):
        """Review #473: the reply of `receive` was lost, `report` saw the ticket, then it vanished."""
        (self.dir / "mute").write_text("")
        self.assertEqual(self.lead("grant", "QA-H", HP, "--machine", "home")[0], 1)
        (self.dir / "mute").unlink()
        self.assertNotIn("delivered", self.local()["holder"])
        p, _ = self.bg("ok", "wait=8", "rel")
        self.assertEqual(self.lead("collect")[0], 1)  # still runs
        self.assertTrue(self.local()["holder"]["delivered"])
        p.communicate(timeout=30)
        (self.dir / "home/ticket-netflix.json").unlink()
        rc, out, err = self.lead("collect")
        self.assertEqual(rc, 0, out + err)
        self.assertNotIn("holder", self.local())
        self.assertIn("license unverified", self.local()["home_unreleased"])

    # TD-NFLEASE-X1 (issue #945): the same ticket for x1; 1 lease across home and x1.

    def grant_x1(self):
        rc, out, err = self.lead("grant", "QA-X", HP, "--machine", "x1", "--seconds", "10")
        self.assertEqual(rc, 0, out + err)
        return out

    def lines(self, name):
        f = self.dir / name
        return f.read_text(encoding="utf-8").splitlines() if f.exists() else []

    def test_20_x1_flow(self):
        self.assertRegex(self.grant_x1(), rf"^granted QA-X to x1 {HP} until \d\d:\d\d, 10 s\n$")
        self.assertEqual(self.local()["holder"]["machine"], "x1")
        self.assertEqual(self.json("x1/ticket-netflix.json")["state"], "ready")
        self.assertEqual(self.ticket(), {})  # nothing on home
        self.assertEqual(self.lines("ssh.log"), ['x1: py-on-x1 -I -X utf8 "x1 dir/omniplay/tools/nflease.py" receive --service netflix'])
        self.assertIn(f"--machine x1 agent prompt {HP} NETFLIX 核准 QA-X（x1，", self.lines("herdr.log")[0])
        self.assertRegex(self.lead("status")[1], rf"(?m)^holder: QA-X {HP} .* machine=x1 state=ready$")
        self.assertIn(f"ticket: QA-X {HP} state=ready", self.call("x1", ["status"], HP)[1])
        self.assertIn("lease is held by QA-X on x1", self.call("local", ["run", "--", "x"], HP)[1])
        self.assertIn("the lease is used on x1", self.call("local", ["return"], HP)[1])
        rc, out, err = self.call("x1", self.play("ok", "rel"), HP)
        self.assertEqual(rc, 0, out + err)
        rc, out, err = self.lead("collect")
        self.assertEqual((rc, out), (0, f"collected QA-X from x1 {HP}: ticket ended, license released\n"), err)
        self.assertNotIn("holder", self.local())
        self.assertTrue(all(x.startswith("x1: ") for x in self.lines("ssh.log")), self.lines("ssh.log"))

    @LINUX_ONLY
    def test_21_machine_settings(self):
        """Without NF_*_SSH, NF_*_PYTHON, NF_*_ROOT: the values of MACHINES, with a fake `ssh` in PATH."""
        for k in [k for k in self.env if re.fullmatch(r"NF_(HOME|X1)_(SSH|PYTHON|ROOT)", k)]:
            del self.env[k]
        ssh = self.dir / "bin/ssh"
        ssh.parent.mkdir()
        ssh.write_text(f'#!/bin/sh\nexec {shlex.quote(sys.executable)} -I {shlex.quote(str(self.dir / "ssh.py"))} "$@"\n')
        ssh.chmod(0o755)
        self.env["PATH"] = f"{ssh.parent}:{self.env['PATH']}"
        for m in ("x1", "home"):
            with self.subTest(m):
                rc, out, err = self.lead("grant", "QA-M", HP, "--machine", m)
                self.assertEqual(rc, 0, out + err)
                self.assertEqual(self.lines("ssh.log")[-1],
                                 f'{m}: python -I -X utf8 "Projects/omniplay/tools/nflease.py" receive --service netflix')
                self.assertTrue(self.lines("herdr.log")[-1].startswith(f"--machine {m} agent prompt {HP} "))
                self.assertEqual(self.lead("collect")[0], 0)

    def test_22_one_ticket_across_machines(self):
        for first, other in (("x1", "home"), ("home", "x1")):
            with self.subTest(first=first):
                self.assertEqual(self.lead("grant", "QA-1", HP, "--machine", first)[0], 0)
                calls = len(self.lines("ssh.log"))
                rc, out, _ = self.lead("grant", "QA-2", HP, "--machine", other)
                self.assertEqual(rc, 1)
                self.assertIn(f"lease already held by QA-1 {HP} on {first}", out)
                self.assertEqual(len(self.lines("ssh.log")), calls)  # the other machine was not asked
                self.assertEqual(self.local()["holder"]["machine"], first)
                rc, out, err = self.lead("revoke", "test")
                self.assertEqual((rc, out), (0, f"revoked QA-1 from {first} {HP}: ticket revoked, not used\n"), err)
                self.assertTrue(self.lines("ssh.log")[-1].startswith(f"{first}: "))
                self.assertIn(f"--machine {first} agent prompt {HP} NETFLIX 租約 QA-1 已收回", self.lines("herdr.log")[-1])

    def test_23_paused_machine(self):
        flag = self.dir / "watchdog/paused-home"
        flag.parent.mkdir()
        flag.write_text("")
        for who in (self.lead, self.coord):
            rc, out, _ = who("grant", "QA-H", HP, "--machine", "home")
            self.assertEqual(rc, 1)
            self.assertIn("home is paused", out)
            self.assertIn("paused-home", out)
        self.assertEqual((self.local(), self.lines("ssh.log")), ({}, []))
        self.grant_x1()
        (flag.parent / "paused-x1").write_text("")  # paused later: the lease can still come back
        self.assertEqual(self.lead("collect")[0], 0)
        self.assertIn("x1 is paused", self.lead("grant", "QA-X", HP, "--machine", "x1")[1])

    def test_24_x1_unreleased_blocks_all(self):
        self.grant_x1()
        self.call("x1", self.play("ok"), HP)
        rc, out, err = self.lead("collect")
        self.assertEqual(rc, 0, out)
        self.assertIn(f"QA-X x1 {HP}", err)
        self.assertIn("UNRELEASED (x1; ", self.lead("status")[1])
        for args in (["grant", "QA-L", A], ["grant", "QA-H", HP, "--machine", "home"]):
            rc, out, _ = self.lead(*args)
            self.assertEqual(rc, 1)
            self.assertIn("license unreleased", out)
        self.assertEqual(self.lead("confirm")[0], 0)
        self.assertNotIn("home_unreleased_on", self.local())
        self.grant()


FAKE_ROLES = {"coordinator": "w9:pC", "lead": "w9:pL", "platform": "w9:pP", "qa": "w9:pQ"}


class RolesFile(unittest.TestCase):
    """TD-WIN-TOOLFIX2: $NF_ROLES_FILE changes who is told, never who may do what."""

    def setUp(self):
        self.dir = TOP / f"roles-{self._testMethodName}"
        shutil.rmtree(self.dir, ignore_errors=True)
        self.dir.mkdir(parents=True)
        (self.dir / "herdr.py").write_text(FAKE_HERDR_PY, encoding="utf-8")
        (self.dir / "play.py").write_text(FAKE_PLAY, encoding="utf-8")
        (self.dir / "roles.json").write_text(json.dumps(FAKE_ROLES), encoding="utf-8")

    def run_tool(self, *args, pane, roles="roles.json"):
        """roles: file name in the test directory; None: the variable is not set."""
        env = {**os.environ, "NF_LEASE_DIR": str(self.dir / "state"), "NF_LEASE_ROLE": "local", "NF_LEASE_GAP": "0",
               "HERDR_BIN_PATH": str(self.dir / "herdr.py"), "HERDR_LOG": str(self.dir / "herdr.log"), "HERDR_PANE_ID": pane}
        env.pop("NF_LEASE_ADMIN", None)
        if roles is not None:
            env["NF_ROLES_FILE"] = str(self.dir / roles)
        r = subprocess.run([sys.executable, "-I", str(TOOL), *args], env=env, capture_output=True,
                           encoding="utf-8", errors="replace", timeout=60)
        return r.returncode, r.stdout, r.stderr

    def messages(self):
        log = self.dir / "herdr.log"
        return log.read_text(encoding="utf-8").splitlines() if log.exists() else []

    def fake_player(self, *words):
        return ["run", "--", sys.executable, "-I", str(self.dir / "play.py"), *words]

    def holder(self):
        return json.loads((self.dir / "state/lease.json").read_text(encoding="utf-8")).get("holder")

    def test_fake_lead_has_no_permission(self):
        for args in (["grant", "T", "qa"], ["revoke"], ["trial", "on"], ["unblock", "--slot", "trial"],
                     ["collect"], ["confirm"]):
            with self.subTest(args=args):
                got = self.run_tool(*args, pane=FAKE_ROLES["lead"])
                self.assertEqual(got, self.run_tool(*args, pane=FAKE_ROLES["lead"], roles=None))
                self.assertEqual(got[:2], (1, f"LEASE FAIL only lead ({LEAD}) grants or revokes the lease; you are w9:pL\n"))
        self.assertEqual(self.messages(), [])

    def test_role_names_and_trial_qa_stay_from_the_repo(self):
        self.assertEqual(self.run_tool("grant", "USER-T", "qa", pane=LEAD)[0], 0)
        self.assertEqual(self.holder()["pane"], A)
        rc, out, err = self.run_tool(*self.fake_player("ok", "rel"), pane=FAKE_ROLES["qa"])
        self.assertEqual(rc, 1, out + err)
        self.assertIn(f"lease is held by USER-T {A}, not you", out)
        self.assertEqual(self.run_tool("trial", "on", pane=LEAD)[0], 0)
        rc, out, _ = self.run_tool("grant", "QA-T", FAKE_ROLES["qa"], "--slot", "trial", pane=LEAD)
        self.assertEqual((rc, out), (1, f"LEASE FAIL the trial slot is only for the qa pane ({A}); not w9:pQ\n"))
        rc, out, err = self.run_tool("grant", "QA-T", "qa", "--slot", "trial", pane=LEAD)
        self.assertEqual(rc, 0, out + err)
        self.assertIn(f"granted QA-T to {A} ", out)

    def test_notifications_and_hints_use_the_file(self):
        self.assertIn("herdr agent prompt w9:pL ", self.run_tool(*self.fake_player("ok"), pane=A)[1])  # no lease
        self.assertEqual(self.run_tool("grant", "T", "qa", pane=LEAD)[0], 0)
        rc, out, err = self.run_tool(*self.fake_player("ok"), pane=A)  # a license that is never released
        self.assertEqual(rc, 0, out + err)
        self.assertEqual(self.run_tool("return", pane=A)[0], 0)
        told = [m.split()[2] for m in self.messages()]  # agent prompt <pane> ...
        self.assertEqual(told, [A, "w9:pL", "w9:pC", "w9:pL"])

    def test_unusable_file_counts_as_unset(self):
        (self.dir / "dir").mkdir()
        files = {"missing": None, "dir": None, "empty": b"", "cut": b"{", "bytes": b"\xff\xfe\x00",
                 "list": b"[]", "number": b'{"lead": 5}', "text": b'{"lead": "a b; rm"}',
                 "deep": b"[" * 60000, "long": b'{"lead": "w9:pL", "x": "' + b"x" * 70000 + b'"}'}
        unset = self.run_tool(*self.fake_player("ok"), pane=A, roles=None)
        self.assertEqual(unset[0], 1)
        for name, data in files.items():
            with self.subTest(name):
                if data is not None:
                    (self.dir / name).write_bytes(data)
                rc, out, err = self.run_tool(*self.fake_player("ok"), pane=A, roles=name)
                warned = [x for x in err.splitlines(True) if x.startswith("WARN NF_ROLES_FILE: ")]
                self.assertEqual(len(warned), 1, err)  # only the pane the hint names: lead
                self.assertIn("WARN NF_ROLES_FILE: lead: ", warned[0])
                self.assertEqual((rc, out, err.replace(warned[0], "")), unset)
                self.assertEqual(self.run_tool("grant", "T", "qa", pane="w9:pL", roles=name)[0], 1)

    def test_long_pane_keeps_warning_and_notifications(self):
        """TD-ROLES-FILE-HARDEN: 40000 characters do not fit on a Windows command line."""
        long = "w9:p" + "L" * 40000
        (self.dir / "long.json").write_text(json.dumps({**FAKE_ROLES, "lead": long}), encoding="utf-8")
        self.assertEqual(self.run_tool("grant", "T", "qa", pane=LEAD)[0], 0)
        rc, out, err = self.run_tool(*self.fake_player("ok"), pane=A, roles="long.json")  # never released
        self.assertEqual(rc, 0, out + err)
        self.assertIn("LEASE WARN ", err)
        self.assertIn("WARN NF_ROLES_FILE: lead: ", err)
        self.assertNotIn("LLLL", out + err)
        rc, out, err = self.run_tool("return", pane=A, roles="long.json")
        self.assertEqual(rc, 0, out + err)
        self.assertIsNone(self.holder())
        told = [m.split()[2] for m in self.messages()]
        self.assertEqual(told, [A, LEAD, "w9:pC", LEAD])


if __name__ == "__main__":
    print(f"NF_LEASE_DIR base: {TOP}", file=sys.stderr)
    unittest.main(verbosity=2)
