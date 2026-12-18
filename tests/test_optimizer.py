"""Exercise the actual ADL bitcode transforms, including near misses."""
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
OPT = ROOT / ".tools/ce-opt"
DIS = ROOT / ".tools/llvm-ce/out/bin/llvm-dis"


def transform(stage, ir):
    with tempfile.TemporaryDirectory() as tmp:
        source = Path(tmp) / "input.ll"
        result = Path(tmp) / "output.bc"
        source.write_text('target datalayout = "e-p:24:8"\ntarget triple = "ez80"\n' + ir)
        subprocess.run([OPT, stage, source, result], check=True)
        return subprocess.check_output([DIS, result, "-o", "-"], text=True)


class OptimizerTests(unittest.TestCase):
    def test_counter_proof(self):
        loop = """
        declare void @observe(i32)
        define void @loop() {
        entry:
          br label %test
        test:
          %i = phi i32 [0, %entry], [%next, %body]
          %more = icmp ult i32 %i, 255
          br i1 %more, label %body, label %exit
        body:
          call void @observe(i32 1)
          %next = add i32 %i, 1
          br label %test
        exit:
          ret void
        }
        """
        self.assertIn("phi i8", transform("post", loop))
        for before, after in [("255", "256"), ("ult", "ule"), ("[0,", "[1,"),
                              ("i, 1", "i, 2"), ("observe(i32 1)", "observe(i32 %i)")]:
            with self.subTest(after=after):
                self.assertIn("phi i32", transform("post", loop.replace(before, after)))

    def test_print_requires_one_complete_chunk(self):
        for data, count, direct in [("abc", 3, True), ("a\\00c", 3, False),
                                    ("abc", 2, False), ("a" * 32, 32, True),
                                    ("a" * 33, 33, False)]:
            with self.subTest(data=data, count=count):
                length = len(data.replace("\\00", "x"))
                ir = f"""
                @s = private constant [{length} x i8] c"{data}"
                declare i24 @os_PutStrFull(ptr)
                define void @__ferrisce_print_str(ptr %s, i24 %n) {{ ret void }}
                define void @app() {{
                  call void @__ferrisce_print_str(ptr @s, i24 {count})
                  ret void
                }}
                """
                self.assertEqual("call i24 @os_PutStrFull" in transform("pre", ir), direct)
