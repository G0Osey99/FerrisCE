"""The permanent FerrisCE benchmark suite: matched Rust and C programs.

Each case in benchmarks/ has a Rust crate and a C file with the same
algorithm. Both time `workload` (entry to return) in the instrumented CEmu,
show its checksum, and must match the value the Rust code computes on the
host. Run through `cargo ce bench` (tools/native_bench.py), which builds
the instrumented runner, or directly with FERRISCE_CEMU pointing at it.
"""
import os
import re
import shutil
import statistics
import subprocess as sp
from pathlib import Path

from PIL import Image
import app_bench
import device

ROOT = Path(__file__).resolve().parents[1]
SUITE = ROOT / "benchmarks"
# physics-tios is physics built with the TI-OS float routines that CEdev C
# uses ([package.metadata.ferrisce] float = "ti-os"), for a like-for-like
# comparison; plain physics uses FerrisCE's IEEE f32.
CASES = ("sort", "strings", "fixed", "physics", "physics-tios", "graphics")
# Rust / C cycle ratios measured when each case was added, plus about 5%.
# They guard against regressions; lower them as the compiler improves.
BUDGET = {"sort": 1.17, "strings": 0.96, "fixed": 1.03, "physics": 1.00, "physics-tios": 0.87,
          "graphics": 1.05}


def build(tmp, case):
    source = case.removesuffix("-tios")
    rust_dir = SUITE / source
    name = (rust_dir / "CE.name").read_text().strip()
    sp.run(["cargo", "ce", "build"], cwd=rust_dir, check=True,
           env=dict(os.environ, FERRISCE_FAST_F32="1" if case.endswith("-tios") else "0"))
    folder = tmp / f"suite-{case}"
    c = folder / "c"
    (c / "src").mkdir(parents=True)
    (folder / "CEdev").symlink_to(app_bench.CEDEV)
    shutil.copyfile(ROOT / "ce.mk", folder / "ce.mk")
    shutil.copyfile(SUITE / "common.h", c / "common.h")
    shutil.copyfile(rust_dir / f"{source}.c", c / "src/main.c")
    path = f"{app_bench.CEDEV}/bin:{app_bench.CEDEV}/binutils/bin:{os.environ['PATH']}"
    sp.run(["make", "-f", "../ce.mk", f"NAME={name}"], cwd=c, check=True, env=dict(os.environ, PATH=path),
           stdout=sp.DEVNULL)
    return name, {"rust": rust_dir / f"target/ez80-none-elf/release/ce/{name}.8xp", "c": c / f"bin/{name}.8xp"}


def measure(tmp, runs=3):
    out = app_bench.OUT
    out.mkdir(parents=True, exist_ok=True)
    report = {}
    for case in CASES:
        name, programs = build(tmp, case)
        rows = report[case] = {}
        reference = None
        for lang, program in programs.items():
            link = program.with_suffix(".map").read_text()
            pc = device.symbol(link, "workload")
            if not pc:
                raise SystemExit(f"{case}-{lang}: no workload symbol")
            row = rows[lang] = {"bytes": program.stat().st_size,
                                "kernel_bytes": app_bench.function_size(program, "workload"),
                                "cycles": []}
            for i in range(runs):
                screen = out / f"suite-{case}-{lang}-{i}.png"
                r = device.run(program, name, breaks=[pc], screen=screen, settle_ms=6000)
                (out / f"suite-{case}-{lang}-{i}.log").write_text(r["log"])
                problems = device.check(r, quiet=True)
                if problems or not r["launcher"]:
                    raise SystemExit(f"{case}-{lang}: {problems or 'launcher not restored'}")
                hits = re.findall(rf"^CYCLES {pc} (\d+)$", r["log"], re.M)
                if len(hits) != 1:
                    raise SystemExit(f"{case}-{lang}: expected one workload call, saw {hits}")
                row["cycles"].append(int(hits[0]))
                with Image.open(screen) as image:
                    text = image.convert("RGB").crop((0, 32, 320, 82)).tobytes()
                if reference is None:
                    reference = text
                elif text != reference:
                    raise SystemExit(f"{case}-{lang}: checksum screen differs from the Rust run")
            print(f"suite {case} {lang}", row, flush=True)
    return report


def ratio(rows):
    return statistics.median(rows["rust"]["cycles"]) / statistics.median(rows["c"]["cycles"])


def regressions(report):
    for case in CASES:
        if ratio(report[case]) > BUDGET[case]:
            yield f"{case} took {ratio(report[case]):.2f}x C cycles (budget {BUDGET[case]}x)"


def table(report):
    lines = ["| Benchmark | Rust cycles | C cycles | Rust / C | Rust workload | C workload | Rust .8xp | C .8xp |",
             "| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |"]
    for case in CASES:
        r, c = report[case]["rust"], report[case]["c"]
        lines.append(f"| {case} | {statistics.median(r['cycles']):,} | {statistics.median(c['cycles']):,} | "
                     f"{ratio(report[case]):.2f}x | {r['kernel_bytes']:,} B | {c['kernel_bytes']:,} B | "
                     f"{r['bytes']:,} B | {c['bytes']:,} B |")
    return "\n".join(lines)


if __name__ == "__main__":
    import sys
    import tempfile
    from bench import runner
    with tempfile.TemporaryDirectory() as tmp:
        os.environ["FERRISCE_CEMU"] = runner(Path(tmp))
        report = measure(Path(tmp), runs=int(sys.argv[1]) if len(sys.argv) > 1 else 3)
    print(table(report))
    failures = list(regressions(report))
    if failures:
        sys.exit("Benchmark regressions: " + ", ".join(failures))
