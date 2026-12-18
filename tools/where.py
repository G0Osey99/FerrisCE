"""Name the function at a trap address: python3 tools/where.py NAME.map ADDRESS."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import device

if len(sys.argv) != 3:
    sys.exit(__doc__)
address = sys.argv[2].lower().removeprefix("0x")
print(device.symbolize(Path(sys.argv[1]).read_text(), address))
