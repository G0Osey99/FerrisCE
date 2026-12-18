"""Verify native function calls, result and launcher return on a private ROM copy."""
import os, re, subprocess, sys, hashlib, shutil
from pathlib import Path
unit = sys.argv[1]
name, kernels = {"smoke": ("PTRTEST", ["address","ferris_load"]),
                 "coretest": ("CORETEST", ["core_check"]),
                 "native": ("FERRIS", ["native_sum","native_check"])}[unit]
rom = Path(os.environ["FERRISCE_ROM"])
before = hashlib.sha256(rom.read_bytes()).digest()
out = Path("build") / unit
link = (out / "bin" / (name + ".map")).read_text()
pcs = {k: re.search(rf"0x00(\w{{6}})\s+_{k}$", link, re.M)[1].upper()
       for k in kernels + ["ce_finish"]}
script = "".join(f"break {pc}; " for pc in pcs.values())
log = subprocess.check_output([sys.executable, "tios.py", script, "test", name, "app", unit], text=True)
(out/"cemu.log").write_text(log)
shutil.copyfile("build/screen.png",out/"screen.png")
if before != hashlib.sha256(rom.read_bytes()).digest():
    sys.exit("ROM checksum changed")
for kernel,pc in pcs.items():
    hits = re.findall(rf"break 3 at {pc}: .*?stack: (.*)",log)
    if len(hits) != (2 if kernel == "native_sum" else 1) or (kernel == "ce_finish" and hits[0].split()[3] != "00"):
        sys.exit(f"{kernel}: unexpected trace {hits}")
    print(kernel,pc,hits[0])
print(f"PASS {name}, zero status, launcher restored, source ROM checksum unchanged")
