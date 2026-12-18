#!/bin/bash
set -eu
cd "$(dirname "$0")/../.tools/rustc-ce"
export PATH="$PWD/../rust/bin:$PATH" RUSTC_BOOTSTRAP=1 CFG_RELEASE=1.83.0 CFG_RELEASE_CHANNEL=dev CFG_VERSION=1.83.0-ferrisce CFG_COMPILER_HOST_TRIPLE=aarch64-apple-darwin RUSTC_INSTALL_BINDIR=bin
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_DEBUG_ASSERTIONS=false CARGO_PROFILE_DEV_INCREMENTAL=true
export RUSTFLAGS="-Zunstable-options --check-cfg=cfg(bootstrap) -Awarnings"
export LLVM_CONFIG="$PWD/../../compiler/llvm-config" LLVM_LINK_SHARED=1 REAL_LIBRARY_PATH_VAR=DYLD_LIBRARY_PATH
short=$(mktemp -d /tmp/ferrisce-llvm.XXXXXXXX)
export CE_LLVM_SHORT="$short/llvm"
ln -s "$(cd ../llvm-ce && pwd)" "$CE_LLVM_SHORT"
trap 'unlink "$CE_LLVM_SHORT"; rmdir "$short"' EXIT
touch "$LLVM_CONFIG"
cargo "$@" --offline -j 6 -p rustc-main
