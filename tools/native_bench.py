"""Time the same byte array in native Rust, C and the v0.3 bridge."""
from bench import ROOT, runner
import json, os, re, statistics, subprocess as sp, sys, tempfile
from pathlib import Path

def samples(exe, unit, name, symbols):
    folder = ROOT / "build" / unit
    link = (folder / f"bin/{name}.map").read_text()
    pcs = {fn: re.search(rf"0x00(\w{{6}})\s+_{fn}$", link, re.M)[1].upper()
           for fn in [*symbols, "ce_finish"]}
    # Only time non-nested functions. ce_finish confirms the status byte.
    breaks = "".join(f"break {pc}; " for pc in pcs.values())
    results = {fn: [] for fn in symbols}
    for i in range(3):
        log = sp.check_output([sys.executable,"tios.py",breaks,"test",name,
                               "demo" if unit == "rust" else "app",unit],
                              env=dict(os.environ,FERRISCE_CEMU=exe),text=True)
        (folder/f"compare-{i}.log").write_text(log)
        for fn, pc in pcs.items():
            stacks = re.findall(rf"break 3 at {pc}: .*?stack: (.*)", log)
            if fn == "ce_finish":
                if len(stacks)!=1 or stacks[0].split()[3]!="00":
                    sys.exit("Program self-check failed")
                continue
            cycles = re.findall(rf"^CYCLES {pc} (\d+)$",log,re.M)
            if len(cycles)!=(2 if fn=="native_sum" else 1):
                sys.exit(f"Unexpected trace for {fn}")
            # First Rust call uses exactly the C input. The second tests a stack array.
            results[fn].append(int(cycles[0]))
        if unit=="native":
            args = [re.search(rf"break 3 at {pcs[f]}: .*?stack: (.*)",log)[1].split()[3:9]
                    for f in symbols]
            if args[0]!=args[1] or args[0][3:]!=["20","00","00"]:
                sys.exit("C and Rust arguments differ")
    return results

if __name__ == "__main__":
    if not os.environ.get("FERRISCE_ROM"):
        sys.exit("FERRISCE_ROM required")
    sp.run(["./build.sh","build"],check=True)
    sp.run(["compiler/native.sh"],check=True)
    with tempfile.TemporaryDirectory() as tmp:
        exe = runner(Path(tmp))
        report = samples(exe,"native","FERRIS",["native_sum","c_sum"])
        report.update(samples(exe,"rust","RUSTCRC",["buffer_sum"]))
    for fn, values in report.items():
        print(fn, values, "median",statistics.median(values))
    Path("build/native/bench.json").write_text(json.dumps(report,indent=2)+"\n")
