"""Shared original 12x12 pixel tiles. Run with no arguments to refresh art.rs."""
from pathlib import Path

PALETTE = ["0B1024","111C36","213251","334869","526C88",
           "FFE378","FF9E3C","FFFDDC","34E9DA","F8FDFF"]
TILES = {
"OFF": """
000000000000
003333333300
032222222230
032222222230
032222222230
032223322230
032223322230
032222222230
032222222230
012222222210
001111111100
000000000000""",
"ON": """
000000000000
005555555500
057777777750
057555555750
057557755750
057577775750
057577775750
057557755750
057555555750
065555555560
006666666600
000000000000""",
"CURSOR": """
888800008888
800000000008
800000000008
800000000008
000000000000
000000000000
000000000000
000000000000
800000000008
800000000008
800000000008
888800008888"""}

def source(c=False):
    def array(name, bits, values):
        data = ", ".join(map(str, values))
        if c:
            return f"static const uint{bits}_t {name}[] = {{{data}}};\n"
        return f"pub static {name}: [u{bits}; {len(values)}] = [{data}];\n"
    palette = []
    for rgb in PALETTE:
        r,g,b = (v >> 3 for v in bytes.fromhex(rgb))
        palette.append((r << 10) | (g << 5) | b)
    result = array("PALETTE", 16, palette)
    for name, text in TILES.items():
        rows = text.split()
        assert len(rows) == 12 and all(len(row) == 12 for row in rows)
        result += array(name, 8, [12, 12] + list(map(int, "".join(rows))))
    return result

if __name__ == "__main__":
    Path(__file__).with_name("src").joinpath("art.rs").write_text(source())
