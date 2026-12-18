import unittest
from bridge import lower

HEADER = 'target datalayout = "e-p:24:8"\ntarget triple = "ez80"'
ENTRY = "define i8 @ce_main() #0 {\n  ret i8 0\n}\n"

class BridgeTests(unittest.TestCase):
    def test_bad_ir(self):
        for bad in ["load i8, ptr %p", "add i64 1, 2", "alloca i8", "ptrtoint ptr %p to i32"]:
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                lower(ENTRY.replace("ret", "%v = " + bad + "\n ret"), HEADER)

    def test_external_abi(self):
        for declaration in ("void @ce_put(i32)", "i8 @arbitrary()", "void @ce_clear(i8)"):
            with self.assertRaises(ValueError):
                lower(ENTRY + "declare " + declaration, HEADER)

    def test_widths(self):
        out = lower(ENTRY + "define zeroext i16 @n(i32 %x) #0 {\n ret i16 0\n}", HEADER)
        self.assertIn("define i16 @n(i32 %x)", out)
        self.assertNotIn("zeroext", out)
