#!/usr/bin/env python3
"""Tests of display_guard.py (REQ-CLI-041, 043, 057). Run: python3 -I -B tools/hooks/test_display_guard.py"""
import json
import os
import subprocess
import sys
import time
import unittest
from unittest import mock

HERE = os.path.dirname(os.path.realpath(__file__))
sys.path.insert(0, HERE)
import display_guard as g  # noqa: E402

g.WINDOWS = False  # the tests up to `Windows` are of the Linux rules, on every platform

ROOT = os.path.dirname(os.path.dirname(HERE))
H = f"{ROOT}/tools/headless.sh"
L = f"python3 -I {ROOT}/tools/nflease.py run --"
OTHER = "/tmp"  # a cwd that is not the main tree


def kind(cmd, cwd=OTHER):
    d = g.decide(cmd, cwd, ROOT)
    return d[0] if d else "allow"


class Lease(unittest.TestCase):
    """REQ-CLI-057 (1), 043 (1), 041: blocked without the lease, also with the headless prefix."""

    def test_blocked(self):
        for c in ["omniplay", "omniplay-rc", "omniplay browse", "omniplay-rc browse", "omniplay play 123",
                  "omniplay-rc play 123", "nfview play 123", "nfview-rc play 123", "nfview browse", "nfview-rc browse",
                  "nfview", "nfplay play 123", "nfplay-rc play 123",
                  "./target/release/omniplay", "~/.local/bin/omniplay-rc browse",
                  "/home/x/.local/bin/omniplay-rc play https://www.netflix.com/watch/80000000",
                  "omniplay play https://netflix.com/title/1", "omniplay play $ID", "omniplay play --sub-bg-opacity 50 123",
                  "omniplay --cache-dir /tmp/c", "omniplay browse --cache-dir /tmp/c",
                  "NFVIEW_UI_SCRIPT=1:key=q omniplay play 123", "env A=1 timeout 60 omniplay play 123",
                  "cargo run --release --bin omniplay -- play 123", "cargo run --release --bin omniplay",
                  "omniplay 2>log", "omniplay play 123 > log 2>&1", "cd /tmp && omniplay play 123",
                  "bash -c 'omniplay play 123'", "true; ./target/release/omniplay browse",
                  "bash <<'EOF'\nomniplay play 123\nEOF", "cat <<'EOF'\nomniplay play 123\nEOF", "bash -s <<EOF\ncd /tmp\nnfview browse\nEOF",
                  # a script written through a heredoc: lines that start with the player or a wrapper
                  "cat > $S/t.sh <<'EOF'\nB=1\ntimeout 60 ./target/release/omniplay play 123\nEOF",
                  "cat > $S/t.sh <<'EOF'\ncd /x\nNFVIEW_UI_SCRIPT=1:key=q $H ./target/release/omniplay play 123 > $S/o.log 2>&1 &\nEOF",
                  # review of PR #135: `command`, backticks, loose URL hosts, find -exec, xargs
                  "command omniplay play 123", "x=`omniplay play 123`",
                  "cat > /tmp/x.md <<EOF\nsee `omniplay play 123`\nEOF", "cat > /tmp/x.md <<EOF\nid $(omniplay play 1)\nEOF", "echo `nfview browse`",
                  "omniplay play 'https://x#.netflix.com/watch/123'", "omniplay play 'https://x?.netflix.com/watch/123'",
                  "omniplay play https://www.NETFLIX.com/watch/1", "omniplay play http://user@netflix.com.evil/x",
                  "find . -name x -exec omniplay play 123 \\;", "find /tmp -execdir ./omniplay browse \\;",
                  "echo 123 | xargs omniplay play", "xargs -n1 ./target/release/omniplay play < ids.txt",
                  # 2nd review of PR #135: substitutions inside double quotes, eval
                  'x="$(omniplay play 1)"', 'out="$(./target/release/omniplay play 123 2>&1)"', 'x="`omniplay play 1`"',
                  'eval "omniplay play 1"', 'echo "$(omniplay play 1)"', 'printf "%s" "$(omniplay browse)"',
                  'x="a $(echo "$(nfview play 2)")"', "eval omniplay browse",
                  # 3rd review: # inside a word is not a comment; process substitution
                  "omniplay play https://x#.netflix.com/watch/123", "omniplay play https://x#.netflix.com/watch/1 # note",
                  "cat <(omniplay play 1)", "diff <(omniplay play 1) x", "tee >(nfview browse) < /dev/null",
                  # nflease.py run after the player does not count
                  "omniplay play 123 x/nflease.py run",
                  # lease of another segment does not cover this one
                  f"{L} {H} omniplay play 123; omniplay play 456"]:
            for prefix in ("", H + " "):
                with self.subTest(cmd=prefix + c):
                    self.assertEqual(kind(prefix + c), "lease")


class HeadlessOnly(unittest.TestCase):
    """REQ-CLI-057 (2), 043 (2), 041: no lease; a window, so allowed only with the main tree headless.sh."""

    CMDS = ["omniplay --fake tests/fixtures/browse", "omniplay-rc --fake tests/fixtures/browse",
            "omniplay browse --fake tests/fixtures/browse", "nfview browse --fake tests/fixtures/browse",
            "nfview-rc browse --fake tests/fixtures/browse", "omniplay play --fake", "nfview play --fake",
            "omniplay test-play", "omniplay test-play 20", "omniplay-rc test-play", "nfview test-play",
            "nfplay test-play", "omniplay test-video 60", "omniplay test-audio 20", "omniplay test-subs-render en",
            "./target/release/omniplay test-play 30 --subs tests/fixtures/subs/zh-Hant.vtt",
            "NFVIEW_FAKE_E123=1 ./target/release/omniplay play --fake",
            "omniplay play https://storage.googleapis.com/shaka-demo-assets/sintel-widevine/dash.mpd",
            "nfview play https://example.com/x", "command omniplay test-play 20", "x=`omniplay test-play 20`",
            "find . -exec omniplay test-play 5 \\;", "cat <(omniplay test-play 5)", 'R="$(omniplay test-play 5)"', 'eval "omniplay test-play 5"', "cargo run --release --bin omniplay -- test-play 5", "mpv x.mp4",
            "spectacle -b", "cat > $S/t.sh <<'EOF'\nenv -u WAYLAND_DISPLAY ./target/release/omniplay test-play 20 > $S/a.log 2>&1 &\nEOF"]

    def test_needs_headless(self):
        for c in self.CMDS:
            with self.subTest(cmd=c):
                self.assertEqual(kind(c), "display")

    def test_allowed_with_headless(self):
        for c in self.CMDS:
            with self.subTest(cmd=c):
                self.assertEqual(kind(f"{H} {c}"), "allow")
                self.assertEqual(kind(f"tools/headless.sh {c}", cwd=ROOT), "allow")


class UnderLease(unittest.TestCase):
    """REQ-CLI-057 (3), 043 (3): after tools/nflease.py run -- no lease check (headless still needed)."""

    def test_allowed(self):
        for c in ["omniplay", "omniplay play 123", "omniplay browse", "nfview browse", "nfview play 123",
                  "omniplay-rc play 123", "nfplay-rc play 123"]:
            with self.subTest(cmd=c):
                self.assertEqual(kind(f"{L} {H} {c}"), "allow")
                self.assertEqual(kind(f"{ROOT}/tools/nflease.py run -- {H} {c}"), "allow")

    def test_headless_still_needed(self):
        self.assertEqual(kind(f"{L} omniplay play 123"), "display")


class NotPlayback(unittest.TestCase):
    """Commands that name a player but run nothing, or run a command without window and license."""

    def test_allowed(self):
        for c in ["omniplay --help", "omniplay help", "omniplay -h", "omniplay login netflix", "nfplay login",
                  "nfview login netflix", "omniplay catalog home", "omniplay test-index video", "omniplay test-subs en",
                  "omniplay test-seek",
                  "omniplay browse --help", "nfview --version", "omniplay browse extra", "nfpoc", "nfpoc play 123",
                  "cargo build --release", "cargo build --release --bin omniplay", "cargo test -p omniplay",
                  "cargo clippy --all-targets -- -D warnings", "file ~/.local/bin/nfview ~/.local/bin/omniplay-rc",
                  "ls -l target/release/omniplay", "readlink -f ~/.local/bin/omniplay-rc",
                  "rg -n 'nfview play|omniplay browse' docs", "git commit -m 'omniplay play 123' -- x",
                  "gh pr diff 5 -R omniplay-player/omniplay", "gh issue view 134 -R omniplay-player/omniplay",
                  "pgrep -f omniplay", "command -v omniplay", "command -V nfview",
                  "find ~/.local/opt -name omniplay", "find . -name omniplay -print", "pkill -INT -f 'target/release/omniplay play'", "killall omniplay",
                  "cd ~/.local/opt/omniplay", "cp target/release/omniplay /tmp/x/omniplay",
                  "echo omniplay play 123", "tools/regress.sh --bin ./target/release/omniplay --out r.txt",
                  "python3 -I tools/issue.py comment 134 --body-file /tmp/b.md",
                  "cat > /tmp/x.md <<'EOF'\n- `omniplay browse`\nEOF\nls",
                  "git commit -m 'x $(omniplay play 1)' -- f",
                  "ls\n# nfview browse\nls", "echo '$(omniplay play 1)' 'a `nfview browse`'",
                  "echo \"\\$(omniplay play 1)\"",
                  "python3 - <<'EOF'\nprint('omniplay')\nEOF"]:
            with self.subTest(cmd=c):
                self.assertEqual(kind(c), "allow")


class EdgeLinux(unittest.TestCase):
    """TD-HOOKS-PS-EDGE (issue #470) on Linux: test-hls as the other test-* commands; a lone CR."""

    def test_test_hls(self):
        for c in ["omniplay test-hls cenc", "./target/release/omniplay test-hls cbcs 20",
                  "cargo run --release --bin omniplay -- test-hls cenc"]:
            with self.subTest(cmd=c):
                self.assertEqual(kind(c), "display")
                self.assertEqual(kind(f"{H} {c}"), "allow")

    def test_lone_cr(self):
        self.assertEqual(kind("git status\romniplay play 1"), "lease")
        self.assertEqual(kind("git status\romniplay test-play 20"), "display")
        self.assertEqual(kind("git status\r\nls"), "allow")

    def test_git_pager(self):
        """PR #472 review 2: the git checks of Windows (`git_runs`) on Linux too."""
        for c in ["git grep -O'omniplay play 1' x", "git grep -iOomniplay x", "git grep --open='nfview browse' x",
                  "git -c 'alias.x=!omniplay play 1' x"]:
            with self.subTest(cmd=c):
                self.assertNotEqual(kind(c), "allow")
        for c in ["git grep -n omniplay -- src", "git -c core.quotepath=off log -1", "git rebase origin/main",
                  "git commit -m 'omniplay play 1 -O x' -- f"]:
            with self.subTest(cmd=c):
                self.assertEqual(kind(c), "allow")


