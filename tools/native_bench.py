"""Time native Rust, C and the 0.3 bridge on the same 32-byte sum.

native_sum (Rust slice iterator) and c_sum (C pointer loop) run inside
DEVTEST (tests/device, sdk.rs) on identical stack arrays; buffer_sum is the
bridge kernel in RUSTCRC. Each program boots three times in an instrumented
CEmu build on the personal ROM.
"""
import json
import os
import re
import statistics
import subprocess as sp
import sys
import tempfile
from pathlib import Path

from bench import ROOT, runner
import device
import app_bench
import pulse_bench
import suite

DEVICE = ROOT / "tests/device"


def native_samples(exe):
    sp.run(["cargo", "ce", "build"], cwd=DEVICE, check=True)
    program = DEVICE / "target/ez80-none-elf/release/ce/DEVTEST.8xp"
    link = program.with_suffix(".map").read_text()
    pcs = {fn: device.symbol(link, fn) for fn in ("native_sum", "c_sum")}
    results = {fn: [] for fn in pcs}
    os.environ["FERRISCE_CEMU"] = exe
    for i in range(3):
        r = device.run(program, "DEVTEST", breaks=pcs.values())
        problems = device.check(r, quiet=True)
        if problems:
            sys.exit("DEVTEST failed: " + "; ".join(problems))
        (ROOT / f"build/native/compare-{i}.log").write_text(r["log"])
        args = []
        for fn, pc in pcs.items():
            cycles = re.findall(rf"^CYCLES {pc} (\d+)$", r["log"], re.M)
            if len(cycles) != 1:
                sys.exit(f"Unexpected trace for {fn}: {cycles}")
            results[fn].append(int(cycles[0]))
            args.append(re.search(rf"break 3 at {pc}: .*?stack: (.*)", r["log"])[1].split()[6:9])
        if args[0] != args[1] or args[0] != ["20", "00", "00"]:
            sys.exit(f"C and Rust lengths differ: {args}")
    results["kernel_bytes"] = {fn: app_bench.function_size(program, fn) for fn in pcs}
    return results


def bridge_samples(exe):
    link = (ROOT / "build/rust/bin/RUSTCRC.map").read_text()
    pc = device.symbol(link, "buffer_sum")
    results = []
    for i in range(3):
        log = sp.check_output([sys.executable, "tios.py", f"break {pc}; ", "test", "RUSTCRC", "demo", "rust"],
                              cwd=ROOT, env=dict(os.environ, FERRISCE_CEMU=exe), text=True)
        (ROOT / f"build/native/bridge-{i}.log").write_text(log)
        cycles = re.findall(rf"^CYCLES {pc} (\d+)$", log, re.M)
        if len(cycles) != 1:
            sys.exit(f"Unexpected bridge trace: {cycles}")
        results.append(int(cycles[0]))
    return {"buffer_sum": results}


if __name__ == "__main__":
    if not os.environ.get("FERRISCE_ROM"):
        sys.exit("FERRISCE_ROM required")
    (ROOT / "build/native").mkdir(parents=True, exist_ok=True)
    sp.run(["./build.sh", "build"], cwd=ROOT, check=True)
    with tempfile.TemporaryDirectory() as tmp:
        exe = runner(Path(tmp))
        report = native_samples(exe)
        report.update(bridge_samples(exe))
        print("Routine bytes", report["kernel_bytes"])
        for fn in ("native_sum", "c_sum", "buffer_sum"):
            print(fn, report[fn], "median", statistics.median(report[fn]), flush=True)
        report.update(app_bench.measure(Path(tmp)))
        report['pulse'] = pulse_bench.measure(Path(tmp))
        report['suite'] = suite.measure(Path(tmp))
    (ROOT / "build/native/bench.json").write_text(json.dumps(report, indent=2) + "\n")
    print(suite.table(report["suite"]))
    failures = list(app_bench.regressions(report)) + list(suite.regressions(report["suite"]))
    if failures:
        sys.exit("Benchmark regressions: " + ", ".join(failures))
