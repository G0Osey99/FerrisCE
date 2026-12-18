"""Build matched CEdev and native Rust applications and check them on TI-OS."""
import os
import re
import runpy
import shutil
import statistics
import subprocess as sp
from pathlib import Path

from PIL import Image
import device
import size

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "build/native"
FIXTURES = ROOT / "tools/fixtures"
CEDEV = ROOT / ".tools/CEdev"


def function_size(program, name):
    sections = size.parse(program.with_suffix(".map").read_text())
    matches = [n for section, symbol, n in sections if section == ".text" and symbol == "_" + name]
    if len(matches) != 1:
        raise SystemExit(f"Expected one section for {name}, saw {matches}")
    return matches[0]


IMAGES = ("route", "contrast")


def build(tmp, case):
    # Use the actual starter project, including its release profile.
    folder = tmp / case
    folder.mkdir()
    if case in (*IMAGES, "pulse"):
        rust = ROOT / "examples" / case
        name = case.upper()
        reference = FIXTURES / ("pulse.c" if case == "pulse" else "images.c")
    else:
        name = "SAMPLE"
        reference = FIXTURES / "reference.c"
        sp.run(["cargo", "ce", "new", name], cwd=folder, check=True)
        rust = folder / name
        if case != "format":
            shutil.copyfile(FIXTURES / f"{case}.rs", rust / "src/main.rs")
    sp.run(["cargo", "ce", "build"], cwd=rust, check=True)
    (folder / "CEdev").symlink_to(CEDEV)
    shutil.copyfile(ROOT / "ce.mk", folder / "ce.mk")
    c = folder / "c"
    (c / "src").mkdir(parents=True)
    if case == "pulse":
        source = runpy.run_path(str(rust / "art.py"))["source"]
        if (rust / "src/art.rs").read_text() != source():
            raise SystemExit("Stale PULSE art. Run python3 examples/pulse/art.py")
        (c / "src/art.h").write_text(source(c=True))
    (c / "src/main.c").write_text(f"#define {case.upper()}\n" + reference.read_text())
    path = f"{CEDEV}/bin:{CEDEV}/binutils/bin:{os.environ['PATH']}"
    sp.run(["make", "-f", "../ce.mk", f"NAME={name}"], cwd=c, check=True, env=dict(os.environ, PATH=path))
    return {"rust": rust / f"target/ez80-none-elf/release/ce/{name}.8xp", "c": c / f"bin/{name}.8xp"}


def measure(tmp, cases=("plain", "format", "crc", *IMAGES)):
    report = {}
    for case in cases:
        rows = report[case] = {}
        screens = {}
        for lang, program in build(tmp, case).items():
            prefix = f"{case}-{lang}"
            parts = list(program.parent.glob(program.name + ".*.8xv"))
            row = rows[lang] = {"bytes": sum(p.stat().st_size for p in [program, *parts])}
            pc = None
            if case == "crc" or case in IMAGES:
                symbol = "crc_step" if case == "crc" else "workload"
                row["kernel_bytes"] = function_size(program, symbol)
                pc = device.symbol(program.with_suffix(".map").read_text(), symbol)
                if not pc:
                    raise SystemExit(f"Missing {symbol} breakpoint")
                row["cycles"] = []
            for i in range(3 if pc else 1):
                screen = OUT / f"{prefix}-{i}.png"
                screen.unlink(missing_ok=True)
                r = device.run(program, program.stem, breaks=[pc] if pc else [], screen=screen)
                (OUT / f"{prefix}-{i}.log").write_text(r["log"])
                errors = device.check(r, quiet=True)
                if errors or not r["launcher"]:
                    raise SystemExit(f"{prefix}: {errors or 'launcher not verified'}")
                # Only compare the output rows. The status bar and old launcher
                # pixels elsewhere on the LCD can differ with refresh timing.
                with Image.open(screen) as image:
                    region = (16, 32, 304, 224) if case in IMAGES else (0, 32, 320, 82)
                    pixels = image.convert("RGB").crop(region).tobytes()
                    if len(set(pixels)) < 2:
                        raise SystemExit(f"Blank output in {screen}")
                if pixels != screens.setdefault("output", pixels):
                    raise SystemExit(f"Output mismatch in {screen}")
                if pc:
                    hits = re.findall(rf"^CYCLES {pc} (\d+)$", r["log"], re.M)
                    expected = 9 if case == "crc" else 1
                    if len(hits) != expected:
                        raise SystemExit(f"{prefix}: expected {expected} {symbol} calls, saw {hits}")
                    row["cycles"].append(sum(map(int, hits)))
            print(prefix, row, flush=True)
    return report


def regressions(report):
    crc = report["crc"]
    for name, rust, c, ratio in [
        ("slice cycles", report["native_sum"], report["c_sum"], 1.01),
        ("CRC cycles", crc["rust"]["cycles"], crc["c"]["cycles"], 1.05),
    ]:
        if statistics.median(rust) > statistics.median(c) * ratio:
            yield f"{name} exceeded {ratio}x C"
    if report["plain"]["rust"]["bytes"] > 400:
        yield "static greeting exceeded 400 bytes"
    if report["kernel_bytes"]["native_sum"] > report["kernel_bytes"]["c_sum"]:
        yield "slice routine larger than C"
    if crc["rust"]["kernel_bytes"] > crc["c"]["kernel_bytes"]:
        yield "CRC routine larger than C"