class Substitution(unittest.TestCase):
    """$(...) in double quotes with headless.sh inside it: only the window rule, which the prefix meets."""

    def test_headless_inside(self):
        c = 'R="$(tools/headless.sh omniplay test-play 5)"'
        self.assertEqual(kind(c), "display")
        self.assertEqual(kind(c, cwd=ROOT), "allow")
        self.assertEqual(kind(f'R="$({H} omniplay test-play 5)"'), "allow")

    def test_lease_before_substitution(self):
        self.assertEqual(kind(f'{L} {H} sh -c "x=$(omniplay play 1)"'), "allow")
        self.assertEqual(kind(f'x="$(omniplay play 1)" {L} true'), "lease")


E = "entity-00000000-0000-4000-8000-000000000001"
DSN = f"https://www.disneyplus.com/browse/{E}"
LD = f"python3 -I {ROOT}/tools/nflease.py run --service disney --"


class Services(unittest.TestCase):
    """M4 (REQ-MSV-030): a lease per service; the hook asks for the lease of the target's service."""

    def test_targets(self):
        for target, need in [(DSN, {"disney"}), (E, {"disney"}), (E[7:], {"disney"}), (E.upper(), {"disney"}),
                             ("disneyplus.com/play/00000000-0000-4000-8000-0000000000AB", {"disney"}),
                             ("https://www.netflix.com/watch/80000000", {"netflix"}), ("81205851", {"netflix"}),
                             # DEF-HOOK-SVC: unknown service (was netflix in M4): either lease
                             ("$ID", {g.ANY}), ("entity-123", {g.ANY}),
                             ("https://www.disneyplus.com/x#.netflix.com/watch/1", {"disney", "netflix"}),
                             ("https://storage.googleapis.com/shaka-demo-assets/sintel-widevine/dash.mpd", set())]:
            with self.subTest(target=target):
                self.assertEqual(g.target_services(target), need)
                self.assertEqual(g.scan(f"{H} omniplay play '{target}'"), (True, need))

    def test_cases(self):
        """Issue #169 AC 4: Disney+ URL, entity-<UUID>, Netflix URL, public test content, --fake."""
        sintel = "https://storage.googleapis.com/shaka-demo-assets/sintel-widevine/dash.mpd"
        for c, want in [(f"{H} omniplay play {DSN}", "lease"), (f"{H} omniplay play {E}", "lease"),
                        (f"{H} omniplay-rc play {E[7:]}", "lease"),
                        (f"{H} omniplay play https://www.netflix.com/watch/80000000", "lease"),
                        (f"{H} omniplay play {sintel}", "allow"), (f"{H} omniplay play --fake", "allow"),
                        (f"{LD} {H} omniplay play {DSN}", "allow"), (f"{LD} {H} omniplay play {E}", "allow"),
                        (f"{L} {H} omniplay play https://www.netflix.com/watch/80000000", "allow"),
                        # the lease of the other service does not cover it
                        (f"{L} {H} omniplay play {DSN}", "lease"), (f"{L} {H} omniplay play {E}", "lease"),
                        (f"{LD} {H} omniplay play 81205851", "lease"), (f"{LD} {H} nfplay play 81205851", "lease"),
                        (f"{LD} {H} omniplay browse", "lease"),
                        (f'{LD} {H} sh -c "x=$(omniplay play {E})"', "allow"),
                        (f'{L} {H} sh -c "x=$(omniplay play {E})"', "lease"),
                        (f"{H} sh -c 'omniplay play {E}'", "lease")]:
            with self.subTest(cmd=c):
                self.assertEqual(kind(c), want)

    def test_message_names_service(self):
        d = g.decide(f"{H} omniplay play {DSN}", OTHER, ROOT)
        self.assertIn("nflease.py run --service disney --", d[1])
        self.assertIn("return --service disney", d[1])
        self.assertNotIn("NETFLIX 申請", d[1])
        d = g.decide(f"{H} omniplay play 123", OTHER, ROOT)
        self.assertNotIn("--service", d[1])
        d = g.decide(f"{H} omniplay play 'https://www.disneyplus.com/x#.netflix.com/watch/1'", OTHER, ROOT)
        self.assertIn("NETFLIX 申請", d[1])
        self.assertIn("--service disney", d[1])

    def test_appletv(self):
        """REQ-ATV-028: tv.apple.com needs the Apple TV lease, not that of another service."""
        path = "tv.apple.com/tw/movie/x/umc.cmc.abc"
        la = f"python3 -I {ROOT}/tools/nflease.py run --service appletv --"
        for target, need in [(f"https://{path}", {"appletv"}), (path, {"appletv"}), (f"https://TV.Apple.com/{path[13:]}", {"appletv"}),
                             ("https://tv%2Eapple.com/tw/movie/x/umc.cmc.abc", {"appletv"}),
                             ("https://tv.apple.com.example.com/x", {"appletv"}), ("https://www.apple.com/x", set())]:
            with self.subTest(target=target):
                self.assertEqual(g.target_services(target), need)
                self.assertEqual(kind(f"{H} omniplay play '{target}'"), "lease" if need else "allow")
                self.assertEqual(kind(f"{la} {H} omniplay play '{target}'"), "allow")
                if need:
                    for other in (L, LD):
                        self.assertEqual(kind(f"{other} {H} omniplay play '{target}'"), "lease")
        self.assertEqual(kind(f"{la} {H} omniplay play 81205851"), "lease")
        self.assertEqual(kind(f"{la} {H} omniplay play {E}"), "lease")
        d = g.decide(f"{H} omniplay play https://{path}", OTHER, ROOT)
        self.assertIn("nflease.py run --service appletv --", d[1])
        self.assertIn("return --service appletv", d[1])
        self.assertNotIn("NETFLIX 申請", d[1])

    def test_trial_slot(self):
        """NF-LEASE-TRIAL (REQ-MSV-032): `run --slot trial` is a Netflix lease; the message names the slot."""
        LT = f"python3 -I {ROOT}/tools/nflease.py run --slot trial --"
        for c, want in [(f"{LT} {H} omniplay play 81205851", "allow"),
                        (f"{LT} {H} omniplay-rc play https://www.netflix.com/watch/80000000", "allow"),
                        (f"{LT} {H} omniplay play {DSN}", "lease"), (f"{LT} omniplay play 81205851", "display")]:
            with self.subTest(cmd=c):
                self.assertEqual(kind(c), want)
        d = g.decide(f"{H} omniplay play 123", OTHER, ROOT)
        self.assertIn("nflease.py run --slot trial --", d[1])
        self.assertIn("return --slot trial", d[1])

    def test_trial_slot_disney(self):
        """LEASE-2WAY (#229): `run --service disney --slot trial` is a Disney+ lease; the message names it."""
        LT = f"python3 -I {ROOT}/tools/nflease.py run --service disney --slot trial --"
        for c, want in [(f"{LT} {H} omniplay play {DSN}", "allow"),
                        (f"{LT} {H} omniplay play 81205851", "lease"), (f"{LT} omniplay play {DSN}", "display")]:
            with self.subTest(cmd=c):
                self.assertEqual(kind(c), want)
        d = g.decide(f"{H} omniplay play {DSN}", OTHER, ROOT)
        self.assertIn("nflease.py run --service disney --slot trial --", d[1])
        self.assertIn("return --service disney --slot trial", d[1])


U = "00000000-0000-4000-8000-000000000001"


