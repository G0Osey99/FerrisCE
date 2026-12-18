"""End-to-end project tests through cargo ce on the personal ROM."""
import hashlib
import os
from pathlib import Path
import subprocess
import tempfile

rom = Path(os.environ["FERRISCE_ROM"])
before = hashlib.sha256(rom.read_bytes()).digest()
with tempfile.TemporaryDirectory(prefix="FerrisCE test ") as tmp:
    def ce(*args, cwd=tmp, failure=None, expect=None, absent=None):
        result = subprocess.run(["cargo", "ce", *args], cwd=cwd, text=True,
                                stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=300)
        if failure is None:
            if result.returncode or (expect and expect not in result.stdout):
                raise RuntimeError(result.stdout)
        elif not result.returncode or failure not in result.stdout:
            raise RuntimeError(result.stdout)
        if absent and absent in result.stdout:
            raise RuntimeError(result.stdout)
        return result.stdout
    ce("new", "9bad", failure="cargo ce new")
    ce("new", "CeTest")
    app = Path(tmp) / "CeTest"
    source = app / "src/main.rs"
    ce("new", "CeTest", failure="exist")
    ce("test", cwd=app, expect="PASS CETEST: zero exit status, launcher restored")
    # Cargo does not normally watch CE.name or the linker-only C inputs.
    original = source.read_text()
    csrc = app / "csrc"
    csrc.mkdir()
    header = csrc / "status.h"
    header.write_text("#define STATUS 7\n")
    c = csrc / "status.c"
    c.write_text('#include "status.h"\nunsigned char status(void) { return STATUS; }\n')
    source.write_text(original.replace("    0\n}", '    extern "C" { fn status() -> u8; }\n    unsafe { status() }\n}'))
    ce("test", cwd=app, failure="saw ['07']")
    header.write_text("#define STATUS 3\n")
    ce("test", cwd=app, failure="saw ['03']")
    c.write_text("unsigned char status(void) { return 0; }\n")
    ce("test", cwd=app, expect="PASS CETEST")
    (app / "CE.name").write_text("RENAMED\n")
    ce("test", cwd=app, expect="PASS RENAMED")
    c.unlink()
    ce("build", cwd=app, failure="native build failed")
    source.write_text(original)
    # A nonzero status fails the test.
    source.write_text(source.read_text().replace("    0\n}", "    7\n}"))
    ce("test", cwd=app, failure="saw ['07']")
    # A failed bounds check reports the function instead of rebooting, then
    # returns to the launcher after a key press.
    crash = """#![no_std]
#![no_main]
ferrisce::entry!(run);
#[inline(never)]
fn lookup(i: usize) -> u8 {
    let table = [1u8, 2, 3];
    table[i]
}
fn run() -> u8 {
    lookup(core::hint::black_box(7))
}
"""
    source.write_text(crash)
    out = ce("test", cwd=app, failure="program panicked: trap at ", absent="launcher not restored")
    if "in ce_cetest::lookup+0x" not in out or "saw ['FF']" not in out:
        raise RuntimeError(out)
    address = out.split("trap at ")[1][:6]
    ce("where", address, cwd=app, expect="ce_cetest::lookup+0x")
    # Explicit panics also abort in core (panic_immediate_abort) and report
    # the function the same way.
    source.write_text(crash.replace("    table[i]", '    if i > 2 { panic!("stop") }\n    table[i]'))
    ce("test", cwd=app, failure="in ce_cetest::lookup+0x", absent="launcher not restored")
    # A failing ferrisce::testing assertion fails the test with its line.
    source.write_text("""#![no_std]
#![no_main]
use ferrisce::{check, testing::{Test, Value}};
ferrisce::entry!(run);
const TESTS: &[Test] = ferrisce::tests![good, bad];
const VALUES: &[Value] = &[];
fn good() -> Result<(), u32> { check!(usize::MAX == 0xffffff); Ok(()) }
fn bad() -> Result<(), u32> {
    check!(core::hint::black_box(2u8) + 2 == 5);
    Ok(())
}
fn run() -> u8 { ferrisce::testing::run(TESTS, VALUES) }
""")
    ce("test", cwd=app, failure="bad: FAIL line 9")
    # A compile error is reported with rustc's diagnostics.
    source.write_text(source.read_text().replace("Ok(()) }", "Ok(())", 1))
    ce("build", cwd=app, failure="error")
if hashlib.sha256(rom.read_bytes()).digest() != before:
    raise RuntimeError("Original ROM changed")
print("PASS: project creation, collision protection, exit status, test failures, trap reports, diagnostics, ROM integrity")
