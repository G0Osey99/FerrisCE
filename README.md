# FerrisCE 0.6

Rust for the TI-84 Plus CE. A forked rustc 1.83 compiles `no_std` Rust
straight to eZ80 ADL code (24-bit pointers and `usize`) through Cargo.
From the FerrisCE root on this Mac, in bash or zsh, run

```sh
source ./env.sh
cargo ce selftest
```

Sourcing env.sh builds cargo-ce offline and selects the local toolchain, the
headless CEmu and the personal ROM. `cargo ce selftest` runs every host test,
then every program below in CEmu on a disposable copy of that ROM.

## Start an app

Choose a folder name of 1–8 ASCII letters or digits starting with a letter.

```sh
cargo ce new Hello
cd Hello
cargo ce test
```

```rust
#![no_std]
#![no_main]

use core::fmt::Write;
use ferrisce::os;

ferrisce::entry!(run);

/// Return zero for success. cargo ce test checks the status in CEmu.
fn run() -> u8 {
    os::clear_home();
    os::print("Hello from Rust!");
    os::new_line();
    let _ = write!(os::Home, "usize is {} bits", usize::BITS);
    os::wait_key();
    0
}
```

| Command | Effect |
| --- | --- |
| `cargo ce build` | Build with Cargo for `ez80-none-elf`. Output: `target/ez80-none-elf/release/ce/NAME.8xp`, plus `NAME.8xp.N.8xv` AppVars for programs over 64 KiB, `NAME.map` and the assembly `NAME.s`. |
| `cargo ce run` | Build, launch in CEmu, press Enter, save `build/screen.png` and `build/cemu.log`. |
| `cargo ce size [COUNT]` | Build, then list the program's bytes by kind (code, read-only data), by crate and by function, largest first. |
| `cargo ce test` | As run, but the program must return 0 (read from a breakpoint on `ferrisce_exit`), every `ferrisce::testing` test must pass, the launcher must come back and the ROM must be unchanged. A `host-values.txt` beside Cargo.toml is compared value by value. |

CE.name holds the calculator name. Projects are ordinary Cargo packages:
dependencies, modules, generics, traits, closures, `core::fmt`, slices,
iterators, sorting, `str` parsing, u64/i64 and u128/i128 math and f32/f64 all work. There
is no allocator or `std`. Each project points at this checkout's ferrisce
crate by absolute path.

### The ferrisce crate

| Module | Contents |
| --- | --- |
| `os` | Home screen (`clear_home`, `print`, `set_cursor`, `Home` for `write!`), `get_csc`/`wait_key` with `sk` scan codes, `delay_ms` |
| `keypad` | Direct matrix scanning: `scan()` returns a `State`; `is_down(keypad::ENTER)` |
| `lcd` | The 16 bpp TI-OS framebuffer, `rgb` and clipped `fill_rect` |
| `gfx` | GraphX (8 bpp, double buffered): `Gfx::begin()` and drawing, palette, text; dropping it restores TI-OS |
| `console` | CEmu debug console output (`println!`) |
| `testing` | `tests!`, `values!`, `check!` and the on-device runner used by `cargo ce test` |
| `entry!` | Exports `main` and the `ferrisce_exit` status hook; provides the panic handler |

See [examples/flight](examples/flight/src/main.rs) for a GraphX animation
written entirely in Rust.

## What is tested