class ServiceOfTarget(unittest.TestCase):
    """DEF-HOOK-SVC (PR #170 review 1): the service as play.rs parse_target reads the target; the lease
    is the default. Only an http(s) URL with a sure host of no service of these 2 needs no lease.
    A target of unknown service is refused under every lease (PR #177 review 1, lead)."""

    def test_targets(self):
        for target, need in [
                # issue #175 AC 1
                (f"https://www.disneyplus%2Ecom/play/{U}", {"disney"}), (f"https://WWW.DisneyPlus.com/play/{U}", {"disney"}),
                (f" entity-{U}", {"disney"}), (f"\tentity-{U}", {"disney"}), (f"entity-{U}\n", {"disney"}),
                (" https://www.netflix.com/watch/1", {"netflix"}), ("https://x%2Enetflix.com/watch/1", {"netflix"}),
                ("https://evil.com/x", set()), ("https://%zz/", {g.ANY}), ("https://", {g.ANY}),
                ("https://127.0.0.1/", {g.ANY}),
                # the same host rules as the url crate (WHATWG)
                (" 123 ", {"netflix"}), ("99999999999999999999999", {"netflix"}),
                ("HTTPS://Netflix.COM/title/1", {"netflix"}), ("https://www.netflix.com:443/watch/1", {"netflix"}),
                ("https://www.netflix.com./watch/1", {"netflix"}), ("https://user@www.netflix.com/watch/1", {"netflix"}),
                ("https://www.n%65tflix.com/watch/1", {"netflix"}), ("https://www.netf\tlix.com/watch/1", {"netflix"}),
                ("https://user@evil.com/x", set()), ("https://e%76il.com/x", set()), ("https://evil.com:8443/x", set()),
                ("https://evil.com/$X", set()), ("http://storage.googleapis.com/x.mpd", set()),
                ("https://evil.com\\.netflix.com/watch/1", {"netflix"}),  # host evil.com; the name is in it: stricter
                ("https://evil.com?.disneyplus.com/x", {"disney"}),
                ("https://%E3%80%82/x", {g.ANY}), ("https://ｎetflix.com/watch/1", {g.ANY}),  # IDNA mapping
                ("https://[::1]/x", {g.ANY}), ("https://0x7f.1/x", {g.ANY}), ("https://2130706433/x", {g.ANY}),
                ("https://a.b.123/x", {g.ANY}), ("https:///www.netflix.com/watch/1", {g.ANY, "netflix"}),
                ("https:///evil.com/x", {g.ANY}), ("https:evil.com/x", {g.ANY}), ("ftp://evil.com/x", {g.ANY}),
                ("evil.com/x", {g.ANY}), ("https://$H/x", {g.ANY}), ("https://evil.com$X/x", {g.ANY}),
                ("https://{a,evil.com}/x", {g.ANY}), ("https://e%ff.com/x", {g.ANY}), ("https://evil.com%2F/x", {g.ANY}),
                ("abc", {g.ANY}), ("", {g.ANY}), ("entity-123", {g.ANY}), ("$(cat id)", {g.ANY}),
                # PR #177 review F1: no `<scheme>://`: https:// in front, as parse_target
                (f"www.disneyplus%2Ecom/play/{U}", {"disney"}), (f"www.disneyplus%2Ecom/play/{U}?netflix.com", {"disney", "netflix"}),
                ("www.netflix%2Ecom/watch/1", {"netflix"}), ("WWW.NETFLIX.COM/watch/1", {"netflix"}),
                (f"disneyplus.com/play/{U}", {"disney"}), (f"www.disneyplus.com/x?u=https://evil.com/{U}", {"disney"}),
                ("x.y://www.netflix.com/watch/1", {g.ANY, "netflix"}), ("www.netflix.com:443/watch/1", {"netflix"}),
                # review observation 1: non-ASCII host, no IDNA mapping: unknown
                (f"https://www.ｄisneyplus.com/play/{U}", {g.ANY}), (f"https://www.ｄisneyplus.com/play/{U}#netflix.com", {g.ANY, "netflix"}),
                (f"www.ｄisneyplus.com/play/{U}", {g.ANY})]:
            with self.subTest(target=target):
                self.assertEqual(g.target_services(target), need)

    def test_cases(self):
        """Issue #175 AC 1: the lease of the right service; other sites allowed; unsure ones refused."""
        LN = f"python3 -I {ROOT}/tools/nflease.py run --service netflix --"
        for c, want in [(f"{H} omniplay play 'https://www.disneyplus%2Ecom/play/{U}'", "lease"),
                        (f"{LD} {H} omniplay play 'https://www.disneyplus%2Ecom/play/{U}'", "allow"),
                        (f"{L} {H} omniplay play 'https://www.disneyplus%2Ecom/play/{U}'", "lease"),
                        (f"{LN} {H} omniplay play 'https://WWW.DisneyPlus.com/play/{U}'", "lease"),
                        (f"{LN} {H} omniplay play ' entity-{U}'", "lease"), (f"{LD} {H} omniplay play ' entity-{U}'", "allow"),
                        (f"{LN} {H} omniplay play '\tentity-{U}'", "lease"), (f"{LD} {H} omniplay play '\tentity-{U}'", "allow"),
                        (f"{LD} {H} omniplay play ' https://www.netflix.com/watch/1'", "lease"),
                        (f"{LN} {H} omniplay play ' https://www.netflix.com/watch/1'", "allow"),
                        (f"{LD} {H} omniplay play https://x%2Enetflix.com/watch/1", "lease"),
                        (f"{L} {H} omniplay play https://x%2Enetflix.com/watch/1", "allow"),
                        (f"{H} omniplay play https://evil.com/x", "allow"),
                        (f"{H} omniplay play https://%zz/", "lease"), (f"{H} omniplay play https://", "lease"),
                        (f"{H} omniplay play https://127.0.0.1/", "lease"), (f"{H} omniplay play $ID", "lease"),
                        # PR #177 review F1: no scheme, the service of the host
                        (f"{LN} {H} omniplay play 'www.disneyplus%2Ecom/play/{U}'", "lease"),
                        (f"{LD} {H} omniplay play 'www.disneyplus%2Ecom/play/{U}'", "allow"),
                        (f"{LN} {H} omniplay play 'www.disneyplus%2Ecom/play/{U}?netflix.com'", "lease"),
                        (f"{LD} {H} omniplay play 'www.disneyplus%2Ecom/play/{U}?netflix.com'", "lease"),
                        (f"{LD} {H} omniplay play 'www.netflix%2Ecom/watch/1'", "lease"),
                        (f"{LN} {H} omniplay play 'www.netflix%2Ecom/watch/1'", "allow"),
                        (f"{H} omniplay play evil.com/x", "lease"),  # no scheme, other host: not allowed
                        # unknown service: refused under every lease
                        (f"{L} {H} omniplay play https://127.0.0.1/", "lease"), (f"{LD} {H} omniplay play https://127.0.0.1/", "lease"),
                        (f"{LN} {H} omniplay play $ID", "lease"), (f"{LD} {H} omniplay play $ID", "lease"),
                        (f"{LN} {H} omniplay play \"$(cat id)\"", "lease"), (f"{LD} {H} omniplay play entity-123", "lease"),
                        (f'{LD} {H} sh -c "x=$(omniplay play $ID)"', "lease"),
                        (f"{LN} {H} omniplay play 'https://www.ｄisneyplus.com/play/{U}'", "lease"),
                        (f"{LD} {H} omniplay play 'https://www.ｄisneyplus.com/play/{U}'", "lease"),
                        (f"{LN} {H} omniplay play 'https://www.ｄisneyplus.com/play/{U}#netflix.com'", "lease"),
                        (f"python3 -I {ROOT}/tools/nflease.py run --service any -- {H} omniplay play $ID", "lease"),
                        (f"python3 -I {ROOT}/tools/nflease.py run --service bogus -- {H} omniplay play $ID", "lease"),
                        # review observation 3: xargs adds the target from stdin
                        (f"echo {E} | {LN} {H} xargs omniplay play", "lease"), (f"echo {E} | {LD} {H} xargs omniplay play", "lease"),
                        (f"{LD} {H} xargs omniplay play < ids.txt", "lease")]:
            with self.subTest(cmd=c):
                self.assertEqual(kind(c), want)

    def test_message_unknown(self):
        d = g.decide(f"{H} omniplay play https://127.0.0.1/", OTHER, ROOT)
        self.assertIn("無法判斷播放目標的服務。目標請寫成字面的 id 或網址", d[1])
        self.assertIn("不要用變數或指令代換", d[1])
        self.assertNotIn("NETFLIX 申請", d[1])
        d = g.decide(f"{H} omniplay play https://%zz/; {H} omniplay play 1", OTHER, ROOT)
        self.assertIn("無法判斷播放目標的服務", d[1])
        self.assertIn("NETFLIX 申請", d[1])
        self.assertEqual(g.scan(f"echo 1 | {H} xargs omniplay play"), (True, {g.ANY}))


B = "`"


class Substituted(unittest.TestCase):
    """DEF-HOOK-BACKTICK (issue #196): a target from a substitution or from stdin is of unknown service:
    refused under every lease. Commands that play no service content: as before."""

    LEASES = ["", f"{L} ", f"{LD} ", f"python3 -I {ROOT}/tools/nflease.py run --service netflix -- "]

    def test_refused_under_every_lease(self):
        for c in [f"omniplay play {B}cat id{B}", f'omniplay play "{B}cat id{B}"',
                  f"omniplay play https://www.netflix.com/watch/{B}cat id{B}", f"omniplay play https://evil.com/{B}cat id{B}",
                  f"omniplay play 'https://www.disneyplus.com/play/'{B}cat id{B}", "omniplay play https://evil.com/$(cat id)",
                  "omniplay play <(cat id)", "omniplay play >(cat id)", "omniplay play <<< 81205851",
                  f"omniplay play <<< {B}cat id{B}", "omniplay play <<EOF\n81205851\nEOF", "omniplay play 81205851 <<< x",
                  f"omniplay play \\\n{B}cat id{B}", f"omniplay-rc play {B}cat id{B}", f"nfplay play {B}cat id{B}",
                  # other ways: the command from a substitution or a variable; inside sh -c, eval, a script
                  f"omniplay {B}echo play{B} 81205851", "omniplay $(echo play) 81205851", "omniplay $CMD 81205851",
                  f"bash -c 'omniplay play {B}cat id{B}'", f"eval 'omniplay play {B}cat id{B}'",
                  f"cat > t.sh <<EOF\ntimeout 60 omniplay play {B}cat id{B}\nEOF"]:
            for lease in self.LEASES:
                with self.subTest(cmd=lease + c):
                    d = g.decide(f"{lease}{H} {c}", OTHER, ROOT)
                    self.assertEqual(d[0] if d else "allow", "lease")
                    self.assertIn("無法判斷播放目標的服務。目標請寫成字面的 id 或網址", d[1])

    def test_review_1(self):
        """PR #197 review 1: a ` or $( in a comment, or one without an end, does not hide the next lines."""
        for c in [f"{L} true # {B}\n{H} omniplay play 81205851", f"{L} true # $(\n{H} omniplay play 81205851\n)",
                  f"{L} true # {B}\n{H} omniplay play 81205851 {B}",
                  f"cat > t.sh <<EOF\n{B}true{B} {H} omniplay play 81205851\nEOF",
                  f"cat > t.sh <<EOF\n{B}true{B} omniplay play 81205851\nEOF",
                  # syntax errors (bash runs nothing), as before
                  f"{L} x $(true\n{H} omniplay play 81205851", f'{L} echo "$(" ; {H} omniplay play 81205851']:
            with self.subTest(cmd=c):
                self.assertEqual(kind(c), "lease")
        # a # in a heredoc body is text: the substitution runs
        self.assertEqual(kind(f"cat > x.md <<EOF\n# see {B}omniplay play 1{B}\nEOF"), "lease")

    def test_review_2(self):
        """PR #197 review 2 (defect 3): a # after ( or ) is inside the word in bash, no comment."""
        for c in [f"echo $((1))#{B}omniplay play 1{B}", "echo $((1))#$(omniplay play 1)",
                  f"x=$((1))#{B}{H} omniplay play 81205851{B}", f"shopt -s extglob; echo @(#{B}{H} omniplay play 81205851{B})",
                  f"{L} shopt -s extglob; echo @(#{B}{H} omniplay play 81205851{B})",
                  # supplement 1: the same rule in strip_comments (was allowed before this change too)
                  f"echo $((1))#x; {H} omniplay play 81205851", f"echo a)#x; {H} omniplay play 81205851"]:
            with self.subTest(cmd=c):
                self.assertEqual(kind(c), "lease")

    def test_single_quotes(self):
        """A ` in single quotes runs nothing; the target is the text `cat id`, no id or URL of a service.
        The player stops on it, but the hook keeps the DEF-HOOK-SVC rule: no sure service, refused (stricter)."""
        for lease in self.LEASES:
            with self.subTest(lease=lease):
                d = g.decide(f"{lease}{H} omniplay play '{B}cat id{B}'", OTHER, ROOT)
                self.assertIn("無法判斷播放目標的服務", d[1])

    def test_deep_substitution(self):
        """Below the scan depth (3) the words of a substitution stay in the text: the player is still seen."""
        for c in ["x=$(a $(b $(c $(omniplay play 1))))", f"x=$(a $(b $(c {B}omniplay play 1{B})))",
                  "cat > t.sh <<EOF\n$(a $(b $(c $(omniplay play 1))))\nEOF"]:
            with self.subTest(cmd=c):
                w, l = g.scan(c)
                self.assertTrue(w)
                self.assertIn("netflix", l)
                self.assertEqual(kind(f"{L} {H} {c}"), "lease")

    def test_never_wider(self):
        """The words as before this change also count (PR #197 review 5): a lease before an unquoted
        substitution does not cover the player in it, as before."""
        for c in [f"x={B}omniplay play 123{B}", "c $(omniplay play 1)", f"echo {B}nfview browse{B}",
                  'x="a $(echo "$(nfview play 2)")"']:
            with self.subTest(cmd=c):
                self.assertEqual(kind(f"{L} {H} {c}"), "lease")

    def test_line_continuation(self):
        """Backslash, newline: bash joins the lines (`omniplay \\<newline>play 1` is `omniplay play 1`)."""
        for c in ["omniplay \\\nplay 81205851", "omniplay pl\\\nay 81205851", "omniplay play \\\n81205851"]:
            with self.subTest(cmd=c):
                self.assertEqual(g.scan(f"{H} {c}"), (True, {"netflix"}))
                self.assertEqual(kind(f"{L} {H} {c}"), "allow")
                self.assertEqual(kind(f"{LD} {H} {c}"), "lease")
        self.assertEqual(g.scan("echo 'a\\\nomniplay play 1'"), (False, set()))  # in single quotes: text

    def test_browse(self):
        """A substitution or variable in the browse arguments may give no words: the Netflix lease."""
        for c in [f"omniplay browse {B}true{B}", "omniplay browse $X", "omniplay browse $(true)", "omniplay --cache-dir $HOME/c"]:
            with self.subTest(cmd=c):
                self.assertEqual(g.scan(f"{H} {c}"), (True, {"netflix"}))
                self.assertEqual(kind(f"{L} {H} {c}"), "allow")
        self.assertEqual(g.scan(f"{H} omniplay --fake {B}true{B}"), (True, set()))

    def test_not_service_content(self):
        """Issue #196 AC 2: the same ways with test-*, --fake, probe, login, catalog: as before."""
        for c, window in [(f"omniplay test-play {B}cat n{B}", True), ("omniplay test-play <(cat n)", True),
                          ("omniplay test-play <<< 5", True), ("omniplay test-video $(cat n)", True),
                          (f"omniplay play --fake {B}cat id{B}", True), ("omniplay play --fake <(cat id)", True),
                          ("omniplay play --fake <<< 1", True), (f"omniplay --fake tests/fixtures/browse {B}true{B}", True),
                          (f"omniplay probe {B}cat id{B}", False), ("omniplay probe <(cat id)", False),
                          (f"omniplay login {B}cat svc{B}", False), ("omniplay login <<< netflix", False),
                          (f"omniplay catalog {B}cat row{B}", False), ("omniplay catalog <(cat row)", False)]:
            with self.subTest(cmd=c):
                self.assertEqual(g.scan(c), (window, set()))
                self.assertEqual(kind(f"{H} {c}"), "allow")
        # a plain < redirection gives no target (the player reads no target from stdin): as before
        self.assertEqual(kind(f"{L} {H} omniplay play 81205851 < /dev/null"), "allow")
        self.assertEqual(kind(f"{L} {H} omniplay play 81205851 < /dev/null"), "allow")


