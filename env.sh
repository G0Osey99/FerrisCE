# Source from the FerrisCE root in bash or zsh.
export PATH="$PWD/compiler/bin:$PWD/.tools/rust/bin:$PWD/target/debug:$PATH"
export CE_RUN="${CE_RUN:-$HOME/Downloads/ClaudeProjects/TI84-Workspace/bin/ce-run}"
if [[ -f .tools/llvm-ce/out/lib/libLLVM.dylib && ( ! -x .tools/ce-opt || compiler/ce-opt.cpp -nt .tools/ce-opt || compiler/build-opt.sh -nt .tools/ce-opt ) ]]; then
    compiler/build-opt.sh || return 1
fi
cargo build --offline -p cargo-ce || return 1
export FERRISCE_CEMU="${FERRISCE_CEMU:-$HOME/Downloads/ClaudeProjects/TI84-Custom/emu/headless/cemu-headless}"
if [[ -f "$HOME/.local/share/ti84-door/rom/ce-2026-11-20.rom" && -x "$FERRISCE_CEMU" ]]; then
    export FERRISCE_ROM="${FERRISCE_ROM-$HOME/.local/share/ti84-door/rom/ce-2026-11-20.rom}"
fi
