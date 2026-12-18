"""End-to-end positive and negative tests using the personal ROM configuration."""
import hashlib
import os
from pathlib import Path
import subprocess
import tempfile

rom = Path(os.environ["FERRISCE_ROM"])
before = hashlib.sha256(rom.read_bytes()).digest()
with tempfile.TemporaryDirectory(prefix="FerrisCE test ") as tmp:
    def ce(*args, cwd=tmp, failure=None):
        result = subprocess.run(["cargo", "ce", *args], cwd=cwd, text=True,
                                stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=120)
        if failure is None:
            if result.returncode or (args == ("test",) and "PASS: CETEST" not in result.stdout):
                raise RuntimeError(result.stdout)
        elif not result.returncode or failure not in result.stdout:
            raise RuntimeError(result.stdout)
    ce("new", "9bad", failure="cargo ce new")
    ce("new", "CeTest")
    app = Path(tmp) / "CeTest"
    source = app / "src/lib.rs"
    ce("new", "CeTest", failure="exist")
    ce("test", cwd=app)
    ce("native", "test", cwd=app)
    source.write_text(source.read_text().replace("    0\n", "    7\n"))
    ce("test", cwd=app, failure='result Some("07")')
    ce("native", "test", cwd=app, failure='result Some("07")')
if hashlib.sha256(rom.read_bytes()).digest() != before:
    raise RuntimeError("Original ROM changed")
print("PASS: project creation, collision protection, TI-OS success and failure, ROM integrity")
