#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
dest=.tools/sysroot/lib/rustlib/ez80-none-elf/lib
mkdir -p "$dest"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
flags=(--edition=2021 --target ez80-none-elf --crate-type lib -Cpanic=abort -Copt-level=z -Ccodegen-units=1 -Zalways-encode-mir -Awarnings)
compiler/rustc-ce "${flags[@]}" --crate-name core .tools/rustc-ce/library/core/src/lib.rs \
    --cfg 'feature="panic_immediate_abort"' --cfg 'feature="optimize_for_size"' \
    --emit=metadata="$stage/libcore.rmeta",llvm-bc="$stage/core.bc"
compiler/rustc-ce "${flags[@]}" --extern core="$stage/libcore.rmeta" --crate-name compiler_builtins compiler/builtins.rs --emit=metadata -o "$stage/libcompiler_builtins.rmeta"
cp "$stage"/* "$dest/"
