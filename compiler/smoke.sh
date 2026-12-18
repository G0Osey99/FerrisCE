#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
export PATH="$PWD/.tools/CEdev/bin:$PWD/.tools/CEdev/binutils/bin:$PATH"
mkdir -p build/smoke/src
if [[ ! -e build/CEdev ]]; then ln -s "$PWD/.tools/CEdev" build/CEdev; fi
compiler/rustc-ce --target ez80-none-elf --crate-type lib -Awarnings -Copt-level=z -Cllvm-args=-z80-gas-style --emit=llvm-ir=build/smoke/load.ll,asm=build/smoke/src/load.s compiler/smoke.rs
cp compiler/smoke.c build/smoke/src/main.c
make -C build/smoke -B -f ../../ce.mk NAME=PTRTEST
