#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
export PATH="$PWD/.tools/CEdev/bin:$PWD/.tools/CEdev/binutils/bin:$PATH"
unit=${1:-native}
case "$unit" in
    native) name=FERRIS ;;
    coretest) name=CORETEST ;;
    flight) name=FLIGHT ;;
    *) exit 2 ;;
esac
mkdir -p "build/$unit/src"
if [[ ! -e build/CEdev ]]; then ln -s "$PWD/.tools/CEdev" build/CEdev; fi
compiler/codegen.sh "build/$unit" native --crate-name "$unit" "examples/$unit/lib.rs"
cp examples/$unit/main.c build/$unit/src/
make -C build/$unit -B -f ../../ce.mk NAME="$name"
