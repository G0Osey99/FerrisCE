#!/bin/bash
# Build the project's crate root directly for ADL. Cargo handles host tests only.
set -eu
sdk="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="$sdk/.tools/CEdev/bin:$sdk/.tools/CEdev/binutils/bin:$PATH"
name=$(cat CE.name)
[[ "$name" =~ ^[A-Z][A-Z0-9]{0,7}$ ]] || exit 1
mkdir -p build/adl/src
if [[ ! -e build/CEdev ]]; then ln -s "$sdk/.tools/CEdev" build/CEdev; fi
flags=(--target ez80-none-elf --crate-type lib --edition=2021 -Cpanic=abort -Copt-level=z -Cllvm-args=-z80-gas-style -Ccodegen-units=1)
"$sdk/compiler/rustc-ce" "${flags[@]}" --crate-name ferrisce -Zalways-encode-mir --emit=metadata \
    "$sdk/ferrisce/src/lib.rs" -o build/adl/libferrisce.rmeta
entry=src/lib.rs
if [[ "$PWD" == "$sdk" ]]; then entry=kernel.rs; fi
"$sdk/compiler/codegen.sh" build/adl app --crate-name calculator --extern ferrisce=build/adl/libferrisce.rmeta "$entry"
cp "$sdk/main.c" build/adl/src/
cp "$sdk/ce.mk" build/ce.mk
make -C build/adl -B -f ../ce.mk NAME="$name"
