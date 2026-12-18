"""Run a native FerrisCE program in CEmu on a disposable copy of FERRISCE_ROM.

    python3 tools/device.py PROGRAM.8xp NAME [options]

The program is sent over emulated USB and started through arTIfiCE. The exit
status comes from a breakpoint on ferrisce_exit (see ferrisce::entry!), read
from NAME.map beside the program. AppVars PROGRAM.8xp.N.8xv are sent too.

Programs built on ferrisce::testing print FERRISCE-TEST/VAL/DONE lines on the
debug console; the runner waits for DONE instead of pressing keys, requires
every test to pass and, with --values, every value to match the host's.

Other programs run for --settle ms, get a screenshot, then --keys (by default
one Enter) and must exit with status zero. The source ROM must not change.
"""
import argparse
import hashlib
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

LAUNCHER = "9e14c38179291e5ffe2fdb65c3b7939956d4f452e3996264d409f7ceb9903951"


def symbol(map_text, name):
    found = re.search(rf"0x00(\w{{6}})\s+_{name}$", map_text, re.M)
    return found[1].upper() if found else None


CODES = {"$LT$": "<", "$GT$": ">", "$RF$": "&", "$BP$": "*", "$C$": ",", "$u20$": " ",
         "$u27$": "'", "$u5b$": "[", "$u5d$": "]", "$u7b$": "{", "$u7d$": "}", "$u3b$": ";", "$u7e$": "~"}


def demangle(symbol):
    """Readable form of a linker map symbol (legacy Rust mangling or C)."""
    name = symbol[1:] if symbol.startswith("_") else symbol
    if not name.startswith("_ZN"):
        return name
    parts, i = [], 3
    while i < len(name) and name[i].isdigit():
        j = i
        while name[j].isdigit():
            j += 1
        n = int(name[i:j])
        parts.append(name[j:j + n])
        i = j + n
    if parts and re.fullmatch(r"h[0-9a-f]{16}", parts[-1]):
        parts.pop()
    text = "::".join(p[1:] if p.startswith("_$") else p for p in parts)
    for code, char in CODES.items():
        text = text.replace(code, char)
    return text.replace("..", "::")


def symbolize(map_text, address):
    """Name the function containing a hexadecimal address, as name+0xoffset."""
    pc = int(address, 16)
    # -function-sections gives every function, local ones included, an input
    # section .text.NAME with its address and size.
    for found in re.finditer(r"^ \.text\.(\S+)\s+0x00([0-9a-fA-F]{6})\s+0x([0-9a-fA-F]+)", map_text, re.M):
        start, size = int(found[2], 16), int(found[3], 16)
        if start <= pc < start + size:
            return f"{demangle(found[1])}+0x{pc - start:X}"
    best = None
    for found in re.finditer(r"^\s*0x00([0-9a-fA-F]{6})\s+(_\S+)$", map_text, re.M):
        start = int(found[1], 16)
        if start <= pc and (best is None or start > best[0]):
            best = (start, found[2])
    if best is None:
        return f"0x{pc:06X} (outside the program)"
    return f"{demangle(best[1])}+0x{pc - best[0]:X}"


def run(program, name, timeout_ms=60000, settle_ms=1500, keys="tap enter", screen=None, breaks=()):
    program = Path(program)
    rom = Path(os.environ["FERRISCE_ROM"])
    before = hashlib.sha256(rom.read_bytes()).hexdigest()
    exit_pc = symbol(program.with_suffix(".map").read_text(), "ferrisce_exit")
    parts = sorted(program.parent.glob(program.name + ".*.8xv"))
    testing = any(b"FERRISCE-DONE pass" in p.read_bytes() for p in [program, *parts])
    with tempfile.TemporaryDirectory(prefix="ferrisce-device.") as tmp:
        tmp = Path(tmp)
        shutil.copyfile(rom, tmp / "work.rom")
        files = [f"{name}.8xp"]
        shutil.copyfile(program, tmp / files[0])
        for part in parts:
            files.append(f"{name}.8xp{part.name[len(program.name):]}")
            shutil.copyfile(part, tmp / files[-1])
        script = f"wait 8000; tap clear; send {' '.join(files)}; "
        for pc in [*breaks, exit_pc]:
            if pc:
                script += f"break {pc}; "
        script += f"runasm {name} 2; "
        if testing:
            script += f"until FERRISCE-DONE {timeout_ms}; wait 2500; shot screen.png; "
        else:
            script += f"wait {settle_ms}; shot screen.png; {keys}; wait 1500; "
        script += "shot after.png"
        result = subprocess.run([os.environ["FERRISCE_CEMU"], "-q", "--rom", tmp / "work.rom", "-e", script],
                                cwd=tmp, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                timeout=timeout_ms / 1000 + 120)
        if screen and (tmp / "screen.png").exists():
            shutil.copyfile(tmp / "screen.png", screen)
        launcher = None
        if (tmp / "after.png").exists():
            from PIL import Image
            with Image.open(tmp / "after.png") as image:
                header = image.convert("RGB").crop((12, 37, 302, 55))
                launcher = hashlib.sha256(header.tobytes()).hexdigest() == LAUNCHER
    if hashlib.sha256(rom.read_bytes()).hexdigest() != before:
        raise SystemExit("Source ROM changed")
    exits = [line.split("stack: ")[1].split()[3]
             for line in result.stdout.splitlines()
             if exit_pc and line.startswith(f"[headless] break 3 at {exit_pc}:")]
    return {"code": result.returncode, "log": result.stdout, "launcher": launcher,
            "map": program.with_suffix(".map").read_text(),
            "exits": exits, "testing": testing, "exit_symbol": bool(exit_pc)}


