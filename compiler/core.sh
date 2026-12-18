#!/bin/bash
# Build the eZ80 sysroot: core, alloc and compiler_builtins as rlibs whose objects are
# LLVM bitcode (-Clinker-plugin-lto). compiler/ferrisce-ld links them later.
# core.bc is kept for compiler/coverage.py.
set -eu
cd "$(dirname "$0")/.."
dest=.tools/sysroot/lib/rustlib/ez80-none-elf/lib
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
flags=(--edition=2021 --target ez80-none-elf -Cpanic=abort -Copt-level=z -Ccodegen-units=1
       -Clinker-plugin-lto -Cmetadata=ferrisce -Awarnings)
features=(--cfg 'feature="panic_immediate_abort"' --cfg 'feature="optimize_for_size"')
compiler/rustc-ce "${flags[@]}" "${features[@]}" --crate-type rlib --crate-name core \
    .tools/rustc-ce/library/core/src/lib.rs --out-dir "$stage" --emit=link,llvm-bc="$stage/core.bc"
compiler/rustc-ce "${flags[@]}" --crate-type rlib --crate-name compiler_builtins \
    --extern core="$stage/libcore.rlib" compiler/builtins.rs --out-dir "$stage"
compiler/rustc-ce "${flags[@]}" --cfg 'feature="optimize_for_size"' --crate-type rlib --crate-name alloc \
    --extern core="$stage/libcore.rlib" --extern compiler_builtins="$stage/libcompiler_builtins.rlib" \
    .tools/rustc-ce/library/alloc/src/lib.rs --out-dir "$stage"
rm -rf "$dest"
mkdir -p "$dest"
cp "$stage"/*.rlib "$stage/core.bc" "$dest/"
