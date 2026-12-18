# FerrisCE 0.4

An experimental Rust SDK and Cargo subcommand for the TI-84 Plus CE.
From the FerrisCE root on this Mac, in bash or zsh, run

```sh
source ./env.sh
cargo ce native test
cargo ce native bench
cargo ce test
(cd examples/orbit && cargo ce test)
cargo ce bench
cargo ce probe
python3 tests/scaffold.py
```

Sourcing env.sh builds cargo-ce offline and selects the local toolchain in
this shell. Source again after editing the CLI. The demo produces
`build/rust/bin/RUSTCRC.8xp`. The last emulator capture and debugger trace
are in `build/screen.png` and `build/cemu.log`.

## Native eZ80 compiler

The local compiler fork generates ADL assembly directly with 24-bit pointers.
See [build instructions and limitations](compiler/README.md) and
[the native benchmark](BENCHMARKS.md). Use `cargo ce native build`,
`cargo ce native run` or `cargo ce native test` from an SDK project.
Outputs go in `build/adl/bin`. Unqualified commands still use the 0.3 bridge.
Native tests require the personal ROM. From the root they also run PTRTEST,
FERRIS and [FLIGHT](examples/flight/lib.rs). The latter uses GraphX for
double buffering and text. Enter returns to the launcher.

## Start an app

From any working directory in the same shell, choose a new folder name
of 1–8 ASCII letters or digits starting with a letter.

```sh
cargo ce new Hello
cd Hello
cargo ce native build
cargo ce native test
cargo ce build --release
cargo ce run
cargo ce test
```

Edit src/lib.rs. CE.name holds the uppercase calculator name. Each project
has its own Cargo workspace and points at this checkout's ferrisce crate by
absolute path. If the SDK moves, update the dependency and rebuild cargo-ce.
Builds always optimize for size. Run captures a headless screen and taps Enter.
Test additionally requires a zero return at ce_finish and a return to the shell.
The scripted test assumes the app reaches its result within 1.5 emulated seconds
after launch on TI-OS and needs only the final Enter key.

```rust
#![no_std]

ferrisce::app!(run);

#[cfg(not(test))]
#[inline(always)]
fn run() -> u8 {
    ferrisce::display::clear();
    ferrisce::display::put(b'H');
    ferrisce::display::put(b'i');
    0
}
```

The macro exports ce_main and ce_wait. The C runtime appends PASS for zero
or FAIL for other results, then calls the Rust wait loop. Keep OS calls out of
host tests. See kernel.rs for multiple functions with explicit C linkage.

| API | Behavior |
| --- | --- |
| display::clear, display::put | Clear the home screen and print one byte. Values outside 32–126 become a question mark. |
| keyboard::poll, keyboard::wait | Read a TI scan code (zero if idle) or poll until a key arrives. |
| Addr24::new, get, offset | Validate an address, inspect its value or add a u16 offset with a 24-bit limit. |
| scratch::base, read, write | Access a 4 KiB C-owned buffer. Out-of-range reads yield None and writes return false. |
| Buffer::new(start, len) | Create a bounded view over the shared scratch arena. Copies of views alias the same bytes. |
| Buffer::get, set, address | Access one byte by checked index or get an Addr24. |
| Buffer::fill, copy_from, sum | Bulk fill, overlap-safe copy and unsigned sum using one runtime call each. |
| graphics::pixel, rect, read | Draw or read RGB565 pixels in the default 320×240 framebuffer. Off-screen writes are clipped. |
| graphics::sprite | Draw a transparent, scaled 8×8 mask from eight bytes of a Buffer, high bit first. |
| keyboard::held(row), arrows() | Read a keypad row or the arrow bitmask. Combine UP, RIGHT, DOWN and LEFT with bitwise OR. |

### ORBIT

[Example source](examples/orbit/src/lib.rs) and [cycle measurements](BENCHMARKS.md).
The example overrides ce_wait to draw after the runtime status message.
Arrows steer the rocket, releasing them centers it and Enter exits.
The TI-OS test checks overlapping copies, index bounds, clipped rectangles,
pixel readback and the rocket's on-screen position across six frames.
The last captures are examples/orbit/build/screen.png and chord.png.
The binary is examples/orbit/build/rust/bin/ORBIT.8xp.

## What the tests cover

The root test checks all 65,536 CRC input pairs on the host, address limits,
and IR rejection cases. It swaps the CRC, mix16 and mix32 routines for their C equivalents
and requires identical linked payloads after the timestamped header.
CEmu checks the nine CRC calls and their arguments, two calls each to mix16
and mix32, 32 indexed reads and a write, plus address-based boundary checks, the
application status, the PASS screen and exit. The arithmetic vectors cover
wrapping addition, right shifts and XOR. The scaffold test creates a disposable
project, verifies success and deliberate failure on TI-OS and checks ROM integrity.

## Toolchain and boundaries

- The ignored .tools directory contains Apple Silicon Rust 1.83.0 (rustc, host
  standard library, Cargo) under rust/ and [CEdev v15.0](https://github.com/CE-Programming/toolchain/releases/tag/v15.0)
  under CEdev/. Builds also require GNU make and Python 3.9+. TI-OS tests use Pillow.
- env.sh selects the TI84-Custom headless CEmu fork and personal ROM when
  available. Override FERRISCE_ROM and FERRISCE_CEMU with absolute paths.
  tios.py boots a temporary copy, transfers the program over emulated USB and
  uses the existing arTIfiCE launcher (Cabri Jr entry 2). Screen checks assume
  this dump's shell layout. Keep personal dumps outside the project.
- With no ROM selected, the CLI uses TI84-Workspace's OpenROM ce-run via
  CE_RUN. Use `FERRISCE_ROM= cargo ce test` to explicitly exercise that path.
- Inspired by [Rust-CE](https://github.com/maddymakesgames/Rust-CE).
  bridge.py adapts optimized host LLVM 19 IR for CEdev. This is a restricted
  scalar subset. Use u8/u16/u32, explicit wrapping operations and simple
  control flow. Host layout assumptions may be folded before IR validation.
  Avoid usize, raw pointers, references across the ABI, slices, allocation,
  floats, unwinding and arbitrary dependencies. Addr24 uses a u32 carrier.
  Native pointer conversion and bounds checks stay in C. These restrictions apply to the bridge path.
  Physical hardware testing is still pending.
