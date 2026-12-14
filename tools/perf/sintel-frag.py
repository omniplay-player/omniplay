#!/usr/bin/env python3
"""Sample sizes of the first fragment at a seek target, public Sintel 1080p (TD-SEEK-LATENCY).

Usage: python3 -I tools/perf/sintel-frag.py <secs>...
Reads the sidx of testcontent::VIDEO_1080P, then the moof of the fragment that holds each
target, and prints: fragment start and size, the end of the moof, the sizes of the first 4
samples, and `need2` = bytes from the fragment start to the end of sample 2 (moof, mdat
header, samples 1 and 2). docs/perf/seek.md uses need2 for the download rate before the first
frame.
"""
import struct
import sys
import urllib.request

URL = "https://storage.googleapis.com/shaka-demo-assets/sintel-widevine/v-1080p-4500k-libx264.mp4"


def get(a, b):
    req = urllib.request.Request(URL, headers={"Range": f"bytes={a}-{b}"})
    with urllib.request.urlopen(req) as r:
        return r.read()


def boxes(b, o=0, e=None):
    e = len(b) if e is None else e
    while o + 8 <= e:
        sz, t = struct.unpack(">I4s", b[o:o + 8])
        h = 8
        if sz == 1:
            sz = struct.unpack(">Q", b[o + 8:o + 16])[0]
            h = 16
        if sz < h:
            return
        yield t, o, o + sz, h
        o += sz


def fragments():
    head = get(0, 200000)
    s, e, h = next((s, e, h) for t, s, e, h in boxes(head) if t == b"sidx")
    b = head[s + h:e]
    ts = struct.unpack(">I", b[8:12])[0]
    if b[0] == 0:
        ept, first = struct.unpack(">II", b[12:20])
        o = 20
    else:
        ept, first = struct.unpack(">QQ", b[12:28])
        o = 28
    n = struct.unpack(">H", b[o + 2:o + 4])[0]
    o += 4
    out, off, t = [], e + first, ept
    for _ in range(n):
        size, dur, _ = struct.unpack(">III", b[o:o + 12])
        o += 12
        size &= 0x7FFFFFFF
        out.append((t / ts, off, size))
        off += size
        t += dur
    return out


def trun_sizes(blob, s, e, sizes):
    for t, a, z, h in boxes(blob, s, e):
        if t == b"traf":
            trun_sizes(blob, a + h, z, sizes)
        elif t == b"trun":
            fl = struct.unpack(">I", blob[a + h:a + h + 4])[0] & 0xFFFFFF
            cnt = struct.unpack(">I", blob[a + h + 4:a + h + 8])[0]
            p = a + h + 8 + (4 if fl & 1 else 0) + (4 if fl & 4 else 0)
            for _ in range(cnt):
                p += 4 if fl & 0x100 else 0
                if fl & 0x200:
                    sizes.append(struct.unpack(">I", blob[p:p + 4])[0])
                    p += 4
                p += 4 if fl & 0x400 else 0
                p += 4 if fl & 0x800 else 0


def main():
    frags = fragments()
    for target in map(float, sys.argv[1:]):
        start, off, size = max((f for f in frags if f[0] <= target), key=lambda f: f[0])
        blob = get(off, off + 65535)
        moof = next((s, e, h) for t, s, e, h in boxes(blob) if t == b"moof")
        mdat_h = next(h for t, s, e, h in boxes(blob) if t == b"mdat")
        sizes = []
        trun_sizes(blob, moof[0] + moof[2], moof[1], sizes)
        need2 = moof[1] + mdat_h + sum(sizes[:2])
        print(f"target={target:.3f} frag_start={start:.3f} frag_bytes={size} moof_end={moof[1]} "
              f"samples={len(sizes)} first4={sizes[:4]} need2={need2}")


if __name__ == "__main__":
    main()
