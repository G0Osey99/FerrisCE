"""Save and relaunch on a single temporary TI-OS copy. No heap required."""
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import device

with tempfile.TemporaryDirectory(prefix="ce-save-") as tmp:
    subprocess.run(["cargo", "ce", "new", "A0FCE"], cwd=tmp, check=True)
    app = Path(tmp) / "A0FCE"
    (app / "src/main.rs").write_text(r'''#![no_std]
#![no_main]
use ferrisce::{appvar, os};
ferrisce::entry!(run);

fn run() -> u8 {
    let name = "FCE8SAVE";
    let mut data = [0; 8];
    let status = match appvar::read(name, &mut data) {
        Err(appvar::Error::Open) if appvar::replace(name, b"save\0v08").is_ok() => {
            ferrisce::println!("FCE-SAVED");
            0
        }
        Ok(8) if &data == b"save\0v08" => {
            ferrisce::println!("FCE-LOADED");
            0
        }
        _ => 1,
    };
    os::wait_key();
    status
}
''')
    subprocess.run(["cargo", "ce", "build"], cwd=app, check=True)
    program = app / "target/ez80-none-elf/release/ce/A0FCE.8xp"
    # The launcher returns to the first program after exit. Ask CEmu for
    # this ROM's sorted index in a separate disposable boot before relaunch.
    probe = device.run(program, "A0FCE", keys="tap enter; wait 1800; asmlist")
    index = re.search(r"^\[headless\] asm +([0-9]+) A0FCE ", probe["log"], re.M)
    if not index or device.check(probe, quiet=True) or not probe["launcher"]:
        sys.exit("Could not locate the save fixture in the launcher")
    select = "tap down; wait 120; " * int(index[1])
    result = device.run(program, "A0FCE", keys=(
        f"tap enter; wait 1800; {select}tap enter; wait 1500; tap enter"))
    lines = [s for s in result["log"].splitlines() if s.startswith("FCE-")]
    if (result["code"] or not result["launcher"] or result["exits"] != ["00", "00"]
            or lines != ["FCE-SAVED", "FCE-LOADED"]):
        sys.exit(result["log"] + f"Unexpected storage result {lines}, exits {result['exits']}")
    print("PASS AppVar save, exit, relaunch and reload on a temporary ROM")
