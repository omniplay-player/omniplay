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


class SabrReqFieldsTest(unittest.TestCase):
    def sample(self):
        abr = vfield(28, 123456) + vfield(21, 720)
        fmt = vfield(1, 137) + vfield(2, 999)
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
        self.assertNotIn("999", out)
        self.assertNotIn("720", out)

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
