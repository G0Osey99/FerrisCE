#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
compiler/smoke.sh
python3 compiler/verify.py smoke
compiler/native.sh
python3 compiler/verify.py native
compiler/native.sh flight
python3 tios.py '' test FLIGHT app flight >build/flight/cemu.log
grep 'Flight positions' build/flight/cemu.log
cp build/flight/screen.png build/screen.png
