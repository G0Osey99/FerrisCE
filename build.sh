#!/bin/bash
set -euo pipefail
sdk="$(cd "$(dirname "$0")" && pwd)"
export PATH="$sdk/.tools/rust/bin:$sdk/.tools/CEdev/bin:$sdk/.tools/CEdev/binutils/bin:$PATH"
mode=${1:-test}
name=$(cat CE.name)
[[ "$name" =~ ^[A-Z][A-Z0-9]{0,7}$ ]] || { echo "Invalid CE.name" >&2; exit 1; }
mkdir -p build
# Keep paths with spaces out of CEdev's Make variables.
if [[ ! -e build/CEdev ]]; then ln -s "$sdk/.tools/CEdev" build/CEdev; fi
if [[ "$mode" == test ]]; then
    cargo test --offline --lib
    if [[ "$PWD" == "$sdk" ]]; then
        cargo test --offline -p ferrisce --lib
        python3 -B -m unittest discover -s tests
    fi
fi
cargo rustc --offline --lib --release --message-format=json-render-diagnostics -- --emit=llvm-ir > build/artifacts.jsonl
ez80-clang -Oz -S -emit-llvm "$sdk/reference.c" -o build/reference.ll
units=(rust)
if [[ ( "$mode" == test || "$mode" == bench ) && "$PWD" == "$sdk" ]]; then units+=(reference); fi
python3 "$sdk/bridge.py" "${units[@]}"
cp "$sdk/ce.mk" build/ce.mk
for unit in "${units[@]}"; do
    ez80-clang -Oz -fno-addrsig -mllvm -z80-gas-style -S build/$unit.ll -o build/$unit.s
    mkdir -p build/$unit/src
    cp "$sdk/main.c" build/$unit/src/
    cp build/$unit.s build/$unit/src/kernel.s
    make -C build/$unit -B -f ../ce.mk NAME="$name"
done
if [[ ${#units[@]} == 2 && "$mode" == test ]]; then
    cmp build/{reference,rust}/bin/"$name.8xp" 53 53
    echo "Linked payload identical with all three C kernels."
fi
echo "Built build/rust/bin/$name.8xp"
