"""Run a FerrisCE test program in CEmu on a disposable copy of FERRISCE_ROM.

    python3 tools/device.py PROGRAM.8xp NAME [--values HOST_OUTPUT] [--timeout MS]

AppVars named PROGRAM.8xp.N.8xv next to the program are sent with it.

The program prints FERRISCE-TEST/VAL/DONE lines on the CEmu debug console
(see ferrisce::testing). Every test must pass, the run must reach DONE without
a panic, values must match the host's, and the source ROM must be unchanged.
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


def run(program, name, timeout_ms=60000, extra=""):
    """Boot TI-OS, send the program, start it through arTIfiCE and wait for DONE."""
    rom = Path(os.environ["FERRISCE_ROM"])
    before = hashlib.sha256(rom.read_bytes()).hexdigest()
    with tempfile.TemporaryDirectory(prefix="ferrisce-device.") as tmp:
        tmp = Path(tmp)
        shutil.copyfile(rom, tmp / "work.rom")
        shutil.copyfile(program, tmp / f"{name}.8xp")
        files = [f"{name}.8xp"]
        # Large programs come with AppVars (see compiler/ferrisce-ld).
        for part in sorted(Path(program).parent.glob(Path(program).name + ".*.8xv")):
            files.append(part.name)
            shutil.copyfile(part, tmp / part.name)
        script = (f"wait 8000; tap clear; send {' '.join(files)}; runasm {name} 2; "
                  f"until FERRISCE-DONE {timeout_ms}; wait 2500; {extra}shot after.png")
        result = subprocess.run([os.environ["FERRISCE_CEMU"], "-q", "--rom", tmp / "work.rom", "-e", script],
                                cwd=tmp, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                timeout=timeout_ms / 1000 + 120)
        launcher = None
        if (tmp / "after.png").exists():
            from PIL import Image
            with Image.open(tmp / "after.png") as image:
                header = image.convert("RGB").crop((12, 37, 302, 55))
                launcher = hashlib.sha256(header.tobytes()).hexdigest() == LAUNCHER
    if hashlib.sha256(rom.read_bytes()).hexdigest() != before:
        raise SystemExit("Source ROM changed")
    return result.returncode, result.stdout, launcher


def parse(log):
    tests = dict(re.findall(r"^FERRISCE-TEST (\S+) (ok|FAIL line \d+)$", log, re.M))
    values = dict(re.findall(r"^FERRISCE-VAL (\S+) ([0-9a-f]+)$", log, re.M))
    done = re.search(r"^FERRISCE-DONE pass (\d+) fail (\d+)$", log, re.M)
    return tests, values, done


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("program")
    ap.add_argument("name")
    ap.add_argument("--values", help="host output with FERRISCE-VAL lines to compare")
    ap.add_argument("--timeout", type=int, default=60000)
    ap.add_argument("--log", help="write the emulator log here")
    args = ap.parse_args()
    code, log, launcher = run(args.program, args.name, args.timeout)
    if args.log:
        Path(args.log).write_text(log)
    tests, values, done = parse(log)
    problems = []
    for name, status in tests.items():
        print(f"  {name:32} {status}")
        if status != "ok":
            problems.append(f"{name}: {status}")
    if "FERRISCE-PANIC" in log:
        problems.append("program panicked")
    if code == 2 or not done:
        problems.append("did not reach FERRISCE-DONE (crash, hang or timeout)")
    elif int(done[1]) + int(done[2]) != len(tests):
        problems.append("test count mismatch")
    if args.values:
        host = parse(Path(args.values).read_text())[1]
        for key in sorted(set(host) | set(values)):
            if host.get(key) != values.get(key):
                problems.append(f"value {key}: host {host.get(key)} device {values.get(key)}")
        print(f"  {len(values)} differential values compared with the host")
    if launcher is False:
        problems.append("launcher not restored after exit")
    if problems:
        print("FAIL " + args.name)
        for p in problems:
            print("  - " + p)
        sys.exit(1)
    print(f"PASS {args.name}: {len(tests)} tests, launcher {'restored' if launcher else 'not checked'}, ROM unchanged")


if __name__ == "__main__":
    main()
