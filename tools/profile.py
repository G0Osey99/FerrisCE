"""Instruction-level cycle profile of one function in instrumented CEmu.

    python3 tools/profile.py PROGRAM.8xp NAME [FUNCTION] [TOP]

Runs PROGRAM on a disposable ROM copy and, from FUNCTION's first call
(default `workload`) to its return, charges the cycles of every executed
instruction to its address. Calls into TI-OS ROM count against the calling
instruction. Prints cycles by function, then the hottest instructions with
their disassembly. Needs FERRISCE_ROM and FERRISCE_CEMU (source env.sh).
"""
import bisect
import collections
import os
import re
import shlex
import subprocess as sp
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import device  # noqa: E402

OBJDUMP = ROOT / ".tools/CEdev/binutils/bin/z80-none-elf-objdump"
LOAD = 0xD1A87F


def runner(tmp):
    headless = Path(os.environ["FERRISCE_CEMU"]).parent
    core = headless.parent / "cemu-core"
    original = (headless / "cemu-headless.c").read_text()
    hook = "void gui_debug_open(int reason, uint32_t data) {"
    source = tmp / "profile.c"
    source.write_text(original.replace(hook, '#include <stdlib.h>\n#include "../cemu-core/schedule.h"\n' + hook + "\n"
                                       + (ROOT / "tools/profile.inc").read_text()))
    flags = shlex.split(sp.check_output(["pkg-config", "--libs", "--cflags", "libusb-1.0"], text=True))
    exe = tmp / "cemu-profile"
    sp.run(["cc", "-std=gnu11", "-O2", "-DDEBUG_SUPPORT", "-I", headless,
            source, core / "libcemucore.a", "-lz", *flags, "-o", exe], check=True)
    return str(exe)


def image(program):
    data = Path(program).read_bytes()
    start = data.index(b"\xef\x7b", 70)
    return data[start:-2]


def functions(map_text):
    """(start, end, name) for every input section of code in the map."""
    spans = []
    for m in re.finditer(r"^ \.text\.?(\S*)\s*\n?\s+0x00([0-9a-f]{6})\s+0x([0-9a-f]+)\s+(\S+)", map_text, re.M):
        name, addr, size, obj = m[1], int(m[2], 16), int(m[3], 16), m[4]
        if size:
            spans.append((addr, addr + size, device.demangle(name) if name else Path(obj).name))
    syms = sorted((int(a, 16), n) for a, n in re.findall(r"^\s+0x00([0-9a-f]{6})\s+(_\w+)$", map_text, re.M))
    return sorted(spans), syms


def owner(pc, spans, syms):
    for lo, hi, name in spans:
        if lo <= pc < hi:
            if "." in name and name.endswith(".o"):
                break
            return name
    best = None
    for addr, name in syms:
        if addr <= pc:
            best = name
    return best or "?"


def disassemble(program, starts):
    """Disassemble from each function start so the sweep stays aligned."""
    body = image(program)
    lines = {}
    with tempfile.NamedTemporaryFile(suffix=".bin") as f:
        f.write(body)
        f.flush()
        for lo, hi in starts:
            out = sp.check_output([OBJDUMP, "-D", "-b", "binary", "-m", "ez80-adl", f"--adjust-vma={LOAD:#x}",
                                   f"--start-address={lo:#x}", f"--stop-address={hi:#x}", f.name], text=True)
            for m in re.finditer(r"^\s*([0-9a-f]+):\t([0-9a-f ]+)\t(.*)$", out, re.M):
                lines[int(m[1], 16)] = re.sub(r"\s+", " ", m[3].strip())
    return lines


def profile(program, name, function="workload", settle_ms=8000):
    program = Path(program)
    map_text = program.with_suffix(".map").read_text()
    entry = device.symbol(map_text, function)
    exit_pc = device.symbol(map_text, "ferrisce_exit") or ""
    size = len(image(program))
    with tempfile.TemporaryDirectory() as tmp:
        os.environ["FERRISCE_CEMU"], cemu = runner(Path(tmp)), os.environ["FERRISCE_CEMU"]
        os.environ.update(PROF_ENTRY=entry, PROF_LO=f"{LOAD:06X}", PROF_HI=f"{LOAD + size:06X}", PROF_EXIT=exit_pc)
        try:
            r = device.run(program, name, breaks=[entry], settle_ms=settle_ms)
        finally:
            os.environ["FERRISCE_CEMU"] = cemu
    rows = [(int(pc, 16), int(n), int(c)) for pc, n, c in re.findall(r"^PROF (\w+) (\d+) (\d+)$", r["log"], re.M)]
    if not rows:
        raise SystemExit("no profile: " + r["log"][-2000:])
    return rows, map_text


def by_instruction(rows, asm):
    """Merge rows into instructions. CEmu's execution breakpoints fire for each
    byte an instruction fetches, so its cycles are spread over its addresses;
    the count is that of its first byte."""
    starts = sorted(asm)
    merged = {}
    for pc, n, c in rows:
        i = bisect.bisect_right(starts, pc) - 1
        start = starts[i] if i >= 0 and pc - starts[i] < 6 else pc
        count, cycles = merged.get(start, (0, 0))
        merged[start] = (n if pc == start else count, cycles + c)
    return [(pc, n, c) for pc, (n, c) in merged.items()]


def listing(program, rows, map_text, function):
    """Annotated disassembly of one function: cycles and count per instruction."""
    spans, syms = functions(map_text)
    names = {function, device.demangle(function)}
    span = next((lo, hi) for lo, hi, name in spans if name in names or name.endswith("::" + function))
    asm = disassemble(program, [span])
    data = {pc: (n, c) for pc, n, c in by_instruction([r for r in rows if span[0] <= r[0] < span[1]], asm)}
    for pc in sorted(asm):
        n, c = data.get(pc, (0, 0))
        print(f"{pc:06X} {c:>10,} x{n:<7} {asm[pc]}")


def report(program, rows, map_text, top=40):
    spans, syms = functions(map_text)
    total = sum(c for _, _, c in rows)
    by_fn = collections.Counter()
    for pc, _, c in rows:
        by_fn[owner(pc, spans, syms)] += c
    print(f"{total:,} cycles")
    for fn, c in by_fn.most_common(15):
        print(f"{c:>12,} {100 * c / total:5.1f}%  {fn}")
    hot = {pc for pc, _, _ in rows}
    starts = [(lo, hi) for lo, hi, _ in spans if any(lo <= pc < hi for pc in hot)]
    starts += [(a, b) for (a, _), (b, _) in zip(syms, syms[1:]) if any(a <= pc < b for pc in hot)
               and not any(lo <= a < hi for lo, hi in starts)]
    asm = disassemble(program, starts)
    print()
    for pc, n, c in sorted(by_instruction(rows, asm), key=lambda r: -r[2])[:top]:
        print(f"{pc:06X} {c:>11,} {100 * c / total:5.1f}% x{n:<8} {asm.get(pc, '?'):<28} {owner(pc, spans, syms)}")


if __name__ == "__main__":
    program, name = sys.argv[1], sys.argv[2]
    function = sys.argv[3] if len(sys.argv) > 3 else "workload"
    top = int(sys.argv[4]) if len(sys.argv) > 4 else 40
    rows, map_text = profile(program, name, function)
    report(program, rows, map_text, top)
    if os.environ.get("PROF_LIST"):
        print()
        listing(program, rows, map_text, os.environ["PROF_LIST"])
