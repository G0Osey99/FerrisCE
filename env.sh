# Source from the FerrisCE root in bash or zsh.
export PATH="$PWD/.tools/rust/bin:$PWD/target/debug:$PATH"
export CE_RUN="${CE_RUN:-$HOME/Downloads/ClaudeProjects/TI84-Workspace/bin/ce-run}"
cargo build --offline -p cargo-ce || return 1
export FERRISCE_CEMU="${FERRISCE_CEMU:-$HOME/Downloads/ClaudeProjects/TI84-Custom/emu/headless/cemu-headless}"
if [[ -f "$HOME/.local/share/ti84-door/rom/ce-2026-11-20.rom" && -x "$FERRISCE_CEMU" ]]; then
    export FERRISCE_ROM="${FERRISCE_ROM-$HOME/.local/share/ti84-door/rom/ce-2026-11-20.rom}"
fi
