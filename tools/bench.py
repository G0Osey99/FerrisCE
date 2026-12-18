"""Run the Rust and C builds through the same instrumented CEmu core."""
import json
import os
from pathlib import Path
import re
import shlex
import statistics
import subprocess as sp
import sys
import tempfile

KERNELS = {"crc_step": 9, "mix16": 2, "mix32": 2}
ROOT = Path(__file__).resolve().parents[1]
os.chdir(ROOT)


def runner(tmp):
    headless = Path(os.environ["FERRISCE_CEMU"]).parent
    core = headless.parent / "cemu-core"
    original = (headless / "cemu-headless.c").read_text()
    hook = "void gui_debug_open(int reason, uint32_t data) {"
    if original.count(hook) != 1:
        raise RuntimeError("Expected the TI84-Custom headless runner sources")
    patch = (ROOT / "tools/cycles.inc").read_text()
    source = tmp / "cycles.c"
    source.write_text(original.replace(hook, '#include "../cemu-core/schedule.h"\n' + hook + "\n" + patch))
    flags = shlex.split(sp.check_output(["pkg-config", "--libs", "--cflags", "libusb-1.0"], text=True))
    exe = tmp / "cemu-cycles"
    sp.run(["cc", "-std=gnu11", "-O2", "-DDEBUG_SUPPORT", "-I", headless,
            source, core / "libcemucore.a", "-lz", *flags, "-o", exe], check=True)
    return str(exe)


def measure(exe, unit):
    folder = Path("build") / unit
    link = (folder / "bin/RUSTCRC.map").read_text()
    symbols = sp.check_output([".tools/CEdev/binutils/bin/z80-none-elf-nm", "-S",
                               folder / "obj/src/kernel.s.o", folder / "obj/RUSTCRC.o"], text=True)
    addresses = {}
    results = {}
    # Both sum functions are present in both binaries. Time the Rust
    # byte loop in one run and the C bulk operation in the other.
    kernels = dict(KERNELS)
    kernels["buffer_sum" if unit == "rust" else "ce_sum"] = 1
    for name in kernels:
        addr = int(re.search(rf"0x(\w+)\s+_{name}$", link, re.M)[1], 16)
        addresses[f"{addr:06X}"] = name
        size = int(re.search(rf"(\w+) T _{name}$", symbols, re.M)[1], 16)
        results[name] = {"bytes": size, "cycles": []}
    breaks = "".join(f"break {pc}; " for pc in addresses)
    for index in range(3):
        log = sp.check_output([sys.executable, "tios.py", breaks, "test", "RUSTCRC", "demo", unit],
                              env=dict(os.environ, FERRISCE_CEMU=exe), text=True)
        (folder / f"cycles-{index}.log").write_text(log)
        sample = {name: [] for name in kernels}
        for pc, cycles in re.findall(r"^CYCLES (\w+) (\d+)$", log, re.M):
            sample[addresses[pc]].append(int(cycles))
        for name, values in sample.items():
            if len(values) != kernels[name] or min(values) <= 0:
                raise RuntimeError(f"Invalid trace for {name}: {values}")
            results[name]["cycles"].append(values)
    return results


if __name__ == "__main__":
    if not os.environ.get("FERRISCE_ROM"):
        sys.exit("Set FERRISCE_ROM to the calculator dump")
    sp.run(["./build.sh", "bench"], check=True)
    with tempfile.TemporaryDirectory() as tmp:
        exe = runner(Path(tmp))
        report = {unit: measure(exe, unit) for unit in ("rust", "reference")}
    for unit, results in report.items():
        for name, data in results.items():
            totals = list(map(sum, data["cycles"]))
            print(unit, name, data["bytes"], "bytes,", totals, "cycles per batch, median",
                  statistics.median(totals))
    Path("build/bench.json").write_text(json.dumps(report, indent=2) + "\n")
