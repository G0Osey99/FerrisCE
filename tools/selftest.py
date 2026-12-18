"""The whole FerrisCE suite: host tests, then every program in CEmu on the
personal ROM (FERRISCE_ROM). Run from the SDK root: cargo ce selftest."""
import os
import subprocess as sp
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
STEPS = [
    ("ferrisce host tests", ["cargo", "test", "--offline", "-q", "-p", "ferrisce"], "."),
    ("bridge unit tests", [sys.executable, "-B", "-m", "unittest", "discover", "-s", "tests"], "."),
    ("device suite on the host", ["cargo", "run", "--release", "-q"], "tests/device", "host-values.txt"),
    ("compiler smoke (no_core, PTRTEST)", ["bash", "-c", "compiler/smoke.sh && python3 compiler/verify.py smoke"], "."),
    ("device suite in CEmu (DEVTEST)", ["cargo", "ce", "test"], "tests/device"),
    ("GraphX example (FLIGHT)", ["cargo", "ce", "test"], "examples/flight"),
    ("project scaffolding", [sys.executable, "tests/scaffold.py"], "."),
    ("0.3 bridge with C reference (RUSTCRC)", ["cargo", "ce", "bridge", "test"], "."),
    ("0.3 bridge example (ORBIT)", ["cargo", "ce", "bridge", "test"], "examples/orbit"),
]

if not os.environ.get("FERRISCE_ROM"):
    sys.exit("Set FERRISCE_ROM (source env.sh)")
failed = []
for step in STEPS:
    title, cmd, folder = step[:3]
    start = time.time()
    out = sp.run(cmd, cwd=ROOT / folder, text=True, stdout=sp.PIPE, stderr=sp.STDOUT)
    if len(step) > 3:
        (ROOT / folder / step[3]).write_text(out.stdout)
    status = "ok" if out.returncode == 0 else "FAIL"
    print(f"{status:4} {title} ({time.time() - start:.0f} s)", flush=True)
    if out.returncode:
        failed.append(title)
        print("     " + "\n     ".join(out.stdout.strip().splitlines()[-25:]))
if failed:
    sys.exit(f"{len(failed)} of {len(STEPS)} steps failed")
print(f"PASS: all {len(STEPS)} steps")