class Fallback(unittest.TestCase):
    """main's old regex rules (new names) also apply; the stricter result wins."""

    def test_parser_gap_still_blocked(self):
        # The parser sees one quoted Python string; main's regex sees the player name.
        self.assertEqual(kind('python3 -c "import os; os.system(\'nfplay play 123\')"'), "lease")
        self.assertEqual(kind("python3 -c \"import subprocess; subprocess.run(['./target/release/omniplay', 'test-play'])\""),
                         "display")
        self.assertEqual(kind(f"{H} python3 -c \"import subprocess; subprocess.run(['omniplay', 'test-play'])\""), "allow")

    def test_as_main(self):
        """Text that main's regex matched: the same result as main (headless needed), not a lease."""
        for c in ["omniplay play", "omniplay play --bogus 123", "tools/measure.sh '^\\./target/release/omniplay test-video' 60",
                  "cat > /tmp/x.md <<'EOF'\nsee omniplay play 123\nEOF",
                  # a comment: the parser skips it, main's regex does not
                  "true # omniplay play 123", "# omniplay play 123"]:
            with self.subTest(cmd=c):
                self.assertEqual(g.old_rules(c), (True, False))
                self.assertEqual(kind(c), "display")
                self.assertEqual(kind(f"{H} {c}"), "allow")

    def test_old_lease(self):
        self.assertEqual(g.old_rules("nfplay play 123"), (True, True))
        self.assertEqual(g.old_rules(f"{L} {H} nfplay play 123"), (True, False))
        self.assertEqual(g.old_rules("rg 'nfplay play' docs"), (False, False))


class Hook(unittest.TestCase):
    """The hook as Claude Code runs it: JSON on stdin, a deny JSON or nothing on stdout."""

    def run_hook(self, cmd, **extra):
        inp = json.dumps({"tool_input": {"command": cmd}, "cwd": OTHER, **extra})
        linux = f"import sys; sys.path.insert(0, {HERE!r}); import display_guard as g; g.WINDOWS = False; g.main()"
        r = subprocess.run([sys.executable, "-I", "-B", "-c", linux], input=inp, capture_output=True, encoding="utf-8")
        self.assertEqual(r.returncode, 0, r.stderr)
        return json.loads(r.stdout)["hookSpecificOutput"] if r.stdout.strip() else None

    def test_deny_lease(self):
        out = self.run_hook(f"{H} omniplay play 123")
        self.assertEqual(out["permissionDecision"], "deny")
        self.assertIn("nflease.py run --", out["permissionDecisionReason"])
        self.assertIn("omniplay play <id>", out["permissionDecisionReason"])

    def test_deny_display(self):
        out = self.run_hook("./target/release/omniplay test-play 20")
        self.assertEqual(out["permissionDecision"], "deny")
        self.assertIn("tools/headless.sh ./target/release/omniplay test-play 20", out["permissionDecisionReason"])

    def test_allow(self):
        self.assertIsNone(self.run_hook(f"{H} ./target/release/omniplay test-play 20"))
        self.assertIsNone(self.run_hook("cargo build --release"))

    def test_coordinator(self):
        with open(f"{HERE}/coordinator.json") as f:
            sid = json.load(f)["session_id"]
        self.assertIsNone(self.run_hook("omniplay play 123", session_id=sid))


class HookError(unittest.TestCase):
    """TD-HOOKS-PS-EDGE (lead, PR #472): a parser exception refuses (exit 2) a command that names a player,
    test-, mfprobe or headless; any other command is allowed. Linux and Windows."""

    def run_broken(self, cmd, windows):
        inp = json.dumps({"tool_name": "PowerShell" if windows else "Bash", "tool_input": {"command": cmd}, "cwd": OTHER})
        code = (f"import sys; sys.path.insert(0, {HERE!r}); import display_guard as g; g.WINDOWS = {windows}\n"
                "def broken(*a):\n    raise RuntimeError('mock')\n"
                "g.scan = g.win_scan = broken; g.main()")
        return subprocess.run([sys.executable, "-I", "-B", "-c", code], input=inp, capture_output=True, encoding="utf-8")

    def test_risky_refused(self):
        for windows in (False, True):
            for c in ["omniplay play 1", "& .\\omni''play.exe browse", "x test-hls cenc", "y mfprobe", "tools/headless.sh z"]:
                with self.subTest(windows=windows, cmd=c):
                    r = self.run_broken(c, windows)
                    self.assertEqual(r.returncode, 2, r.stderr)
                    self.assertIn("hook 內部錯誤，從嚴擋下（RuntimeError）", r.stderr)

    def test_other_allowed(self):
        for windows in (False, True):
            with self.subTest(windows=windows):
                r = self.run_broken("cargo build --release", windows)
                self.assertEqual((r.returncode, r.stdout), (0, ""), r.stderr)


