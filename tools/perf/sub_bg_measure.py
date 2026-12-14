#!/usr/bin/env python3
"""Subtitle box measurement for REQ-PLAY-056 (DEF-SUB-BG).

Usage:
  sub_bg_measure.py --base BASE.png --ref REF.png --shot SHOT.png --log LOG [--expect none|ratio:0.4]

Inputs (all of the same paused frame, from `shot=` of NFVIEW_UI_SCRIPT):
  --base  subtitles off (the base picture).
  --ref   subtitles on with box opacity 0. It gives the glyph area: pixels where REF and BASE
          differ by more than 30 levels (any channel), grown by 3 px. The text and its shadow
          are in this area. The box itself is not, because at opacity 0 there is no box.
  --shot  subtitles on with the box opacity under test (REF itself for the opacity 0 case).
  --log   stderr of the run of SHOT with NFVIEW_SUB_BOX_LOG=1. The last "[subs] boxes" line with
          rectangles before "shot saved <SHOT>" gives the row boxes (points; times ppp = pixels).
Measured area: inside the row boxes (1 px kept off each edge: anti-aliased), outside the glyph area.
Brightness of a pixel: (R+G+B)/3. Result: mean over the measured area, for BASE and SHOT.
  --expect none       pass when |SHOT - BASE| <= 2 levels (REQ-PLAY-056 (1)).
  --expect ratio:0.4  pass when |SHOT - 0.4 * BASE| <= 3 levels (REQ-PLAY-056 (2), opacity 60).
Exit code 0 on pass, 1 on fail, 2 on bad input.
"""
import argparse
import math
import re
import sys

import numpy as np
from PIL import Image

GLYPH_DIFF = 30
GROW = 3


def load(path):
    return np.asarray(Image.open(path).convert("RGB"), dtype=np.int32)


def boxes_from_log(log, shot):
    boxes, ppp = None, None
    with open(log, encoding="utf-8", errors="replace") as f:
        for line in f:
            m = re.search(r"\[subs\] boxes ppp=([0-9.]+) (\S+)", line)
            if m:
                ppp = float(m.group(1))
                boxes = [tuple(float(v) for v in r.split(",")) for r in m.group(2).split(";")]
            if "shot saved " + shot in line:
                break
    return boxes, ppp


def grow(mask, n):
    out = mask.copy()
    h, w = mask.shape
    for dy in range(-n, n + 1):
        for dx in range(-n, n + 1):
            src = mask[max(0, -dy):h - max(0, dy), max(0, -dx):w - max(0, dx)]
            out[max(0, dy):h - max(0, -dy), max(0, dx):w - max(0, -dx)] |= src
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", required=True)
    ap.add_argument("--ref", required=True)
    ap.add_argument("--shot", required=True)
    ap.add_argument("--log", required=True)
    ap.add_argument("--expect", default="none")
    a = ap.parse_args()

    base, ref, shot = load(a.base), load(a.ref), load(a.shot)
    if not (base.shape == ref.shape == shot.shape):
        print(f"size differs: base {base.shape} ref {ref.shape} shot {shot.shape}")
        return 2
    boxes, ppp = boxes_from_log(a.log, a.shot)
    if not boxes:
        print(f"no '[subs] boxes' line before 'shot saved {a.shot}' in {a.log}")
        return 2

    glyph = grow(np.abs(ref - base).max(axis=2) > GLYPH_DIFF, GROW)
    inbox = np.zeros(glyph.shape, dtype=bool)
    h, w = glyph.shape
    for x0, y0, x1, y1 in boxes:
        px0, py0 = math.ceil(x0 * ppp) + 1, math.ceil(y0 * ppp) + 1
        px1, py1 = math.floor(x1 * ppp) - 1, math.floor(y1 * ppp) - 1
        inbox[max(0, py0):min(h, py1), max(0, px0):min(w, px1)] = True
    area = inbox & ~glyph
    n = int(area.sum())
    if n == 0:
        print("measured area is empty")
        return 2
    lum_base = float(base.sum(axis=2)[area].mean() / 3)
    lum_shot = float(shot.sum(axis=2)[area].mean() / 3)
    print(f"boxes={len(boxes)} ppp={ppp} box_px={int(inbox.sum())} glyph_px_in_box={int((inbox & glyph).sum())} area_px={n}")
    print(f"base={lum_base:.2f} shot={lum_shot:.2f} diff={lum_shot - lum_base:+.2f} ratio={lum_shot / lum_base if lum_base else float('nan'):.4f}")
    if a.expect == "none":
        ok = abs(lum_shot - lum_base) <= 2
        print(f"expect none: |diff| <= 2 -> {'PASS' if ok else 'FAIL'}")
    elif a.expect.startswith("ratio:"):
        r = float(a.expect.split(":", 1)[1])
        target = r * lum_base
        ok = abs(lum_shot - target) <= 3
        print(f"expect ratio {r}: target={target:.2f} err={lum_shot - target:+.2f} (<= 3) -> {'PASS' if ok else 'FAIL'}")
    else:
        print(f"bad --expect {a.expect}")
        return 2
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
