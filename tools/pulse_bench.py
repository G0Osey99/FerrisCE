"""Play the same inputs in PULSE on separate CEmu boots and compare the LCD."""
from pathlib import Path
import re
import tempfile

from PIL import Image
import app_bench
import device

OUT = app_bench.OUT
SOLUTION = ("2nd", "right", "down", "2nd", "right", "down", "2nd")


def check_score(program, log, root):
    index = re.search(r"^\[headless\] asm +([0-9]+) PULSE ", log, re.M)
    if not index:
        raise SystemExit("PULSE missing from launcher")
    select = "tap down; wait 120; " * int(index[1])
    keys = "".join(f"tap {k}; wait 180; " for k in SOLUTION)
    keys += (f"tap enter; wait 1800; {select}tap enter; wait 1500; "
             f"shot {root}/reload.png; tap enter")
    result = device.run(program, "PULSE", keys=keys)
    if result["code"] or not result["launcher"] or result["exits"] != ["00", "00"]:
        raise SystemExit(result["log"] + "PULSE relaunch failed")

    def best(state):
        with Image.open(root / f"{state}.png") as im:
            return im.convert("RGB").crop((275, 125, 300, 133)).tobytes()

    if best("start") == best("win") or best("reload") != best("win"):
        raise SystemExit("PULSE did not restore the winning score")


def play(program, prefix, timed):
    pc = device.symbol(program.with_suffix(".map").read_text(), "draw_board")
    if not pc:
        raise SystemExit("Missing PULSE draw_board")
    with tempfile.TemporaryDirectory() as tmp:
        # Short paths avoid the 128-byte command limit of the headless runner.
        root = Path(tmp)
        keys = "".join(f"tap {k}; wait 180; " for k in SOLUTION)
        keys += f"shot {root}/win.png; tap 2nd; wait 220; shot {root}/next.png; tap enter"
        if not timed:
            keys += "; wait 1800; asmlist"
        result = device.run(program, "PULSE", screen=root / "start.png",
                            keys=keys, breaks=[pc] if timed else [])
        (OUT / f"{prefix}.log").write_text(result["log"])
        problems = device.check(result, quiet=True)
        if problems or not result["launcher"]:
            raise SystemExit(f"{prefix}: {problems or 'launcher not restored'}")
        if not timed:
            check_score(program, result["log"], root)
        states = {}
        for state in ("start", "win", "next"):
            with Image.open(root / f"{state}.png") as im:
                im.save(OUT / f"{prefix}-{state}.png")
                states[state] = im.convert("RGB").tobytes()
        if len(set(states.values())) != 3:
            raise SystemExit(f"{prefix}: did not reach three distinct states")
    cycles = re.findall(rf"^CYCLES {pc} (\d+)$", result["log"], re.M)
    if timed and len(cycles) != 9:
        raise SystemExit(f"{prefix}: expected nine board draws, saw {cycles}")
    return states, sum(map(int, cycles))


# Cursor paths from the reset position (cell 6) that clear each level in
# the minimum number of pulses: one per seeded cell.
LEVEL_PATHS = (
    SOLUTION,
    ("up", "left", "2nd", "right", "right", "right", "right", "2nd", "down", "down",
     "left", "left", "2nd", "down", "down", "left", "left", "2nd",
     "right", "right", "right", "right", "2nd"),
    ("up", "2nd", "down", "left", "2nd", "right", "right", "right", "right", "2nd",
     "down", "left", "left", "2nd", "down", "2nd", "down", "left", "2nd",
     "right", "right", "2nd"),
)
BOARD = (12, 30, 192, 210)
LEVEL = (275, 89, 300, 97)
MOVES = (275, 107, 300, 115)


def levels(program, prefix):
    """Clear all three levels in one session and return the three win LCDs."""
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        keys = ""
        for n, path in enumerate(LEVEL_PATHS):
            keys += "".join(f"tap {k}; wait 180; " for k in path)
            keys += f"shot {root}/w{n}.png; tap 2nd; wait 220; "
        keys += f"shot {root}/wrap.png; tap enter"
        result = device.run(program, "PULSE", screen=root / "start.png", keys=keys)
        (OUT / f"{prefix}.log").write_text(result["log"])
        problems = device.check(result, quiet=True)
        if problems or not result["launcher"]:
            raise SystemExit(f"{prefix}: {problems or 'launcher not restored'}")
        shots = {}
        for state in ("start", "w0", "w1", "w2", "wrap"):
            with Image.open(root / f"{state}.png") as im:
                im.save(OUT / f"{prefix}-{state}.png")
                shots[state] = im.convert("RGB")
    crop = lambda s, box: shots[s].crop(box).tobytes()
    wins = ("w0", "w1", "w2")
    # Every win shows the same empty board without a cursor.
    if len({crop(s, BOARD) for s in wins}) != 1 or crop("start", BOARD) == crop("w0", BOARD):
        raise SystemExit(f"{prefix}: a level did not end with a dark board")
    if len({crop(s, LEVEL) for s in wins}) != 3 or len({crop(s, MOVES) for s in wins}) != 3:
        raise SystemExit(f"{prefix}: level or move counters did not advance")
    # 2nd after the third win wraps to level 1 with its starting board.
    if crop("wrap", BOARD) != crop("start", BOARD) or crop("wrap", LEVEL) != crop("start", LEVEL):
        raise SystemExit(f"{prefix}: did not wrap back to level 1")
    return {s: shots[s].tobytes() for s in shots}


def check_levels(tmp):
    OUT.mkdir(parents=True, exist_ok=True)
    reference = None
    for lang, program in app_bench.build(tmp, "pulse").items():
        states = levels(program, f"pulse-levels-{lang}")
        reference = reference or states
        for state in reference:
            if states[state] != reference[state]:
                raise SystemExit(f"PULSE levels: {state} LCD differs for {lang}")
        print("pulse levels", lang, "ok", flush=True)


def measure(tmp, timed=True):
    OUT.mkdir(parents=True, exist_ok=True)
    reference = None
    rows = {}
    for lang, program in app_bench.build(tmp, "pulse").items():
        row = rows[lang] = {"bytes": program.stat().st_size, "cycles": []}
        for i in range(3 if timed else 1):
            states, cycles = play(program, f"pulse-{lang}-{i}", timed)
            if reference is None:
                reference = states
            for state in reference:
                if states[state] != reference[state]:
                    raise SystemExit(f"PULSE {state} LCD mismatch for {lang} run {i}")
            if timed:
                row["cycles"].append(cycles)
        print("pulse", lang, row, flush=True)
    return rows


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        measure(Path(tmp), timed=False)
    with tempfile.TemporaryDirectory() as tmp:
        check_levels(Path(tmp))