class Windows(unittest.TestCase):
    """DEF-WIN-HOOKS (issue #465): the Windows branch; the idle time is a mock."""

    def setUp(self):
        for name, value in (("WINDOWS", True), ("idle_seconds", lambda: 0)):
            p = mock.patch.object(g, name, value)
            p.start()
            self.addCleanup(p.stop)

    def kind(self, cmd, tool="Bash", idle=0):
        with mock.patch.object(g, "idle_seconds", lambda: idle):
            d = g.decide(cmd, ROOT, ROOT, tool)
        return d[0] if d else "allow"

    def check(self, cmds, want, tools=("Bash", "PowerShell"), idle=0):
        for tool in tools:
            for c in cmds:
                with self.subTest(tool=tool, cmd=c):
                    self.assertEqual(self.kind(c, tool, idle), want)

    def test_idle(self):
        for tool in ("Bash", "PowerShell"):
            for c in ["./omniplay.exe test-play 20", "omniplay.exe mfprobe", "omniplay.exe test-hls cenc",
                      "omniplay.exe --fake tests/fixtures/browse"]:
                for idle, want in [(0, "display"), (299, "display"), (299.9, "display"), (300, "allow"),
                                   (4000, "allow"), (None, "display")]:
                    with self.subTest(tool=tool, cmd=c, idle=idle):
                        self.assertEqual(self.kind(c, tool, idle), want)

    def test_headless_prefix_does_not_count(self):
        self.check([f"{H} omniplay test-play"], "display", ("Bash",))

    def test_lead_only_subcommands(self):
        """TD-NFLEASE-WIN: receive and withdraw are refused on home; run, report, status are not."""
        n = "tools/nflease.py"
        both = [f"python {n} receive", f"python -I -X utf8 {n} withdraw --service disney",
                f"echo x | python {n} receive", f'python "{ROOT}/{n}" withdraw',
                f'powershell -c "python {n} receive"']
        self.check(both, "lease")
        self.check([r"python tools\nflease.py receive"], "lease", ("PowerShell",))
        self.check([f'bash -c "python {n} withdraw"'], "lease", ("Bash",))
        self.check([f"git status\rpython {n} receive"], "lease")  # a CR alone does not hide it
        self.check([f"python {n} status", f"python {n} return done", f"rg receive {n}",
                    f'git commit -m "{n} receive"', f"git log --grep withdraw {n}"], "allow")

    def test_lease_message_on_issue(self):
        for c, word in (("./omniplay.exe play 81205851", "NETFLIX"),
                        ("./omniplay.exe play entity-12345678-1234-1234-1234-123456789012", "DISNEY+")):
            d = g.decide(c, ROOT, ROOT)
            self.assertIn(f"在任務的 issue 留言「{word} 申請 <TaskID>」申請", d[1])
            self.assertNotIn("herdr agent prompt", d[1])

    def test_message(self):
        d = g.decide("omniplay.exe mfprobe", ROOT, ROOT)
        self.assertIn("等前景沒有人使用", d[1])
        self.assertNotIn("headless.sh", d[1])
        self.assertNotIn("headless.sh", g.decide("omniplay.exe play 1", ROOT, ROOT)[1])

    def test_lease_bash(self):
        self.check(["omniplay.exe play 81205851", "OmniPlay.EXE play 81205851", "./target/release/omniplay.exe browse",
                    "omniplay.exe", "'C:\\x y\\omniplay.exe' play 1", ".\\target\\release\\omniplay.exe play 1",
                    "target\\release\\OMNIPLAY play 1", "C:/x/omniplay-rc.exe browse",
                    "powershell -NoProfile -Command \"& .\\omniplay.exe play 1\"", "cmd //c omniplay.exe play 1",
                    "pwsh -c 'Start-Process omniplay.exe'", "powershell -EncodedCommand AAAA"],
                   "lease", ("Bash",), idle=4000)

    def test_lease_powershell(self):
        self.check(["& .\\omniplay.exe play 81205851", ".\\OmniPlay.EXE play 81205851", "omniplay play 1",
                    "& 'C:\\x y\\omniplay.exe' browse", "& \"C:/x/omniplay.exe\"", ". .\\omniplay.exe play 1",
                    "& .\\omni`play.exe play 1", "& .\\omni''play.exe play 1", "& .\\omniplay.exe `\n play 1",
                    "cd C:\\x; .\\omniplay.exe play 1 2>&1 | Select-Object -First 5", "$o = & .\\omniplay.exe play 1",
                    "$o=.\\omniplay.exe play 1", "if ($true) { .\\omniplay.exe browse }",
                    "& .\\omniplay.exe play $id", "& .\\omniplay.exe play (Get-Content id.txt)",
                    "& .\\omniplay.exe @a", "& .\\omniplay.exe --% play 1",
                    "Start-Process .\\omniplay.exe -ArgumentList 'play','1'", "saps omniplay play,1",
                    "Set-Alias p .\\omniplay.exe; p play 1", "$p = '.\\omniplay.exe'; & $p play 1",
                    "$p = '.\\omniplay.exe'; & $p", "& $exe play 1", "& ('omni' + 'play') play 1",
                    "& .\\omni*.exe play 1", "iex '.\\omniplay.exe play 1'", "'omniplay play 1' | iex",
                    "@'\nomniplay play 1\n'@ | Invoke-Expression", "cmd /c omniplay.exe play 1",
                    "cmd /c \"omniplay.exe play 1\"", "powershell -Command \"omniplay play 1\"",
                    "bash -c 'omniplay play 1'", "python -c \"import os; os.system('omniplay play 1')\"",
                    "[Diagnostics.Process]::Start('.\\omniplay.exe', 'play 1')", "Write-Output \"$(omniplay play 1)\"",
                    "cargo run --release --bin omniplay -- play 1", "cargo run -- play 1",
                    "& .\\omniplay.exe play 1 '", "# 中文註解\n& .\\omniplay.exe play 1 # 播放"],
                   "lease", ("PowerShell",), idle=4000)

    def test_with_lease(self):
        for tool in ("Bash", "PowerShell"):
            c = "python -I tools/nflease.py run -- ./omniplay.exe play 81205851"
            with self.subTest(tool=tool):
                self.assertEqual(self.kind(c, tool, 4000), "allow")
                self.assertEqual(self.kind(c, tool, 10), "display")
                self.assertEqual(self.kind(c.replace("run --", "run --service disney --"), tool, 4000), "lease")

    def test_not_playback(self):
        self.check(["cargo build --release", "cargo test -p omniplay", "cd C:/x/omniplay; git log -1",
                    "git commit -m 'omniplay play 123' -- x", "omniplay.exe --version", "omniplay.exe login netflix",
                    "rg -n 'omniplay play' docs", "python -I tools/issue.py view 465", "echo 中文"], "allow")
        self.check(["Set-Location C:\\x\\omniplay; cargo build", "Get-Process omniplay | Stop-Process",
                    "Get-Item .\\target\\release\\omniplay.exe", "& $py -I C:\\x\\omniplay\\tools\\issue.py view 1",
                    "git commit -m @'\nomniplay play 1\n'@", "$env:PYTHONUTF8 = '1'"], "allow", ("PowerShell",))

    # PR #468 review 1 (head 9bae98c6)
    def test_typed_and_multiple_assignment(self):
        self.check(["[string]$x = .\\omniplay.exe play 1", "$a, $b = .\\omniplay.exe play 1",
                    "${x} = .\\omniplay.exe play 1", "$x.Prop=.\\omniplay.exe play 1", "$x['k'] += .\\omniplay.exe play 1",
                    "[void]($x = .\\omniplay.exe play 1)", "$h = @{ a = .\\omniplay.exe play 1 }"],
                   "lease", ("PowerShell",), idle=4000)

    def test_string_piped_to_shell(self):
        self.check(["'omniplay play 1' | cmd", "'omniplay play 1' | powershell -", "'omniplay play 1' | bash",
                    "'omniplay play 1' |\n pwsh", "$c = 'omniplay play 1'; $c | cmd",
                    "Write-Output 'omniplay play 1' | cmd.exe", "'omniplay play 1' | python -",
                    "Get-Item .\\omniplay.exe | ForEach-Object { & $_ play 1 }"], "lease", ("PowerShell",), idle=4000)
        self.check(["echo 'omniplay play 1' | powershell -"], "lease", ("Bash",), idle=4000)

    def test_launcher_parameter_with_colon(self):
        self.check(["Start-Process -FilePath:omniplay", "Start-Process -FilePath:omniplay.exe -Wait",
                    "saps -FilePath:'omniplay'"], "lease", ("PowerShell",), idle=4000)

    def test_directory_assignment_is_data(self):
        for c in ['$repo="C:\\x\\omniplay"', "$repo='C:\\x\\omniplay'; cargo build", '$repo = "C:\\x\\omniplay"',
                  '[string]$repo="C:\\x\\omniplay"; git -C $repo log -1']:
            self.check([c], "allow", ("PowerShell",))

    def test_trailing_dot_or_space(self):
        self.check([".\\omniplay.exe. play 1", "& '.\\omniplay.exe ' play 1", "& '.\\omniplay.exe. .' play 1",
                    "OmniPlay.EXE.. browse"], "lease", ("PowerShell",), idle=4000)
        self.check(["./omniplay.exe. play 1", "'C:\\x\\omniplay.exe ' play 1", '"./omniplay.exe. " play 1',
                    "omniplay. play 1"], "lease", ("Bash",), idle=4000)

    def test_default_deny(self):
        """A statement with a player name that is not surely harmless is refused."""
        self.check(["foo.exe .\\omniplay.exe", "return .\\omniplay.exe", "conhost omniplay", ".\\run.ps1 omniplay",
                    "python regress.py --bin .\\omniplay.exe", "wsl ./omniplay.exe",
                    "Get-Item .\\omniplay.exe | Invoke-Item"], "lease", ("PowerShell",), idle=4000)

    def test_everyday_commands(self):
        self.check(["git log --grep omniplay | Select-Object -First 3", "gh pr view 1 --repo x/omniplay",
                    "cargo test -p omniplay 2>&1 | Tee-Object log.txt", "python tools\\issue.py pr 1 --title 'omniplay play'",
                    "Get-ChildItem target -Recurse | Where-Object Name -eq omniplay.exe",
                    "taskkill /IM omniplay.exe", "Join-Path $d omniplay.exe"], "allow", ("PowerShell",))

    # PR #468 review 2 (head 1f3104e7)
    def test_bracket_assignment(self):
        self.check(["($x) = .\\omniplay.exe play 1", "($a, $b) = .\\omniplay.exe play 1"],
                   "lease", ("PowerShell",), idle=4000)

    def test_method_call_and_hashtable(self):
        self.check(["(New-Object -ComObject WScript.Shell).Run('.\\omniplay.exe play 1')",
                    "$sh.Run('.\\omniplay.exe play 1')",
                    "$ExecutionContext.InvokeCommand.InvokeScript('.\\omniplay.exe play 1')",
                    "Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments "
                    "@{CommandLine='.\\omniplay.exe play 1'}"], "lease", ("PowerShell",), idle=4000)

    def test_script_file(self):
        self.check(["Set-Content x.ps1 '.\\omniplay.exe play 1'; powershell -File x.ps1",
                    "echo '.\\omniplay.exe play 1' > x.ps1; powershell -File x.ps1",
                    "echo 'omniplay play 1' | Tee-Object x.cmd"], "lease", ("PowerShell",), idle=4000)

    def test_review_2_false_refusals(self):
        self.check(["herdr agent prompt w1A:pC '.\\omniplay.exe 已合併'",
                    "python -X utf8 tools\\issue.py comment 1 --title 'omniplay 播放'"], "allow", ("PowerShell",))
        # accepted by win-lead: still refused
        self.check(["& { git status }; Get-Item target\\release\\omniplay.exe"], "lease", ("PowerShell",))

    def test_allowlist(self):
        """A line that names a player: plain harmless commands, or one direct call."""
        self.check(["git status; Get-Item .\\omniplay.exe | Select-Object Length",
                    "cargo build --release 2>&1 | Select-String omniplay > build.log",
                    "cd C:\\x\\omniplay\ncargo test -p omniplay", "git commit -m 'fix (omniplay) a = b & c'"],
                   "allow", ("PowerShell",))
        self.check(["if (Test-Path .\\omniplay.exe) { Write-Host ok }", 'powershell -c "git log --grep omniplay"',
                    "bash -c 'cargo build -p omniplay'", 'git commit -m "$(omniplay play 1)"',
                    "git bisect run .\\omniplay.exe", "git -c alias.x=omniplay x", "gh alias set x omniplay",
                    "cargo run -p omniplay", "herdr pane run w1 '.\\omniplay.exe play 1'",
                    "python tools\\other.py omniplay", "rg --pre omniplay x", ".\\git.ps1 omniplay",
                    "$env:GIT_PAGER='omniplay play 1'; git log", "git status; .\\omniplay.exe test-play",
                    "& git log --grep omniplay", "git grep -O.\\omniplay.exe x"], "lease", ("PowerShell",), idle=4000)

    def test_direct_call(self):
        for c, idle, want in [(".\\omniplay.exe test-play 20", 299, "display"),
                              ("& .\\omniplay.exe test-play 20 2>&1 > o.log", 300, "allow"),
                              ("& 'C:\\x y\\omniplay.exe' --version # 版本", 0, "allow")]:
            with self.subTest(cmd=c):
                self.assertEqual(self.kind(c, "PowerShell", idle), want)
        d = g.decide("iex 'omniplay play 1'", ROOT, ROOT, "PowerShell")
        self.assertIn("請改成單純的指令", d[1])

    def test_netflix_probe(self):
        """X1-WIN-T3P-PROBE: `mfprobe --netflix` without `--fake` needs the Netflix lease."""
        p = "--netflix --title 1 --config c.json --sl 2000"
        for tool in ("Bash", "PowerShell"):
            exe = "& .\\omniplay.exe" if tool == "PowerShell" else "./omniplay.exe"
            run = "python -I tools/nflease.py run "
            with self.subTest(tool=tool):
                self.assertEqual(self.kind(f"{exe} mfprobe {p}", tool, 4000), "lease")
                self.assertEqual(self.kind(f"cargo run -- mfprobe {p}", "PowerShell", 4000), "lease")
                self.assertEqual(self.kind(f"{run}-- ./omniplay.exe mfprobe {p}", tool, 4000), "allow")
                self.assertEqual(self.kind(f"{run}-- ./omniplay.exe mfprobe {p}", tool, 10), "display")
                self.assertEqual(self.kind(f"{run}--service disney -- ./omniplay.exe mfprobe {p}", tool, 4000), "lease")
                self.assertEqual(self.kind(f"{exe} mfprobe --netflix --fake", tool, 4000), "allow")
                self.assertEqual(self.kind(f"{exe} mfprobe --netflix --fake", tool, 10), "display")
                self.assertEqual(self.kind(f"{exe} mfprobe $mode", tool, 4000), "lease")
                self.assertEqual(self.kind(f"{exe} mfprobe 30 --sl 2000", tool, 4000), "allow")
        self.assertEqual(self.kind("echo --netflix | xargs ./omniplay.exe mfprobe", "Bash", 4000), "lease")
        with mock.patch.object(g, "WINDOWS", False):
            self.assertIsNone(g.decide(f"omniplay mfprobe {p}", OTHER, ROOT))

    def test_linux_unchanged(self):
        with mock.patch.object(g, "WINDOWS", False):
            self.assertIsNone(g.decide(f"{H} omniplay mfprobe", OTHER, ROOT))
            self.assertIsNone(g.decide("omniplay mfprobe", OTHER, ROOT))

    # TD-HOOKS-PS-EDGE (issue #470)
    def test_lone_cr(self):
        for tool in ("Bash", "PowerShell"):
            for c in ["git status\romniplay play 1", "git status\r.\\omniplay.exe play 1", "echo x\r\n& .\\omniplay.exe browse"]:
                with self.subTest(tool=tool, cmd=c):
                    self.assertEqual(self.kind(c, tool, 4000), "lease")
        self.check(["git status\rcargo build -p omniplay"], "allow", ("PowerShell",))

    def test_git_quoted_args(self):
        self.check(["git grep -iO'omniplay play 1' x", "git grep -lOomniplay x", "git grep -nO'omniplay' x",  # review 2
                    "git grep -G -O'omniplay play 1' x", 'git grep -G "-Oomniplay play 1" x',  # PR #472 review
                    "git -c 'alias.x=!omniplay play 1' x", 'git "-c" "core.pager=omniplay play 1" log',
                    "git 'bisect' run .\\omniplay.exe", "git rebase '-x' 'omniplay play 1'",
                    "git log 'omniplay play 1'", "git --config-env 'alias.x=E' x omniplay",
                    "git -c 'alias.x=!omni''play play 1' x"], "lease", ("PowerShell",), idle=4000)

    def test_git_message_allowed(self):
        self.check(['git commit -m "omniplay play 1 修正" -- x', "git commit --message 'nfview browse; rebase' -- x",
                    "git log --grep 'omniplay play'", "git grep -e 'omniplay.exe play' -- src",
                    "git commit -m '!omniplay -x play' -- x"], "allow", ("PowerShell",))

    def test_idle_seconds(self):
        mock.patch.stopall()
        s = g.idle_seconds()
        self.assertTrue(s is None or s >= 0)


