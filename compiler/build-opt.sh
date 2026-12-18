#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
llvm="$PWD/.tools/llvm-ce"
out="$llvm/out"
tmp=$(mktemp .tools/ce-opt.XXXXXX)
trap 'rm -f "$tmp"' EXIT
"${CXX:-clang++}" -std=c++17 -O2 -DNDEBUG -fno-rtti -fno-exceptions \
    -I"$llvm/llvm/include" -I"$out/include" compiler/ce-opt.cpp \
    -L"$out/lib" -Wl,-rpath,"$out/lib" -lLLVM -o "$tmp"
mv "$tmp" .tools/ce-opt
