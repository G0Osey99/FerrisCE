"""Check the pinned compiler's native eZ80 target readiness."""
import json
from pathlib import Path
import subprocess as sp
import tempfile

root = Path(__file__).resolve().parents[1]
rustc = root / ".tools/rust/bin/rustc"
clang = root / ".tools/CEdev/bin/ez80-clang"
ir = sp.check_output([clang, "-x", "c", "-", "-S", "-emit-llvm", "-o", "-"], input="", text=True)
layout = next(line.split('"')[1] for line in ir.splitlines() if line.startswith("target datalayout"))
target = {"llvm-target": "ez80", "arch": "ez80", "target-pointer-width": "24",
          "target-c-int-width": "24", "data-layout": layout, "os": "none",
          "panic-strategy": "abort", "target-endian": "little"}
print(sp.check_output([rustc, "-V"], text=True).strip())
print("Built-in eZ80 targets:", [t for t in sp.check_output([rustc, "--print", "target-list"], text=True).split() if "ez80" in t])
with tempfile.TemporaryDirectory() as tmp:
    spec = Path(tmp) / "ez80.json"
    spec.write_text(json.dumps(target))
    check = sp.run([rustc, "--target", spec, "--print", "cfg"], cwd=tmp, capture_output=True, text=True)
    print("Native cfg probe exit:", check.returncode)
    print((check.stderr or check.stdout)[:800])

fork = root / "compiler/rustc-ce"
if (root / ".tools/rustc-ce/target/debug/rustc-main").exists():
    print(sp.check_output([fork, "-vV"], text=True).strip())
    cfg = sp.check_output([fork, "--print", "cfg", "--target", "ez80-none-elf"], text=True)
    for item in ('target_arch="ez80"', 'target_pointer_width="24"'):
        if item not in cfg.splitlines():
            raise RuntimeError("Missing " + item)
        print(item)
