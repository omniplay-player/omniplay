#!/usr/bin/env python3
"""Writes sabr_response.ump: a synthetic SABR (UMP) response for Y-SABR tests.

All values are made up. No data comes from YouTube. The protobuf and UMP
encoders here are separate from src/youtube_sabr.rs, so the Rust tests check
the Rust parser against an independent writer.

UMP integer format: GV UmpWriter.writeVarInt (googlevideo commit 407a418).
Field numbers: proto/youtube/sabr.proto.

Run: python3 -I tests/fixtures/youtube/gen_sabr_fixture.py
"""

import os
import struct


def pb_varint(v):
    out = bytearray()
    while True:
        b = v & 0x7F
        v >>= 7
        if v:
            out.append(b | 0x80)
        else:
            out.append(b)
            return bytes(out)


def f_int(field, v):
    return pb_varint(field << 3) + pb_varint(v)


def f_bytes(field, b):
    if isinstance(b, str):
        b = b.encode()
    return pb_varint(field << 3 | 2) + pb_varint(len(b)) + b


def f_double(field, v):
    return pb_varint(field << 3 | 1) + struct.pack("<d", v)


def ump_varint(v):
    if v < 128:
        return bytes([v])
    if v < 16384:
        return bytes([(v & 0x3F) | 0x80, v >> 6])
    if v < 2097152:
        return bytes([(v & 0x1F) | 0xC0, (v >> 5) & 0xFF, v >> 13])
    if v < 268435456:
        return bytes([(v & 0x0F) | 0xE0, (v >> 4) & 0xFF, (v >> 12) & 0xFF, v >> 20])
    return b"\xf0" + struct.pack("<I", v)


def part(kind, data):
    return ump_varint(kind) + ump_varint(len(data)) + data


def pattern(n, seed):
    return bytes((i * 7 + seed) % 256 for i in range(n))


VIDEO_ID = "synthVid001"
LMT = 1_700_000_000_000_000
COOKIE = b"synthetic-playback-cookie"
URL = "https://redirect.invalid/videoplayback"

fmt_id = f_int(1, 248) + f_int(2, LMT)

fim = (
    f_bytes(1, VIDEO_ID)
    + f_bytes(2, fmt_id)
    + f_int(3, 60_000)
    + f_int(4, 12)
    + f_bytes(5, 'video/webm; codecs="vp9"')
    + f_bytes(6, f_int(3, 0) + f_int(4, 299))
)

# Header id 0 is left out, as a proto3 encoder does.
init_header = (
    f_bytes(2, VIDEO_ID)
    + f_int(3, 248)
    + f_int(4, LMT)
    + f_int(8, 1)
    + f_bytes(13, fmt_id)
    + f_int(14, 300)
)

seg_header = (
    f_int(1, 1)
    + f_bytes(2, VIDEO_ID)
    + f_int(3, 248)
    + f_int(4, LMT)
    + f_int(8, 0)
    + f_int(9, 1)
    + f_int(11, 0)
    + f_int(12, 5000)
    + f_bytes(13, fmt_id)
    + f_int(14, 25_000)
)
seg = pattern(25_000, 1)

cue1 = f_bytes(
    1,
    f_int(1, 1) + f_int(2, 1) + f_double(3, 15.0) + f_double(4, 0.5) + f_bytes(6, "ad-break-1"),
) + f_int(2, 2) + f_int(3, 4) + f_bytes(4, f_int(1, 900_000) + f_int(3, 90_000))
cue2 = f_bytes(
    1,
    f_int(1, 1) + f_int(2, 3) + f_double(3, 6.5) + f_bytes(6, "ad-break-2"),
) + f_int(2, 1) + f_bytes(4, f_int(1, 30_000))
cuepoints = f_bytes(1, cue1) + f_bytes(1, cue2)

nrp = (
    f_int(1, 15_000)
    + f_int(2, 15_000)
    + f_int(4, 0)
    + f_bytes(7, COOKIE)
    + f_bytes(8, VIDEO_ID)
)

data = b"".join(
    [
        part(58, f_int(1, 1)),
        part(42, fim),
        part(20, init_header),
        part(21, b"\x00" + pattern(300, 0)),
        part(22, b"\x00"),
        part(20, seg_header),
        part(21, b"\x01" + seg[:20_000]),
        part(21, b"\x01" + seg[20_000:]),
        part(22, b"\x01"),
        part(300, b"\x01\x02\x03\x04"),
        part(57, b"\x08\x01\x10\x04"),
        part(69, cuepoints),
        part(35, nrp),
        part(43, f_bytes(1, URL)),
        part(44, f_bytes(1, "synthetic") + f_int(2, 2)),
    ]
)

out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "sabr_response.ump")
with open(out, "wb") as f:
    f.write(data)
print(out, len(data))
