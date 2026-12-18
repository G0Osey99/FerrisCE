#!/bin/bash
# Apple Silicon, using this workspace's pinned host Rust and CEdev.
set -euo pipefail
cd "$(dirname "$0")/.."
root="$PWD"
cd .tools
fetch() {
    if [[ ! -f "$2" ]]; then curl --retry 2 -fLsS "$1" -o "$2"; fi
    echo "$3  $2" | shasum -a 256 -c -
}
fetch https://static.rust-lang.org/dist/rustc-1.83.0-src.tar.xz rustc-1.83.0-src.tar.xz 7b11d4242dab0921a7d54758ad3fe805153c979c144625fecde11735760f97df
fetch https://codeload.github.com/CE-Programming/llvm-project/tar.gz/ef28e9c54cd1333a6091ab2ffbd315b465fc5090 ce-llvm.tar.gz 911b04631fd5ad66012f6b049a9abc883c94184e9a6be45be468d5c104021c61
if [[ ! -d rustc-ce ]]; then
    mkdir rustc-ce
    tar xf rustc-1.83.0-src.tar.xz -C rustc-ce --strip-components=1
    (cd rustc-ce && git init -q -b codex/ferrisce && git add compiler library/core &&
        git -c user.name=FerrisCE -c user.email=local@localhost commit -qm 'Import Rust 1.83.0 compiler and core from verified release' &&
        git apply "$root/compiler/ferrisce.patch")
fi
if [[ ! -d llvm-ce ]]; then
    mkdir llvm-ce
    tar -xzf ce-llvm.tar.gz -C llvm-ce --strip-components 1 '*/llvm' '*/cmake' '*/third-party'
    patch -d llvm-ce -p1 < "$root/compiler/llvm.patch"
fi
cmake -S llvm-ce/llvm -B llvm-ce/out -G Ninja -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_CXX_FLAGS_RELEASE="-O1 -DNDEBUG" -DLLVM_TARGETS_TO_BUILD='' \
    -DLLVM_EXPERIMENTAL_TARGETS_TO_BUILD=Z80 -DLLVM_ENABLE_ZSTD=OFF -DLLVM_ENABLE_ZLIB=OFF \
    -DLLVM_INCLUDE_TESTS=OFF -DLLVM_BUILD_LLVM_DYLIB=ON -DLLVM_ENABLE_LIBXML2=OFF -DLLVM_ENABLE_BINDINGS=OFF
ninja -C llvm-ce/out -j "${JOBS:-12}" LLVM llvm-config llc opt llvm-extract llvm-nm
cd "$root"
compiler/build-opt.sh
compiler/build-rustc.sh build --features llvm
compiler/core.sh