class ExecutedProgramOnly(unittest.TestCase):
    """TD-HOOK-REPO-NAME (issue #518): the program that runs counts, not a player name in text, a repo name or a path."""

    TEXT_ONLY = [
        # gh with the repo name omniplay-player/omniplay, alone and in chains
        "gh issue view 1 -R omniplay-player/omniplay",
        "gh issue view 1 -R omniplay-player/omniplay && gh pr list -R omniplay-player/omniplay",
        "gh issue view 1 -R omniplay-player/omniplay; echo done",
        "gh issue view 1 --repo omniplay-player/omniplay | head -5",
        "gh pr view 3 -R omniplay-player/omniplay --json title | jq .title",
        "sleep 1 && gh issue view 1 -R omniplay-player/omniplay",
        # player name and play in a string or a heredoc body that is no command line
        'echo "run omniplay play 123 now"',
        "rg 'omniplay play' docs",
        "cat <<'EOF'\nsee omniplay play 123 and omniplay browse\nEOF",
        "gh issue comment 5 -R omniplay-player/omniplay --body 'omniplay browse play'",
        "python3 -I tools/issue.py comment 5 --body 'omniplay play fails'",
        "python3 tools/issue.py comment 1 --body-file /tmp/omniplay-play.md",
        # a path with the name, another program runs
        "git -C /home/x/omniplay log --oneline",
        "git -C /home/x/omniplay-rc/wt log -1",
        "ls /home/x/omniplay/play",
        "cat /home/x/omniplay/play.txt",
    ]
    RUNS = ["omniplay play 123", "omniplay browse", "omniplay test-play 20",
            "env A=1 omniplay play 123", "timeout 60 omniplay browse", "nice omniplay play 5",
            "setsid omniplay test-play 3", "env A=1 timeout 5 nice omniplay browse",
            "echo hi && omniplay play 123", "gh issue view 1 -R omniplay-player/omniplay && omniplay browse",
            "gh issue view 1 -R omniplay-player/omniplay; ./target/release/omniplay test-play 20",
            "cat x | omniplay play 123"]

    def test_text_is_not_a_run_linux(self):
        for c in self.TEXT_ONLY:
            with self.subTest(cmd=c):
                self.assertEqual(kind(c), "allow")

    def test_runs_are_blocked_linux(self):
        for c in self.RUNS:
            with self.subTest(cmd=c):
                self.assertIn(kind(c), ("lease", "display"))
        self.assertEqual(kind("omniplay test-play 20"), "display")
        self.assertEqual(kind("env A=1 timeout 5 nice omniplay browse"), "lease")

    def test_unparsable_stays_strict(self):
        self.assertIn(kind("omniplay play 123 'unbalanced"), ("lease", "display"))


class ExecutedProgramOnlyWindows(Windows):
    """The same, on Windows (Bash and PowerShell tools)."""

    PS_TEXT_ONLY = [
        "gh issue view 1 -R omniplay-player/omniplay",
        "gh issue view 1 -R omniplay-player/omniplay && gh pr list -R omniplay-player/omniplay",
        "gh issue view 1 -R omniplay-player/omniplay; gh pr list -R omniplay-player/omniplay",
        "gh issue view 1 --repo omniplay-player/omniplay | head -5",
        "gh pr view 3 -R omniplay-player/omniplay --json title | jq .title",
        'echo "run omniplay play 123 now"',
        "rg 'omniplay play' docs",
        "git -C C:\\x\\omniplay log --oneline",
        "git -C C:/x/omniplay-rc/wt log -1",
        "Get-ChildItem C:\\x\\omniplay\\play",
    ]

    def test_text_is_not_a_run(self):
        self.check(self.PS_TEXT_ONLY, "allow", ("PowerShell",))
        self.check([c for c in ExecutedProgramOnly.TEXT_ONLY if "<<" not in c], "allow", ("Bash",))

    def test_runs_are_blocked(self):
        runs = ["omniplay play 123", "omniplay browse", "& .\\omniplay.exe play 123",
                "gh issue view 1 -R omniplay-player/omniplay && omniplay browse"]
        self.check(runs, "lease", ("PowerShell",))
        self.check(["env A=1 omniplay play 123", "timeout 60 omniplay browse", "nice omniplay play 5",
                    "setsid omniplay browse", "echo hi && omniplay play 123"], "lease", ("Bash",))
        self.check(["omniplay test-play 20"], "display", ("PowerShell",))
        self.assertIn(self.kind("gh issue view 1 -R omniplay-player/omniplay; .\\omniplay.exe test-play 20", "PowerShell"),
                      ("lease", "display"))


def doc(line, body, quote="'"):
    return f"{line} <<{quote}EOF{quote}\n{body}\nEOF"


class Followup:
    """TD-HOOK-GUARD-FOLLOWUP (issue #532): the command lines of both test classes below."""

    SINKS = ["cat", "python3 -I tools/issue.py comment 5 --body-file -", "python tools/issue.py pr 5 --body-file=-",
             "PYTHONUTF8=1 python -X utf8 tools/issue.py comment 5 --role swe --body-file -",
             "cd /x && gh issue comment 5 -R omniplay-player/omniplay --body-file -",
             "gh pr create --title 'a (b) > c' --body-file -"]
    PROSE = "see omniplay play 123 and omniplay browse"
    RUN_LINE = "run omniplay play 123"
    # the body is written to a file or reaches a program that may run it
    NOT_INERT = ["cat > t.sh", "cat >> t.sh", "tee t.sh", "cat | tee t.sh", "sh", "bash", "bash -s",
                 "herdr pane run w1", "ssh host", "cat | sh", "cat | ssh host", "cat | herdr pane run w1",
                 "gh alias import -", "gh alias set x --shell -"]
    GH_BLOCKED = ["gh alias set x '!omniplay play 1'", "gh alias set x 'omniplay browse'",
                  "gh -R omniplay-player/omniplay alias set x '!omniplay play 1'",
                  "gh extension exec omniplay play 1", "gh ext exec omniplay browse"]
    GH_ALLOWED = ["gh alias list", "gh alias set co 'pr checkout'", "gh extension list",
                  "gh issue view 1 -R omniplay-player/omniplay"]