| Suite | Checks |
| --- | --- |
| [tests/device](tests/device) (DEVTEST) | 35 tests and 17 values compared with the host bit for bit: Rust and C ABI (scalars, records, callbacks, `sizeof` agreement with CEdev clang), 24-bit `usize`/`isize`, u8–u64 arithmetic, `core::fmt`, `str` and UTF-8, slices and sorting, trait objects, closures, statics, the 0.4 CORETEST/FERRIS kernels and the SDK modules against TI-OS |
| [tests/floats](tests/floats) (DEVFLOAT) | f32/f64 arithmetic, conversions, formatting and parsing, IEEE special values, 1,600 pseudo-random f32 +−×÷ results and 300 pairs of remainders, compares and casts on arbitrary bit patterns, all compared with the host |
| [tests/wide](tests/wide) (DEVWIDE) | u128/i128 arithmetic, division, checked and wrapping multiplication, shifts, rotates, conversions to and from f32/f64, `Display`, hex and `from_str_radix`, and large stack arrays of u128, compared with the host |
| [compiler/coverage.py](compiler/coverage.py) | Compiles each of core's 740 non-generic functions on its own (all 740 pass) |
| [tests/scaffold.py](tests/scaffold.py) | `cargo ce new`, name validation, a nonzero exit status, a failing `check!` and a compile error all reported correctly |
| FLIGHT, PTRTEST, RUSTCRC, ORBIT | GraphX example, the no_core compiler smoke test and the 0.3 bridge programs |

See [BENCHMARKS.md](BENCHMARKS.md): native Rust sums a slice within 2% of C.

## Floats

Rust's f32 and f64 are IEEE 754 on the calculator: NaN, infinities, signed
zero and subnormals behave as on a PC, and results are correctly rounded.
The TI-OS f32 routines that CEdev C uses are not (no NaN or infinity, flushed
subnormals, `-0.0 != 0.0`), so FerrisCE replaces them with its own
f32 routines in eZ80 assembly ([compiler/rt/ferrisce_f32.s](compiler/rt/ferrisce_f32.s)),
checked bit for bit against the host on 26,000 random operations. They run at
1.1–2.0× the TI-OS routines' cycles per operation (1.4× on a mixed kernel; see
[BENCHMARKS.md](BENCHMARKS.md)). Set `FERRISCE_FAST_F32=1` when building to
use the TI-OS routines instead. f64 uses CEdev's Berkeley SoftFloat. Float formatting and parsing
add roughly 50 KiB of code and tables.

## 128-bit integers

u128 and i128 behave as on a PC. Division, remainder, multiplication,
overflow-checked multiplication and float conversions are runtime calls
([compiler/builtins.rs](compiler/builtins.rs)) that take their operands
through memory; addition, shifts and compares are inline, split into 64-bit
halves. Each inline operation is still a few hundred bytes, so keep 128-bit
math out of hot or size-critical code. DEVWIDE is about 97 KB.

## The 0.3 bridge

`cargo ce bridge build|run|test|bench` keeps the earlier path, which lowers
optimized host IR (u8/u16/u32 only) through bridge.py. See
[examples/orbit](examples/orbit/src/lib.rs). The ferrisce bridge API
(`display`, `keyboard`, `Buffer`, `graphics`) is only available there.

## Toolchain and boundaries

- The ignored .tools directory holds Apple Silicon Rust 1.83.0, CEdev v15.0,
  the forked rustc (`.tools/rustc-ce`), the CE LLVM build with FerrisCE's
  backend fixes (`.tools/llvm-ce`) and the eZ80 sysroot. See
  [compiler/README.md](compiler/README.md) to rebuild them.
- env.sh selects the TI84-Custom headless CEmu fork and personal ROM. Override
  FERRISCE_ROM and FERRISCE_CEMU with absolute paths. Runs boot a temporary
  ROM copy, send the program over emulated USB and start it through the
  arTIfiCE launcher. Keep personal dumps outside the project. With
  `FERRISCE_ROM=` empty, `cargo ce test` uses OpenROM through CE_RUN (no
  TI-OS, so no LibLoad libraries).
- GraphX and other LibLoad libraries must be on the calculator.
- Programs must fit in free RAM, about 150,000 bytes on an empty calculator:
  the 117 KB DEVFLOAT runs, a 183 KB build did not start. CEdev's loader
  copies AppVar programs into RAM too. `cargo ce build` prints the size and
  warns over the budget; `cargo ce size` shows what is large. Unused
  functions are dropped at link time, so a new project is about 3 KB. Float
  formatting and parsing, `core::fmt` and 128-bit math are the largest
  contributors.
- Not yet supported: `alloc`; proc-macro crates. Physical hardware testing is still pending.
- Inspired by [Rust-CE](https://github.com/maddymakesgames/Rust-CE).
