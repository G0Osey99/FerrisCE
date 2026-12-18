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
    ("bridge and optimizer unit tests", [sys.executable, "-B", "-m", "unittest", "discover", "-s", "tests"], "."),
    ("device suite on the host", ["cargo", "run", "--release", "-q"], "tests/device", "host-values.txt"),
    ("float suite on the host", ["cargo", "run", "--release", "-q"], "tests/floats", "host-values.txt"),
    ("i128 suite on the host", ["cargo", "run", "--release", "-q"], "tests/wide", "host-values.txt"),
    ("core coverage (per-function compile)", [sys.executable, "compiler/coverage.py", "--minimum", "740"], "."),
    ("compiler smoke (no_core, PTRTEST)", ["bash", "-c", "compiler/smoke.sh && python3 compiler/verify.py smoke"], "."),
    ("device suite in CEmu (DEVTEST)", ["cargo", "ce", "test"], "tests/device"),
    ("float suite in CEmu (DEVFLOAT)", ["cargo", "ce", "test"], "tests/floats"),
    ("i128 suite in CEmu (DEVWIDE)", ["cargo", "ce", "test"], "tests/wide"),
    ("heap and AppVar suite (MEMTEST)", ["cargo", "ce", "test"], "tests/memory"),
    ("AppVar save and relaunch", [sys.executable, "tests/persistence.py"], "."),
    ("maze distance map (ROUTE)", ["cargo", "ce", "test"], "examples/route"),
    ("contrast equalization (CONTRAST)", ["cargo", "ce", "test"], "examples/contrast"),
    ("PULSE Rust/C playthrough", [sys.executable, "tools/pulse_bench.py"], "."),
    ("benchmark suite checksums (host and CEmu)",
     ["bash", "-c", "for c in sort strings fixed physics graphics; do"
      " (cd benchmarks/$c && cargo run --release -q && cargo ce test) || exit 1; done"], "."),
    ("GraphX example (FLIGHT)", ["cargo", "ce", "test"], "examples/flight"),
    ("project scaffolding", [sys.executable, "tests/scaffold.py"], "."),
    ("0.3 bridge with C reference (RUSTCRC)", ["cargo", "ce", "bridge", "test"], "."),
    ("0.3 bridge example (ORBIT)", ["cargo", "ce", "bridge", "test"], "examples/orbit"),
]

if not os.environ.get("FERRISCE_ROM"):
    sys.exit("Set FERRISCE_ROM (source env.sh)")
# Require machine verification on the native fixtures, including helper calls
# generated during legalization. Keep any additional flags from the caller.
if "-verify-machineinstrs" not in os.environ.get("FERRISCE_LLC_FLAGS", "").split():
    os.environ["FERRISCE_LLC_FLAGS"] = (os.environ.get("FERRISCE_LLC_FLAGS", "") + " -verify-machineinstrs").strip()
failed = []
for step in STEPS:
    title, cmd, folder = step[:3]
    start = time.time()
    out = sp.run(cmd, cwd=ROOT / folder, text=True, stdout=sp.PIPE, stderr=sp.STDOUT)
    if len(step) > 3 and step[3]:
        (ROOT / folder / step[3]).write_text(out.stdout)
    status = "ok" if out.returncode == 0 else "FAIL"
    if "compiler/coverage.py" in cmd and out.stdout:
        print("     " + out.stdout.splitlines()[0])
    print(f"{status:4} {title} ({time.time() - start:.0f} s)", flush=True)
    if status == "FAIL":
        failed.append(title)
        print("     " + "\n     ".join(out.stdout.strip().splitlines()[-25:]))
if failed:
    sys.exit(f"{len(failed)} of {len(STEPS)} steps failed")
print(f"PASS: all {len(STEPS)} steps")