class FollowupLinux(Followup, unittest.TestCase):
    def check(self, cmds, *want):
        for c in cmds:
            with self.subTest(cmd=c):
                self.assertIn(kind(c), want)

    def test_body_file_stdin(self):
        self.check([doc(s, self.PROSE, q) for s in self.SINKS for q in ("'", "")], "allow")
        # as cat: a line that starts with the player, and a substitution of an unquoted body
        self.check([doc(s, "omniplay play 123") for s in self.SINKS], "lease")
        self.check([doc(s, "run $(omniplay play 1)", "") for s in self.SINKS], "lease")
        # without --body-file - the script reads nothing as text: as before
        self.check([doc("python3 tools/issue.py comment 5", self.PROSE),
                    doc("python3 other.py --body-file -", self.PROSE)], "display")

    def test_gh_alias_and_extension(self):
        self.check(self.GH_BLOCKED, "lease")
        self.check([f"{H} {c}" for c in self.GH_BLOCKED], "lease")
        self.check(self.GH_ALLOWED, "allow")

    def test_write_file_stays_blocked(self):
        self.check([doc("cat > t.sh", self.PROSE), doc("cat > /tmp/x.md", self.PROSE, "")], "display", "lease")
        self.check([doc("cat", self.PROSE)], "allow")

    def test_run_line(self):
        self.check([doc(s, self.RUN_LINE, q) for s in self.SINKS for q in ("'", "")], "allow")
        self.check([doc(s, self.RUN_LINE) for s in self.NOT_INERT], "lease")
        self.check([doc("cat", self.RUN_LINE) + "\nsh t.sh", "x=$(" + doc("cat", self.RUN_LINE) + "\n); sh -c \"$x\"",
                    "(" + doc("cat", self.RUN_LINE) + "\n) | sh", "{ " + doc("cat", self.RUN_LINE) + "\n} > t.sh",
                    "cat <<'EOF' \\\n> t.sh\n" + self.RUN_LINE + "\nEOF",
                    'sh -c "' + doc("cat", self.RUN_LINE) + '\n" > t.sh'], "lease")


class FollowupWindows(Followup, unittest.TestCase):
    """Windows: the Bash tool with heredocs, the PowerShell tool with here-strings."""

    setUp = Windows.setUp
    kind = Windows.kind
    check = Windows.check

    PS_SINKS = ["gh issue comment 5 -R omniplay-player/omniplay --body-file -",
                "python tools\\issue.py comment 5 --body-file -",
                "python -X utf8 C:\\x\\tools\\issue.py pr 5 --body-file -"]
    PS_NOT_INERT = ["Set-Content t.ps1", "Out-File t.txt", "Tee-Object t.cmd", "sh", "bash", "ssh host",
                    "herdr pane run w1", "powershell -", "gh alias import -", "gh issue comment 5",
                    "python other.py --body-file -"]

    @staticmethod
    def here(body, line):
        return f"@'\n{body}\n'@ | {line}"

    def test_body_file_stdin(self):
        self.check([doc(s, self.PROSE) for s in self.SINKS], "allow", ("Bash",))
        self.check([doc(s, "omniplay play 123") for s in self.SINKS], "lease", ("Bash",))
        self.check([self.here(self.PROSE, s) for s in self.PS_SINKS], "allow", ("PowerShell",))
        self.check([self.here(self.PROSE, s) for s in self.PS_NOT_INERT], "lease", ("PowerShell",))
        # only a pipe sends the text; a further statement is judged as before
        self.check([self.here(self.PROSE, self.PS_SINKS[0]) + "; .\\omniplay.exe play 1",
                    self.here(self.PROSE, self.PS_SINKS[0]) + " | sh"], "lease", ("PowerShell",))

    def test_gh_alias_and_extension(self):
        self.check(self.GH_BLOCKED, "lease")
        self.check(["gh extensions exec omniplay play 1"], "lease")
        self.check(self.GH_ALLOWED, "allow")

    def test_powershell_call_by_path(self):
        for p in ["C:\\x\\target\\release\\omniplay.exe", ".\\omniplay.exe", "'C:\\x y\\omniplay.exe'"]:
            self.check([f"& {p} browse", f"& {p} play 1"], "lease", ("PowerShell",), idle=4000)
            self.check([f"& {p} test-play"], "display", ("PowerShell",))
            self.check([f"& {p} test-play", f"& {p} --version"], "allow", ("PowerShell",), idle=4000)

    def test_write_file_stays_blocked(self):
        self.check([doc("cat > t.sh", self.PROSE)], "lease", ("PowerShell",))
        self.check([doc("cat > t.sh", self.PROSE)], "display", ("Bash",))
        self.check([doc("cat", self.PROSE)], "allow", ("Bash",))
        self.check([f"@'\n{self.PROSE}\n'@ > t.sh"], "lease", ("PowerShell",))

    def test_run_line(self):
        self.check([doc(s, self.RUN_LINE) for s in self.SINKS], "allow", ("Bash",))
        self.check([doc(s, self.RUN_LINE) for s in self.NOT_INERT], "lease", ("Bash",))
        self.check([self.here(self.RUN_LINE, s) for s in self.PS_SINKS], "allow", ("PowerShell",))
        self.check([self.here(self.RUN_LINE, s) for s in self.PS_NOT_INERT], "lease", ("PowerShell",))

class FollowupBypass(unittest.TestCase):
    """PR #535 review 1 (head a8000682): commands that run beside a here-string or a heredoc."""

    setUp = Windows.setUp
    kind = Windows.kind
    check = Windows.check

    SINK = "gh issue comment 5 -R omniplay-player/omniplay --body-file -"

    def test_powershell_between_here_strings(self):
        tail = f"@'\ny\n'@ | {self.SINK}"
        cmds = []
        for first in ["@'\nx\n'@", "@'\n'@", '@"\nx\n"@', '@"\n"@']:
            for run in [".\\omniplay.exe play 1", "& .\\omniplay.exe browse"]:
                cmds += [f"{first}; {run}; {tail}", f"{first}\n{run}\n{tail}", f"{first} > t.txt\n{run}\n{tail}",
                         f"$a = {first}; {run}; $b = @'\ny\n'@", f"{first} | {self.SINK}; {run}; {tail}"]
        cmds += [f"@'\nx\n'@ || .\\omniplay.exe play 1", f"@'\nx\n'@\n| {self.SINK}; .\\omniplay.exe play 1"]
        self.check(cmds, "lease", ("PowerShell",))
        self.check([f"@'\n'@ | {self.SINK}", f"\n@'\nsee omniplay play 1\n'@ | {self.SINK}"], "allow", ("PowerShell",))

    def heredoc_cases(self):
        script = "cat > t.sh <<'EOF'\nrun() { \"$@\"; }\nrun omniplay play 1\nEOF"
        runs = "\nif true; then omniplay play 1; fi\nEOF"
        sink = "python3 tools/issue.py comment 5 --body-file -"
        return [f"echo hi # don't\n{script}", 'ls # "\ncat > t.sh <<"EOF"\nrun omniplay play 1\nEOF',
                f"echo \"'\"\n{script}\n# '", f"echo \\'\n{script}\necho \\'",
                f"{sink} # <<EOF{runs}", f"{sink} '<<EOF'{runs}", f'{sink} "a <<EOF"{runs}', f"{sink} <<<EOF{runs}",
                f"{sink} <<EOF '\n'; if true; then omniplay play 1; fi\nEOF\necho '"]

    def test_reader_lines_not_inert(self):
        """cat / echo lines: the older reader rule (`reader_text`) still drops their bodies, as before this PR."""
        for c in ["cat <<<EOF\nx\nEOF", "echo 'x\ncat <<EOF'\nx\nEOF"]:
            with self.subTest(cmd=c):
                self.assertFalse(g.inert_bodies(c))

    def test_bash_linux(self):
        with mock.patch.object(g, "WINDOWS", False):
            for c in self.heredoc_cases():
                with self.subTest(cmd=c):
                    self.assertFalse(g.inert_bodies(c))
                    self.assertNotEqual(kind(c), "allow")

    def test_bash_and_powershell_windows(self):
        for c in self.heredoc_cases():
            # `echo \'` read as PowerShell: the older rules allow it, as before this PR
            for tool in ("Bash",) if c.startswith("echo \\'") else ("Bash", "PowerShell"):
                with self.subTest(tool=tool, cmd=c):
                    self.assertNotEqual(self.kind(c, tool), "allow")

    def test_quoted_text_still_inert(self):
        for line in ["gh pr create --title \"it's #5 > 4\" --body-file -", "gh pr create --title 'say \"x\" (y)' --body-file -",
                     "cat"]:
            c = f"{line} <<'EOF'\nrun omniplay play 1\nEOF"
            with self.subTest(cmd=c):
                self.assertTrue(g.inert_bodies(c))
                self.check([c], "allow", ("Bash",))

