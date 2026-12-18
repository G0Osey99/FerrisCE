#!/usr/bin/env python3
"""Where a FerrisCE program's bytes go: sizes by kind and crate, then the
largest functions and data, from the linker map. cargo ce size runs this on
the program it just built; tools/size.py PROGRAM.map works on any map."""
import re
import sys
from collections import defaultdict
from pathlib import Path

# Free user RAM on an empty TI-84 Plus CE, rounded down (cargo-ce RAM_BUDGET).
RAM_BUDGET = 150_000
KINDS = {".text": "code", ".rodata": "read-only data", ".data": "data", ".bss": "zeroed data (not in the file)"}


def demangle(symbol):
    """Rust legacy (_ZN...E) names to a::b::c, without the hash."""
    s = symbol.lstrip("_")
    if not s.startswith("ZN"):
        return symbol.lstrip("_") if symbol.startswith("___") else symbol
    s, parts = s[2:], []
    while s and s[0].isdigit():
        n = int(re.match(r"\d+", s).group())
        s = s[len(str(n)):]
        parts.append(s[:n])
        s = s[n:]
    if parts and re.fullmatch(r"h[0-9a-f]{16}", parts[-1]):
        parts.pop()
    text = "::".join(parts).lstrip("_")
    for code, char in {"$LT$": "<", "$GT$": ">", "$RF$": "&", "$BP$": "*", "$C$": ",", "$u20$": " ",
                       "$u27$": "'", "$u5b$": "[", "$u5d$": "]", "$u7b$": "{", "$u7d$": "}", "$u7e$": "~",
                       "$LP$": "(", "$RP$": ")", "..": "::"}.items():
        text = text.replace(code, char)
    return text


def crate_of(name, section):
    if name.startswith("ferrisce_") or name.startswith("_ferrisce_"):
        return "FerrisCE runtime"
    if section in KINDS:  # an unsplit input section: CEdev's C runtime
        return "CEdev runtime"
    crate = re.search(r"([A-Za-z_][A-Za-z0-9_]*)::", name)  # also inside <impl ...>
    if crate:
        return crate.group(1)
    return "C and assembly"


def parse(map_text):
    """(output section, symbol, size) for every input section in the map."""
    items, out = [], None
    lines = map_text.splitlines()
    i = 0
    while i < len(lines):
        line = lines[i]
        m = re.match(r"^(\.[\w.]+)", line)
        if m:
            out = m.group(1)
        m = re.match(r"^ (\.[^\s*]+)\s*(?:0x[0-9a-f]+\s+0x([0-9a-f]+)\s+(\S+))?$", line)
        if m and out in KINDS:
            section, size = m.group(1), m.group(2)
            if size is None and i + 1 < len(lines):
                m2 = re.match(r"^\s+0x[0-9a-f]+\s+0x([0-9a-f]+)\s+(\S+)", lines[i + 1])
                if m2:
                    size = m2.group(1)
                    i += 1
            if size and int(size, 16):
                symbol = section[len(out) + 1:] if section.startswith(out + ".") else section
                items.append((out, symbol, int(size, 16)))
        i += 1
    return items


def main(argv):
    if not argv:
        sys.exit("usage: size.py PROGRAM.map [COUNT]")
    path, count = Path(argv[0]), int(argv[1]) if len(argv) > 1 else 25
    items = parse(path.read_text())
    named = [(out, "(CEdev runtime)" if sym in KINDS else demangle(sym), size) for out, sym, size in items]
    by_kind, by_crate = defaultdict(int), defaultdict(int)
    for out, name, size in named:
        by_kind[out] += size
        if out != ".bss":
            by_crate["CEdev runtime" if name == "(CEdev runtime)" else crate_of(name, "")] += size
    image = sum(size for kind, size in by_kind.items() if kind != ".bss")
    print(f"{path.stem}: {image} bytes loaded into RAM (budget about {RAM_BUDGET})")
    for kind, label in KINDS.items():
        if by_kind[kind]:
            print(f"  {by_kind[kind]:>7}  {label}")
    print("\nBy crate:")
    for crate, size in sorted(by_crate.items(), key=lambda kv: -kv[1]):
        print(f"  {size:>7}  {crate}")
    print(f"\nLargest {count}:")
    for out, name, size in sorted(named, key=lambda t: -t[2])[:count]:
        print(f"  {size:>7}  {KINDS[out].split()[0]:<9} {name}")
    if image > RAM_BUDGET:
        print(f"\nwarning: over the RAM budget by {image - RAM_BUDGET} bytes; the program will not start.")


if __name__ == "__main__":
    main(sys.argv[1:])
