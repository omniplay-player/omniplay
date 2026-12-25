import base64
import io
import os
import subprocess
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sabr_req_fields as t  # noqa: E402

TOOL = os.path.join(os.path.dirname(os.path.abspath(__file__)), "sabr_req_fields.py")


def varint(n):
    out = bytearray()
    while True:
        b = n & 0x7F
        n >>= 7
        if n:
            out.append(b | 0x80)
        else:
            out.append(b)
            return bytes(out)


def vfield(num, val):
    return varint(num << 3) + varint(val)


def lfield(num, data):
    return varint(num << 3 | 2) + varint(len(data)) + data


def run(data):
    return subprocess.run(
        [sys.executable, "-I", TOOL], input=data, capture_output=True
    )


class ValueTreeTest(unittest.TestCase):
    def test_f1_f38_f72_f79_tree(self):
        secret = b"SECRETTOKEN-xyz"
        f38 = vfield(1, 5) + lfield(2, vfield(3, 77) + lfield(4, secret))
        f72 = vfield(1, 9)
        f79 = lfield(1, secret)
        f1 = lfield(38, f38) + lfield(72, f72) + lfield(79, f79)
        lines = t.render(lfield(1, f1))
        self.assertIn("  f38 len len=%d" % len(f38), lines)
        self.assertIn("    f1 varint len=1 value=5", lines)
        self.assertIn("      f3 varint len=1 value=77", lines)
        self.assertIn("      f4 len len=%d" % len(secret), lines)
        self.assertIn("    f1 varint len=1 value=9", lines)
        self.assertNotIn("SECRET", "\n".join(lines))

    def test_f19_still_length_only(self):
        body = lfield(19, lfield(1, vfield(1, 5)))
        lines = t.render(body)
        self.assertFalse(any("value=" in x for x in lines))


class SabrReqFieldsTest(unittest.TestCase):
    def sample(self):
        abr = vfield(28, 123456) + vfield(21, 720)
        fmt = vfield(1, 137) + vfield(2, 999) + lfield(3, b"SECRETX")
        return (
            lfield(1, abr)
            + lfield(17, fmt)
            + lfield(19, lfield(2, b"SECRET-PO-TOKEN") + lfield(3, b"SECRET-COOKIE"))
            + lfield(21, lfield(5, b"SECRET-CPN") + vfield(7, 42424242))
            + lfield(24, vfield(9, 31337))
        )

    def test_depth_and_values(self):
        out = "\n".join(t.render(self.sample()))
        lines = out.split("\n")
        self.assertTrue(any(l == "  f28 varint len=3 player_time_ms=123456" for l in lines))
        self.assertTrue(any(l == "  f1 varint len=2 itag=137" for l in lines))
        self.assertIn("f17 len len=", out)
        self.assertIn("  f2 varint len=2", out)
        self.assertIn("  f21 varint len=2 value=720", lines)
        self.assertIn("  f2 varint len=2 lmt=999", lines)
        self.assertIn("  f3 len len=7 xtags_len=7", lines)

    def test_f1_children(self):
        abr = (vfield(1, 5) + lfield(2, b"SECRETLEN") + varint(9 << 3 | 5)
               + (77).to_bytes(4, "little") + varint(10 << 3 | 1)
               + (88).to_bytes(8, "little"))
        lines = t.render(lfield(1, abr))
        self.assertIn("  f1 varint len=1 value=5", lines)
        self.assertIn("  f2 len len=9", lines)
        self.assertIn("  f9 i32 len=4 value=77", lines)
        self.assertIn("  f10 i64 len=8 value=88", lines)
        self.assertNotIn("SECRETLEN", "\n".join(lines))

    def test_f19_lengths_only(self):
        lines = t.render(lfield(19, lfield(2, b"SECRET") + vfield(4, 31337)))
        self.assertNotIn("31337", "\n".join(lines))
        self.assertIn("  f2 len len=6", lines)

    def test_one_line_trial(self):
        r = run(base64.b64encode(bytes([10, 2, 8, 5])))
        self.assertIn("  f1 varint len=1 value=5", r.stdout.decode())

    def test_fields_21_24_numbers_only(self):
        lines = t.render(self.sample())
        self.assertIn("  f5 len len=10", lines)
        self.assertIn("  f7 varint len=4", lines)
        self.assertIn("  f9 varint len=3", lines)
        out = "\n".join(lines)
        self.assertNotIn("42424242", out)
        self.assertNotIn("31337", out)

    def test_no_content_leak(self):
        r = run(base64.b64encode(self.sample()))
        self.assertEqual(r.returncode, 0)
        for secret in (b"SECRET", b"TOKEN", b"COOKIE", b"CPN"):
            self.assertNotIn(secret, r.stdout)
        self.assertIn(b"f2 len len=15", r.stdout)

    def test_bad_base64(self):
        r = run(b"not*base64-SECRETINPUT")
        self.assertEqual(r.returncode, 1)
        self.assertEqual(len(r.stdout.decode().splitlines()), 1)
        self.assertNotIn(b"SECRETINPUT", r.stdout + r.stderr)

    def test_corrupt_protobuf(self):
        r = run(base64.b64encode(b"\x0a\x7fSECRETINPUT"))
        self.assertEqual(r.returncode, 1)
        self.assertEqual(len(r.stdout.decode().splitlines()), 1)
        self.assertNotIn(b"SECRETINPUT", r.stdout + r.stderr)

    def test_one_line_example(self):
        r = run(base64.b64encode(bytes([8, 1])))
        self.assertEqual(r.returncode, 0)
        self.assertEqual(r.stdout.decode().strip(), "f1 varint len=1")


if __name__ == "__main__":
    unittest.main()