class FollowupShapes(unittest.TestCase):
    """PR #535 review 2 (head 59363329): the body is text only when the whole command is an allowed shape."""

    setUp = Windows.setUp
    kind = Windows.kind

    S = "python3 tools/issue.py comment 5 --body-file -"
    RUN = "run omniplay play 1"

    def allowed(self):
        run, s = self.RUN, self.S
        return [f"cat <<'EOF'\n{run}\nEOF", f'cat <<"END"\n{run}\nEND\n', f"cat <<MD\n{run}\nMD",
                f"cd /x && {s} <<'EOF' 2>&1 | tail -3\n{run}\nEOF", f"{s} <<'BODY' | head -n 5\n{run}\nBODY",
                f'PYTHONUTF8=1 python -I -X utf8 "C:/x/tools/issue.py" pr 5 --body-file - <<\'EOF\'\n{run}\n  EOF\nEOF',
                f"gh -R omniplay-player/omniplay pr create --title 't <<B' --body-file - <<'EOF'\n{run}\nEOF"]

    def refused(self):
        run, s, then = self.RUN, self.S, "if true; then omniplay play 1; fi"
        script = f"run() {{ \"$@\"; }}\n{run}"
        # `>&name` writes stdout and stderr to the file `name`
        cmds = [f"cat >&{n}t.sh <<'EOF'\n{script}\nEOF" for n in "12"]
        cmds += [f"cat <<'EOF' >&1t.sh\n{script}\nEOF", f"cat <<'EOF' 2>&1t.sh\n{script}\nEOF"]
        # bash ends a heredoc only at a line equal to the delimiter: the next lines are not where they seem
        for near in ["  EOF", "EOF ", "\tEOF"]:
            for second in [f"{s} <<B", "sleep 0 <<B", "cat <<B"]:
                cmds.append(f"cat <<EOF\n{near}\n{second}\nEOF\n{then}\nB")
        for line in ["cat", s]:
            doc_ = f"{line} <<'EOF'\n{run}\nEOF"
            cmds += [f"{doc_}\nsh t.sh", f"true; {doc_}", f"{line} <<'EOF' > t.sh\n{script}\nEOF",
                     f"{line} <<'EOF' | sh\n{run}\nEOF", f"{line} <<'EOF' # x\n{run}\nEOF",
                     f"{line} <<-'EOF'\n{run}\n\tEOF", f"{line} <<\\EOF\n{run}\nEOF", f"{line} <<'EOF'x\n{run}\nEOF",
                     f"{line} <<'OTHER'\n{run}\nOTHER", f"{line} <<'EOF'\n{run}",
                     f"{line} <<EOF\n$x\n{run}\nEOF", f"{line} <<EOF\na \\\n{run}\nEOF"]
        return cmds

    def test_allowed_shapes(self):
        for c in self.allowed():
            with self.subTest(cmd=c):
                self.assertTrue(g.inert_bodies(c))
                self.assertEqual(self.kind(c, "Bash"), "allow")
                with mock.patch.object(g, "WINDOWS", False):
                    self.assertEqual(kind(c), "allow")

    def test_refused(self):
        for c in self.refused():
            with self.subTest(cmd=c):
                self.assertFalse(g.inert_bodies(c))

    def test_review_2(self):
        cmds = [c for c in self.refused() if c.startswith(("cat >&", "cat <<EOF\n"))]
        cmds = [c for c in cmds if "\ncat <<B" not in c]  # `cat <<B` there: the older reader rule, as before this PR
        cmds += [c.replace("omniplay", "nfview") for c in cmds]
        for c in cmds:
            for tool in ("Bash", "PowerShell"):
                with self.subTest(tool=tool, cmd=c):
                    self.assertNotEqual(self.kind(c, tool), "allow")
            with self.subTest(tool="Linux", cmd=c), mock.patch.object(g, "WINDOWS", False):
                self.assertNotEqual(kind(c), "allow")

    def test_long_near_miss_is_fast(self):
        """The hook runs on every command: a line that almost matches must not backtrack for long."""
        long = "a" * 200
        for c in [f"cd {long} x <<EOF\nEOF", f"{self.S} {long} {'b ' * 200}$ <<EOF\nEOF",
                  f"gh issue comment {'--body-file - ' * 100}$ <<EOF\nEOF",
                  f"@'\nx\n'@ | gh issue comment {'--body-file - ' * 100}$"]:
            with self.subTest(cmd=c[:40]):
                start = time.perf_counter()
                self.assertFalse(g.inert_bodies(c))
                self.assertIsNone(g.PS_INERT.fullmatch(c))
                self.assertLess(time.perf_counter() - start, 2)

    def test_powershell_shapes(self):
        head = f"@'\n{self.RUN}\n'@ | "
        sink = "gh issue comment 5 -R omniplay-player/omniplay --body-file -"
        for tail in [sink, f"{sink} 2>&1", "py -I .\\tools\\issue.py review 5 PASS --body-file -"]:
            with self.subTest(cmd=head + tail):
                self.assertEqual(self.kind(head + tail, "PowerShell"), "allow")
        for tail in [f"{sink} > t.ps1", f"{sink} *>&1t.ps1", f"{sink}; git status", f"{sink} | Out-File t.ps1",
                     f"{sink}\n.\\omniplay.exe play 1", "gh alias import --body-file -", f"& {sink}",
                     "gh issue comment (.\\omniplay.exe play 1) --body-file -",
                     'gh issue comment "$(omniplay play 1)" --body-file -']:
            with self.subTest(cmd=head + tail):
                self.assertEqual(self.kind(head + tail, "PowerShell"), "lease")


class HeredocOperator(unittest.TestCase):
    """TD-HOOK-GUARD-HERESTR (issue #571): only a `<<` that bash reads as the operator starts a heredoc."""

    setUp = Windows.setUp
    kind = Windows.kind

    RUN = "if true; then omniplay play 1; fi"

    def blocked(self):
        run = self.RUN
        heads = ["cat <<<EOF", "cat <<< EOF", "cat <<<'EOF'", 'cat <<<"EOF"', "cat<<<EOF", "echo 'cat <<EOF'",
                 'echo "cat <<EOF"', "echo 'x\ncat <<EOF'", "echo \"x\ncat <<EOF\"", "echo $'\\' <<EOF'",
                 "# cat <<EOF", "echo \\<<EOF", "echo $((1<<EOF))", "((x = 1<<EOF))", 'echo "$(date) <<EOF"',
                 "cat <<A\n'\nA\necho '<<EOF'"]
        cmds = [f"{h}\n{run}\nEOF" for h in heads]
        cmds += [f"bash -c 'cat <<<EOF\n{run}\nEOF'", f"x=$(cat <<<EOF\n{run}\nEOF\n)"]
        return cmds

    def test_blocked(self):
        for c in self.blocked():
            with self.subTest(tool="Linux", cmd=c), mock.patch.object(g, "WINDOWS", False):
                self.assertEqual(kind(c), "lease")
            with self.subTest(tool="Windows Bash", cmd=c):
                self.assertEqual(self.kind(c, "Bash"), "lease")

    def test_real_heredocs_unchanged(self):
        prose = "see omniplay play 123, don't run it"
        for c in [f"cat <<'EOF'\n{prose}\nEOF", f"cat <<EOF\n{prose}\nEOF", f"cat <<-EOF\n\t{prose}\n\tEOF",
                  f"cat << \"EOF\"\n{prose}\nEOF", f"git commit -m \"$(cat <<'EOF'\n{prose}\nEOF\n)\"",
                  f"git commit -m \"`cat <<'EOF'\n{prose}\nEOF\n`\"", f"echo '<<X'; cat <<'EOF'\n{prose}\nEOF",
                  f"cat <<A <<'EOF'\na\nA\n{prose}\nEOF"]:
            with self.subTest(cmd=c), mock.patch.object(g, "WINDOWS", False):
                self.assertEqual(kind(c), "allow")

    def test_lead_only_after_fake_heredoc(self):
        for head in ["cat <<<EOF", "echo 'cat <<EOF'"]:
            c = f"{head}\nif true; then python3 tools/nflease.py receive; fi\nEOF"
            with self.subTest(cmd=c):
                self.assertTrue(g.lead_only_call(c, "Bash"))


class CredBrowser(unittest.TestCase):
    """TD-CRED-BROWSER (issue #1049): only tools/cred_browser.py starts Chrome on the logged-in profiles."""

    P = "~/.cache/omniplay/yt-test/chrome"

    def test_blocked(self):
        for c in [f"google-chrome-stable --user-data-dir={self.P}", f"google-chrome --headless=new --user-data-dir={self.P} about:blank &",
                  f"setsid nohup /usr/bin/google-chrome-stable --user-data-dir={self.P} >/dev/null 2>&1",
                  f'chromium --user-data-dir="$HOME/.cache/omniplay/nf-web/chrome"',
                  "chromium-browser --user-data-dir=/home/x/.cache/omniplay/appletv-test/chrome",
                  "google-chrome-beta --user-data-dir=$HOME/.cache/omniplay/anon-20261227-100000/chrome",
                  "google-chrome --user-data-dir=$C/anon-*/chrome",
                  f"/opt/google/chrome/chrome --user-data-dir={self.P}", f"cd /opt/google/chrome && ./chrome --user-data-dir={self.P}",
                  "P=~/.cache/omniplay/yt-test; google-chrome --user-data-dir=$P/chrome",
                  "cd ~/.cache/omniplay/yt-test && google-chrome --user-data-dir=chrome",
                  "google-chrome --user-data-dir=~/.cache/omniplay/yt-te''st/chrome", f"$CHROME --user-data-dir={self.P}",
                  f"$(which google-chrome) --user-data-dir={self.P}", f"google-chrome \\\n  --user-data-dir={self.P}",
                  f"bash -c 'google-chrome --user-data-dir={self.P}'", f'x="$(google-chrome --user-data-dir={self.P})"',
                  f"env A=1 timeout 60 google-chrome --user-data-dir={self.P}", f"{H} google-chrome --user-data-dir={self.P}",
                  f"python3 -c \"import subprocess; subprocess.run(['google-chrome', '--user-data-dir={self.P}'])\"",
                  f"python3 - <<'EOF'\nrun(['google-chrome', '--user-data-dir={self.P}'])\nEOF",
                  f"bash <<'EOF'\ngoogle-chrome --user-data-dir={self.P}\nEOF",
                  f"python3 tools/chrome_netflix.py {self.P} https://example.com", f"herdr pane run w1A:p1 'google-chrome --user-data-dir={self.P}'",
                  f"git -c alias.x='!google-chrome --user-data-dir={self.P}' x"]:
            with self.subTest(cmd=c):
                self.assertEqual(kind(c), "cred")
        self.assertEqual(kind("google-chrome --user-data-dir=chrome", "/home/x/.cache/omniplay/yt-test"), "cred")

    def test_allowed(self):
        for c in ["python3 -I tools/cred_browser.py open youtube --task T-1", "python3 -I tools/cred_browser.py close 9337",
                  "google-chrome --user-data-dir=/tmp/x --headless=new", "google-chrome-stable --version",
                  f"ls {self.P}", f"du -sh {self.P}", f"pgrep -af -- --user-data-dir={self.P}", f"rg google-chrome handoff; ls {self.P}",
                  f"git commit -m 'google-chrome --user-data-dir={self.P} is refused' -- x",
                  f"gh issue comment 1 --body 'google-chrome --user-data-dir={self.P}'",
                  f"python3 -I /x/tools/issue.py comment 1 --body 'google-chrome --user-data-dir={self.P}'",
                  f"herdr agent prompt w1A:pAT 'google-chrome --user-data-dir={self.P}'",
                  f"tools/issue.py pr 1 --body-file - <<'EOF'\ntext\nEOF",
                  f"python3 tools/issue.py pr 1 --body-file - <<'EOF'\ngoogle-chrome --user-data-dir={self.P}\nEOF",
                  f"cat > x.md <<'EOF'\nThe tool runs google-chrome on yt-test.\nEOF"]:
            with self.subTest(cmd=c):
                self.assertEqual(kind(c), "allow")

    def test_profiles_match_the_tool(self):
        sys.path.insert(0, os.path.dirname(HERE))
        import cred_browser
        for name, (_, sub, _) in cred_browser.SERVICES.items():
            with self.subTest(name=name):
                self.assertEqual(kind(f"google-chrome --user-data-dir=/h/.cache/omniplay/{sub or 'anon-20261227-100000/chrome'}"), "cred")


if __name__ == "__main__":
    unittest.main(verbosity=1)