def parse(log):
    tests = dict(re.findall(r"^FERRISCE-TEST (\S+) (ok|FAIL line \d+)$", log, re.M))
    values = dict(re.findall(r"^FERRISCE-VAL (\S+) ([0-9a-f]+)$", log, re.M))
    done = re.search(r"^FERRISCE-DONE pass (\d+) fail (\d+)$", log, re.M)
    return tests, values, done


def check(r, values_file=None, quiet=False):
    """Return a list of problems with a run."""
    problems = []
    log = r["log"]
    if r["testing"]:
        tests, values, done = parse(log)
        for name, status in tests.items():
            if not quiet:
                print(f"  {name:32} {status}")
            if status != "ok":
                problems.append(f"{name}: {status}")
        if r["code"] == 2 or not done:
            problems.append("did not reach FERRISCE-DONE (crash, hang or timeout)")
        elif int(done[1]) + int(done[2]) != len(tests):
            problems.append("test count mismatch")
        if values_file:
            host = parse(Path(values_file).read_text())[1]
            for key in sorted(set(host) | set(values)):
                if host.get(key) != values.get(key):
                    problems.append(f"value {key}: host {host.get(key)} device {values.get(key)}")
            if not quiet:
                print(f"  {len(values)} differential values compared with the host")
    elif r["code"]:
        problems.append(f"emulator exited with {r['code']}")
    if "writing to the stack limit" in log:
        problems.append("TI-OS stack guard hit. Move large locals to the heap or static storage.")
    panic = re.search(r"^FERRISCE-PANIC (.*)$", log, re.M)
    if panic:
        detail = panic[1]
        trap = re.fullmatch(r"trap at ([0-9A-F]{6})", detail)
        if trap and r.get("map"):
            detail += " in " + symbolize(r["map"], trap[1])
        problems.append(f"program panicked: {detail}")
    if not r["exit_symbol"]:
        problems.append("no ferrisce_exit in the map; use ferrisce::entry!")
    elif r["exits"] != ["00"]:
        problems.append(f"expected one zero exit status, saw {r['exits'] or 'none'}")
    if r["launcher"] is False:
        problems.append("launcher not restored after exit")
    return problems


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("program")
    ap.add_argument("name")
    ap.add_argument("--values", help="host output with FERRISCE-VAL lines to compare")
    ap.add_argument("--timeout", type=int, default=60000)
    ap.add_argument("--settle", type=int, default=1500, help="ms before the screenshot")
    ap.add_argument("--keys", default="tap enter", help="CEmu commands after the screenshot")
    ap.add_argument("--screen", help="copy the screenshot here")
    ap.add_argument("--log", help="write the emulator log here")
    ap.add_argument("--allow-fail", action="store_true", help="report problems but exit 0")
    args = ap.parse_args()
    r = run(args.program, args.name, args.timeout, args.settle, args.keys, args.screen)
    if args.log:
        Path(args.log).write_text(r["log"])
    problems = check(r, args.values)
    if problems:
        print(("Problems in " if args.allow_fail else "FAIL ") + args.name)
        for p in problems:
            print("  - " + p)
        sys.exit(0 if args.allow_fail else 1)
    stack = re.search(r"^FERRISCE-STACK (\d+) (\d+)$", r["log"], re.M)
    if stack:
        print(f"  stack high-water {stack[1]} of {stack[2]} bytes")
    what = "all tests passed" if r["testing"] else "zero exit status"
    print(f"PASS {args.name}: {what}, launcher {'restored' if r['launcher'] else 'not checked'}, ROM unchanged")


if __name__ == "__main__":
    main()
