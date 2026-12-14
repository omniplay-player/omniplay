#!/usr/bin/env python3
"""DEF-RC2-SIGINT check: does nfplay keep its SIGINT handler through mpv and the release?

  python3 -I tools/sigrepro.py <nfplay> <gap_ms|-> [--log FILE] [--wait S]

Runs "<nfplay> test-play vo=null ao=null" through the MAIN tree headless.sh, in its own session
(like nflease). After --wait seconds (default 8) it sends SIGINT to nfplay itself.
  gap_ms: send a 2nd SIGINT gap_ms later; print whether SIGINT was still caught just before it.
  -     : send only one SIGINT; watch SigCgt every 5 ms until nfplay exits.
SigCgt is read from /proc/<pid>/status (bit 1 = SIGINT). Last line: "returncode <n>".
A returncode of -2 means SIGINT killed the process (default action): the defect.
"""
import argparse, os, signal, subprocess, sys, time

HEADLESS = "/home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/tools/headless.sh"

ap = argparse.ArgumentParser()
ap.add_argument("nfplay")
ap.add_argument("gap")
ap.add_argument("--log", default=os.devnull)
ap.add_argument("--wait", type=float, default=8)
a = ap.parse_args()

log = open(a.log, "w")
p = subprocess.Popen([HEADLESS, a.nfplay, "test-play", "vo=null", "ao=null"],
                     stdout=log, stderr=subprocess.STDOUT, start_new_session=True)


def sigint_caught():
    try:
        for line in open(f"/proc/{p.pid}/status"):
            if line.startswith("SigCgt:"):
                return bool(int(line.split()[1], 16) & (1 << (signal.SIGINT - 1)))
    except (FileNotFoundError, ProcessLookupError):
        pass
    return None


time.sleep(a.wait)
if p.poll() is not None:
    sys.exit(f"nfplay ended before the 1st SIGINT: returncode {p.returncode}")
comm = open(f"/proc/{p.pid}/comm").read().strip()
print(f"pid {p.pid} comm={comm} SIGINT caught before 1st: {sigint_caught()}")
p.send_signal(signal.SIGINT)
if a.gap == "-":
    lost = False
    while p.poll() is None:
        if sigint_caught() is False:
            lost = True
        time.sleep(0.005)
    print(f"SIGINT caught until exit: {not lost}")
else:
    time.sleep(int(a.gap) / 1000)
    print(f"SIGINT caught before 2nd ({a.gap} ms later): {sigint_caught()}")
    p.send_signal(signal.SIGINT)
try:
    rc = p.wait(timeout=30)
except subprocess.TimeoutExpired:
    p.kill()
    rc = p.wait()
    print("timeout, killed")
print(f"returncode {rc}")
