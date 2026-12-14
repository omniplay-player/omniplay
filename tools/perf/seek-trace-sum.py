#!/usr/bin/env python3
"""Summary of tools/perf/seek-trace.sh logs (TD-SEEK-LATENCY, docs/perf/seek.md).

Usage: python3 -I tools/perf/seek-trace-sum.py <run log>...
One row per [seek-trace] line: load, the step times in ms from the seek call, the segments
of the critical path, their sum, and the sum against resume_ms of the [seek] line.
Segments: req (call -> video Range sent), ttfb, moof (headers -> moof in), frame (moof ->
first frame at the target decoded), show (-> frame handed out), audio wait (-> clock
started), out (-> clock moving = resume_ms).
"""
import re
import sys


def num(d, k):
    v = d.get(k, "-")
    return None if v == "-" else float(v)


def main():
    print("| run | load（start～max） | target | v_req | v_ttfb | v_moof | v_frame | v_frag | v_bytes | a_ttfb | a_pcm | shown | start | resume_ms | segments（req/ttfb/moof/frame/show/audio/out） | sum | diff |")
    print("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|")
    for path in sys.argv[1:]:
        run = re.search(r"run(\d+)", path)
        run = run.group(1) if run else path
        load = "-"
        traces, resumes = [], []
        for line in open(path, encoding="utf-8", errors="replace"):
            if line.startswith("lowload:"):
                d = dict(kv.split("=", 1) for kv in line.split()[1:] if "=" in kv)
                load = f"{d.get('load_start')}～{d.get('load_max')}"
            elif line.startswith("[seek-trace]"):
                traces.append(dict(kv.split("=", 1) for kv in line.split()[1:] if "=" in kv))
            elif line.startswith("[seek] target="):
                d = dict(kv.split("=", 1) for kv in line.split()[1:] if "=" in kv)
                resumes.append(d.get("resume_ms", "-"))
        for t, r in zip(traces, resumes):
            marks = [0.0] + [num(t, k) for k in ("v_req", "v_ttfb", "v_moof", "v_frame", "shown", "start", "resume")]
            if None in marks:
                segs, total, diff = "-", "-", "-"
            else:
                seg = [b - a for a, b in zip(marks, marks[1:])]
                segs = "/".join(f"{s:.0f}" for s in seg)
                total = f"{sum(seg):.1f}"
                diff = "-" if r == "-" else f"{(sum(seg) - float(r)) / float(r) * 100:+.1f}%"
            cols = [t.get(k, "-") for k in ("v_req", "v_ttfb", "v_moof", "v_frame", "v_frag", "v_bytes", "a_ttfb", "a_pcm", "shown", "start")]
            print(f"| {run} | {load} | {t['target']} | " + " | ".join(cols) + f" | {r} | {segs} | {total} | {diff} |")


if __name__ == "__main__":
    main()
