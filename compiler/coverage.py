"""Compile every function in the eZ80 core bitcode on its own and report the
ones the CE LLVM backend cannot select or legalize.

    python3 compiler/coverage.py [BITCODE] [--json OUT]

Generic core code only exists once instantiated, so this covers the
non-generic functions compiled into core.bc (the device suite covers the
generic paths). Needs llc, llvm-extract and llvm-nm in .tools/llvm-ce/out/bin
(ninja -C .tools/llvm-ce/out llc llvm-extract llvm-nm).
"""
import argparse
import json
import os
import re
import subprocess as sp
import tempfile
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BIN = ROOT / ".tools/llvm-ce/out/bin"
CORE = ROOT / ".tools/sysroot/lib/rustlib/ez80-none-elf/lib/core.bc"


ESCAPES = {"$LT$": "<", "$GT$": ">", "$u20$": " ", "$RF$": "&", "$C$": ",", "$BP$": "*",
           "$u7b$": "{", "$u7d$": "}", "$u2b$": "+", "$u27$": "'", "$u5b$": "[", "$u5d$": "]",
           "$u3b$": ";", "$u7e$": "~", "$SP$": "@", "..": "::"}


def demangle(name):
    """Readable form of a legacy Rust symbol, without its hash."""
    if not name.startswith("_ZN"):
        return name
    parts, rest = [], name[3:]
    while rest and rest[0].isdigit():
        digits = re.match(r"\d+", rest)[0]
        size = int(digits)
        parts.append(rest[len(digits):len(digits) + size])
        rest = rest[len(digits) + size:]
    if parts and re.fullmatch(r"h[0-9a-f]{16}", parts[-1]):
        parts.pop()
    text = "::".join(p[1:] if p.startswith("_$") else p for p in parts)
    for key, value in ESCAPES.items():
        text = text.replace(key, value)
    return text


def compile_one(bitcode, name, tmp):
    piece = Path(tmp) / (str(abs(hash(name))) + ".bc")
    extract = sp.run([BIN / "llvm-extract", f"--func={name}", bitcode, "-o", piece], capture_output=True, text=True)
    if extract.returncode:
        return name, "extract: " + extract.stderr.strip().splitlines()[0]
    llc = sp.run([BIN / "llc", "-O2", "-z80-gas-style", piece, "-o", os.devnull], capture_output=True, text=True)
    piece.unlink()
    if llc.returncode == 0:
        return name, None
    lines = [l for l in llc.stderr.splitlines() if "ERROR" in l or "error" in l]
    return name, (lines or llc.stderr.splitlines() or ["crash"])[0]


def kind(error):
    """Group errors by the failing generic opcode and types."""
    error = re.sub(r"\(in function: .*\)", "", error)
    error = re.sub(r"%\d+(:\w+)?", "%", error)
    return error.replace("LLVM ERROR: ", "").strip()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("bitcode", nargs="?", default=CORE)
    ap.add_argument("--json")
    ap.add_argument("--minimum", type=int, default=1)
    args = ap.parse_args()
    symbols = sp.check_output([BIN / "llvm-nm", "--defined-only", args.bitcode], text=True)
    # The eZ80 data layout (m:z) prefixes symbols with one underscore.
    names = [line.split()[-1][1:] for line in symbols.splitlines() if line.split()[-2] in "Tt"]
    if len(names) < args.minimum:
        raise SystemExit(f"Expected at least {args.minimum} core functions, got {len(names)}")
    with tempfile.TemporaryDirectory() as tmp, ThreadPoolExecutor(os.cpu_count()) as pool:
        results = dict(pool.map(lambda n: compile_one(args.bitcode, n, tmp), names))
    failed = {n: e for n, e in results.items() if e}
    groups = Counter(kind(e) for e in failed.values())
    print(f"{len(names) - len(failed)} of {len(names)} core functions compile ({100 * (len(names) - len(failed)) / max(len(names), 1):.1f}%)")
    for error, count in groups.most_common():
        print(f"\n{count} x {error}")
        for name, e in sorted(failed.items()):
            if kind(e) == error:
                print("    " + demangle(name))
    if args.json:
        Path(args.json).write_text(json.dumps({"total": len(names), "failed": failed}, indent=2) + "\n")
    raise SystemExit(1 if failed else 0)


if __name__ == "__main__":
    main()
