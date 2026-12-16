#!/usr/bin/env python3
"""Tests of tools/nflease.py (REQ-MSV-030, 031). Plays nothing: the "playback" is a fake Python
program that prints the license lines. Uses a temporary NF_LEASE_DIR (never ~/.local/state/nfplay)
and a fake herdr (HERDR_BIN_PATH) that writes its arguments to a file.

  NF_LEASE_DIR=$(mktemp -d) python3 -I tools/test_nflease.py

Compatibility (REQ-MSV-031): `Compat` runs the same Netflix steps with the tool before M4
(`git show ca562c4:tools/nflease.py`) and with this one, and compares the output (times, pids
and paths replaced). It is skipped when git cannot show that file."""
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOOL = ROOT / "tools/nflease.py"
BASE = "ca562c4"  # main before M4
REAL = (Path.home() / ".local/state/nfplay").resolve()
TOP = Path(os.environ.get("NF_LEASE_DIR") or tempfile.mkdtemp(prefix="nflease-test-")).resolve()
if TOP == REAL or REAL in TOP.parents:
    sys.exit(f"refusing to use the real lease state {REAL}; set NF_LEASE_DIR to a temporary directory")
ROLES = json.loads((ROOT / "tools/hooks/roles.json").read_text())  # panes: only in roles.json
A, B, LEAD = ROLES["qa"], ROLES["platform"], ROLES["lead"]

FAKE_PLAY = """import sys
for w in sys.argv[1:]:
    print({"ok": "license ok: 3 usable key(s)", "dok": "[disney] license 1234 bytes (service certificate: no)",
           "rel": "license released"}[w], file=sys.stderr, flush=True)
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
        return self.log.read_text().splitlines() if self.log.exists() else []


class Services(unittest.TestCase):
    """REQ-MSV-030: one lease per service; the leases of 2 services at the same time."""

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
        self.assertEqual(len(lines), 2, out)
        self.assertEqual(e.run("status", "--service", "disney")[1].splitlines(), lines[1:])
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
                self.assertEqual(out, "LEASE FAIL --service needs one of: netflix, disney\n")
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
        # the one intended change: `status` without --service also lists the other services ("disney ...")
        after = [re.sub(r"(?m)^disney .*\n", "", norm(x, ROOT)) for x in after]
        if os.environ.get("NF_LEASE_COMPAT_OUT"):
            Path(os.environ["NF_LEASE_COMPAT_OUT"]).write_text("\n".join(after) + "\n")
        for b, a in zip(before, after):
            self.assertEqual(a, b)
        self.assertEqual(len(before), len(after))


if __name__ == "__main__":
    print(f"NF_LEASE_DIR base: {TOP}", file=sys.stderr)
    unittest.main(verbosity=2)
