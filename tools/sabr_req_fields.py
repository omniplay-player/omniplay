#!/usr/bin/env python3
"""印出 1 個 SABR 請求 body 的 protobuf 欄位樹（觀察用）。

用法：python3 -I tools/sabr_req_fields.py < body.b64

只印欄位編號、wire type、長度、深度。數值只印這幾種：
格式 id 的 itag、lmt、xtags 長度，f1（ClientAbrState）直接子欄位的
varint、i32、i64 數值（player_time_ms 照舊），欄位 21 與 24 底下的欄位編號，
f1.f38、f72、f79 底下的子欄位樹（數值欄位印數值，len 只印長度）。
bytes 與字串欄位只印長度，不印內容（cookie、token、ad_cpns、PO token）。
"""
import base64
import binascii
import sys

WIRE_NAMES = {0: "varint", 1: "i64", 2: "len", 5: "i32"}

# 路徑（欄位編號的 tuple）對應的子訊息。其他的 len 欄位一律只印長度。
KNOWN_MESSAGES = {
    (1,): "ClientAbrState",
    (2,): "FormatId",
    (3,): "BufferedRange",
    (3, 1): "FormatId",
    (3, 6): "TimeRange",
    (16,): "FormatId",
    (17,): "FormatId",
    (19,): "StreamerContext",
    (19, 1): "ClientInfo",
    (19, 5): "SabrContext",
}
# 這些頂層欄位的內容未知，只遞迴印出欄位編號。
EXPLORE_ROOTS = {21, 24}
# f1 底下這些欄位遞迴印子欄位樹：varint、i32、i64 印數值，len 只印長度。
VALUE_TREE_PATHS = {(1, 38), (1, 72), (1, 79)}
MAX_DEPTH = 16


def read_varint(buf, pos):
    result = 0
    shift = 0
    while True:
        if pos >= len(buf):
            raise ValueError("protobuf truncated")
        b = buf[pos]
        pos += 1
        result |= (b & 0x7F) << shift
        if not b & 0x80:
            return result, pos
        shift += 7
        if shift > 63:
            raise ValueError("varint too long")


def parse(buf):
    """回傳 [(num, wire, value_or_bytes, length)]；格式錯誤時 raise ValueError。"""
    out = []
    pos = 0
    while pos < len(buf):
        key, pos = read_varint(buf, pos)
        num, wire = key >> 3, key & 7
        if num == 0:
            raise ValueError("invalid field number")
        if wire == 0:
            start = pos
            val, pos = read_varint(buf, pos)
            out.append((num, wire, val, pos - start))
        elif wire == 1:
            if pos + 8 > len(buf):
                raise ValueError("protobuf truncated")
            out.append((num, wire, int.from_bytes(buf[pos:pos + 8], "little"), 8))
            pos += 8
        elif wire == 5:
            if pos + 4 > len(buf):
                raise ValueError("protobuf truncated")
            out.append((num, wire, int.from_bytes(buf[pos:pos + 4], "little"), 4))
            pos += 4
        elif wire == 2:
            n, pos = read_varint(buf, pos)
            if pos + n > len(buf):
                raise ValueError("protobuf truncated")
            out.append((num, wire, buf[pos:pos + n], n))
            pos += n
        else:
            raise ValueError("unsupported wire type")
    return out


def walk_explore(buf, path, depth, lines):
    """欄位 21、24 底下：只印欄位編號、wire type、長度。"""
    for num, wire, payload, length in parse(buf):
        sub = path + (num,)
        lines.append("  " * depth + "f%d %s len=%d" % (num, WIRE_NAMES[wire], length))
        if wire == 2 and payload and depth < MAX_DEPTH:
            try:
                parse(payload)
            except ValueError:
                continue
            walk_explore(payload, sub, depth + 1, lines)


def walk_values(buf, depth, lines):
    """f1.f38、f72、f79 底下：數值欄位印數值，len 欄位只印長度。"""
    for num, wire, payload, length in parse(buf):
        text = "  " * depth + "f%d %s len=%d" % (num, WIRE_NAMES[wire], length)
        if wire != 2:
            text += " value=%d" % payload
        lines.append(text)
        if wire == 2 and payload and depth < MAX_DEPTH:
            try:
                parse(payload)
            except ValueError:
                continue
            walk_values(payload, depth + 1, lines)


def render(buf):
    lines = []
    _render(buf, (), 0, lines)
    return lines


def _render(buf, path, depth, lines):
    format_paths = {(2,), (3, 1), (16,), (17,)}
    for num, wire, payload, length in parse(buf):
        sub = path + (num,)
        text = "  " * depth + "f%d %s len=%d" % (num, WIRE_NAMES[wire], length)
        if wire == 0 and num == 1 and path in format_paths:
            text += " itag=%d" % payload
        elif wire == 0 and num == 2 and path in format_paths:
            text += " lmt=%d" % payload
        elif wire == 2 and num == 3 and path in format_paths:
            text += " xtags_len=%d" % length
        elif wire == 0 and num == 28 and path == (1,):
            text += " player_time_ms=%d" % payload
        elif wire != 2 and path == (1,):
            text += " value=%d" % payload
        lines.append(text)
        if wire != 2 or depth >= MAX_DEPTH:
            continue
        if not path and num in EXPLORE_ROOTS:
            walk_explore(payload, sub, depth + 1, lines)
        elif sub in VALUE_TREE_PATHS:
            try:
                parse(payload)
            except ValueError:
                continue
            walk_values(payload, depth + 1, lines)
        elif sub in KNOWN_MESSAGES:
            try:
                parse(payload)
            except ValueError:
                continue  # 欄位不是預期的訊息：只留長度
            _render(payload, sub, depth + 1, lines)


def main():
    raw = sys.stdin.buffer.read().strip()
    try:
        body = base64.b64decode(raw, validate=True)
        lines = render(body)
    except (binascii.Error, ValueError) as exc:
        # 只印原因，不印輸入內容。
        msg = str(exc) if isinstance(exc, ValueError) and not isinstance(exc, binascii.Error) else "invalid base64"
        print("error: " + msg)
        return 1
    if not lines:
        print("error: empty body")
        return 1
    print("\n".join(lines))
    return 0


if __name__ == "__main__":
    sys.exit(main())
