#!/bin/bash
# All inputs already use the same eZ80 data layout and calling convention.
set -eu
sdk="$(cd "$(dirname "$0")/.." && pwd)"
out=$1
unit=$2
shift 2
core="$sdk/.tools/sysroot/lib/rustlib/ez80-none-elf/lib/core.bc"
[[ -s "$core" ]] || { echo 'Missing eZ80 core bitcode. Run compiler/core.sh in the SDK.' >&2; exit 1; }
"$sdk/compiler/rustc-ce" --target ez80-none-elf --crate-type lib --edition=2021 \
    -Cpanic=abort -Copt-level=z -Ccodegen-units=1 \
    --emit=llvm-ir="$out/$unit.ll",llvm-bc="$out/$unit.bc" "$@"
ez80-link --only-needed --internalize "$out/$unit.bc" "$core" -o "$out/linked.bc"
ez80-clang -Oz -fno-addrsig -mllvm -z80-gas-style -S "$out/linked.bc" -o "$out/src/$unit.s"
