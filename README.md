# FerrisCE 0.9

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

`source env.sh` selects this checkout's `cargo ce` even when a
different copy is installed globally. It also builds the local optimizer
when its source changes. Run `cargo ce --help` to confirm the CLI version.
Native builds track changes to CE.name, the SDK makefile and the C, header
and assembly files in the package's top-level `csrc/` directory.

Run `cargo ce bench` at the SDK root for the [C comparisons](BENCHMARKS.md).
It checks the output in CEmu, reports complete package sizes and routine
sizes separately, and fails if the measured kernels exceed their budgets.
The full regression suite requires the 0.9 LLVM backend. For an older
build see the [upgrade notes](compiler/README.md).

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
| `cargo ce where ADDRESS` | Name the function containing an address shown on the panic screen. |
| `cargo ce size [COUNT]` | Report heap capacity, the largest detected Rust stack frame and program bytes by kind (code, read-only data), by crate and by function, largest first. |
| `cargo ce test` | As run, but the program must return 0 (read from a breakpoint on `ferrisce_exit`), every `ferrisce::testing` test must pass, the launcher must come back and the ROM must be unchanged. A `host-values.txt` beside Cargo.toml is compared value by value. |

CE.name holds the calculator name. Projects are ordinary Cargo packages:
dependencies, modules, generics, traits, closures, `core::fmt`, slices,
iterators, fixed-capacity collections, sorting, `str` parsing, u64/i64 and u128/i128 math and f32/f64 all work. There
is an optional heap and no `std`. Each project points at this checkout's ferrisce
crate by absolute path.

## Fixed collections

[`ferrisce::fixed`](ferrisce/src/fixed.rs) needs no heap feature and no
allocator. `FixedVec<T, N>`, `FixedDeque<T, N>` (a ring buffer) and
`FixedString<N>` keep up to `N` elements or bytes inline.

```rust
use core::fmt::Write;
use ferrisce::fixed::{FixedDeque, FixedString, FixedVec};

static mut QUEUE: FixedDeque<usize, 1024> = FixedDeque::new();

fn example() -> u8 {
    let mut hits = FixedVec::<u16, 16>::new();
    if hits.push(42).is_err() { return 1; }
    let mut label = FixedString::<20>::new();
    if write!(label, "SCORE {}", hits[0]).is_err() { return 2; }
    0
}
```

- A full collection returns the rejected element (`push`, `insert`,
  `push_back`, `push_front`) or `CapacityError` (`extend_from_slice`,
  `push_str`) and adds nothing. Out-of-range positions return `None` or
  `Err` instead of panicking.
- `FixedVec` dereferences to a slice for indexing, sorting and searching.
  `FixedString` implements `fmt::Write`. Each piece is written whole or
  not at all, so a failed `write!` keeps the pieces before it.
- A value is as large as its capacity. The stack holds about 4 KB, so put
  large collections in a `static` (zero bytes in the .8xp, since it lands in
  .bss) or behind `memory::try_array` with the heap feature.
- The deque wraps by subtraction rather than `%`, which is a library call
  on the eZ80.

## Heap and storage

Enable the heap only in programs that use it. In the generated Cargo.toml
keep your existing ferrisce path and add `features = ["heap"]` inside the
dependency's braces. The library supplies the global allocator. Import
`alloc` in your application to use its types.

```rust
extern crate alloc;
use alloc::vec::Vec;
use ferrisce::memory;

fn example() -> u8 {
    let mut v = Vec::<u16>::new();
    if v.try_reserve_exact(128).is_err() { return 1; }
    v.push(42);
    let Some(mut pixels) = memory::try_array::<u8, 6144>(0) else { return 2 };
    pixels[0] = v[0] as u8;
    0
}
```

- `Vec`, `String`, `Box`, `VecDeque` and `BTreeMap` are exercised by
  [MEMTEST](tests/memory/src/main.rs). Use fallible reservation when space
  is uncertain. Infallible allocation can abort. Growth can temporarily
  require both buffers. Keep allocation out of interrupt handlers.
- For large fixed arrays, `try_array` initializes the elements directly on
  the heap. A large array expression passed to `Box::new` can exhaust the
  stack before reaching the allocator.
- `memory::stats()` reports heap region capacity, current and peak requested
  Rust bytes, failed allocations, current stack use, the stack high-water
  mark and the remaining stack budget. C allocations, allocator bookkeeping
  and fragmentation reduce usable heap space.
- [`stack`](ferrisce/src/stack.rs) measures the real stack. `stack::paint()`
  fills the free stack with a pattern and `stack::high_water()` later
  reports the deepest byte overwritten. The bottom of the stack is TI-OS
  5.x's fixed limit at 0xD19881 (unprivileged programs cannot read the
  hardware limit register), giving 4,092 bytes from `main`. The lowest 128
  bytes are never painted. `cargo ce test` paints before the tests and
  prints `stack high-water N of 4092 bytes` afterwards.
- `cargo ce size` reads the linker map and assembly. Its largest detected
  frame covers explicit `__frameset` allocations only. The stack also holds
  callers, saved registers, return addresses and interrupt state.
- [AppVar storage](ferrisce/src/appvar.rs) works without the heap feature.
  FileIOC must be installed on the calculator. Use `appvar::len` and
  `appvar::read` to load a whole variable into a caller-owned buffer.
  Names start with an uppercase ASCII letter and contain up to eight uppercase
  letters or digits. `appvar::replace` writes a shadow copy (the same name
  with a lowercase first letter), checks its size, deletes the old variable
  and renames the shadow. An interrupted replace leaves either the old or
  the new contents; the next call to any `appvar` function finishes or
  discards the shadow. The new copy is in RAM. `appvar::set_archived(name,
  true)` moves it to flash, where it survives a RAM reset (TI-OS may ask to
  garbage-collect first), and `appvar::delete` removes it. CEmu test changes
  disappear with the temporary ROM.

- For zero-initialized heap arrays of unsigned integers, use
  `memory::try_zeroed_array::<usize, 1536>()`. The fixed length lets the
  compiler check a whole slice window before indexing its neighbors.
- [Journal](ferrisce/src/save.rs) alternates between two dedicated RAM AppVars.
  Each 16-byte record has magic, a two-byte app tag, a version, a wrapping
  sequence number, eight payload bytes and a little-endian CRC-16/CCITT-FALSE.
  Encode multibyte fields with `to_le_bytes`. A bad checksum falls back to
  the other valid record. Unknown headers or versions block access to avoid
  replacing unrelated data. FileIOC open failures are treated as missing
  slots. Each slot is written with `appvar::replace`, so a crash during a
  store leaves the previous record readable.

From the SDK root after sourcing env.sh, run the two visual examples with

```sh
(cd examples/route && cargo ce test)
(cd examples/contrast && cargo ce test)
```

## Play PULSE

Build [PULSE](examples/pulse/src/main.rs) with
`(cd examples/pulse && cargo ce build)`. Open
`examples/pulse/target/ez80-none-elf/release/ce/PULSE.8xp` in CEmu with
GraphX, KeypadC and FileIOC installed. Move with the arrows. Press **2nd**
to toggle a cell and its four direct neighbors. Turn all lights off, then
press **2nd** to advance. **Clear** resets the puzzle. **Enter** exits and
saves improved scores to F9PULSEA and F9PULSEB.

The game uses a checked sprite atlas and tile grid, double buffering and a
64 Hz input loop. It redraws only on changes. The [C version](tools/fixtures/pulse.c)
uses the same artwork, levels and save format.

### The ferrisce crate

| Module | Contents |
| --- | --- |
| `fixed` | Heap-free `FixedVec`, `FixedDeque` ring buffer and `FixedString` with `fmt::Write` |
| `memory` | Optional CEdev global allocator, fallible heap arrays and memory statistics |
| `time` | Wrapping clock ticks at 32,768 Hz and fractional frame pacing with `FrameClock` |
| `save` | Two-slot versioned records with CRC checks and read-back verification |
| `appvar` | FileIOC whole-variable reads, crash-safe replacement, archiving and deletion |
| `math` | `Float` trait: `sqrt`, trigonometry, `exp`, `ln`, `powf`, rounding and more for f32 and f64 |
| `fx` | Fixed-point `Fx16` (Q16.16) and `Fx8` (Q8.8) with operators, `sqrt` and table-based `sin`/`cos` |
| `stack` | Stack painting and high-water mark |
| `os` | Home screen (`clear_home`, `print`, `set_cursor`, `Home` for `write!`), `get_csc`/`wait_key` with `sk` scan codes, `delay_ms` |
| `keypad` | Direct matrix scanning: `scan()` returns a `State`; `is_down(keypad::ENTER)` |
| `lcd` | The 16 bpp TI-OS framebuffer, `rgb` and clipped `fill_rect` |
| `gfx` | GraphX (8 bpp, double buffered): `Gfx::begin()` and drawing, palette, sprites, tile maps, bitmap fonts and text; dropping it restores TI-OS |
| `console` | CEmu debug console output (`println!`) |
| `testing` | `tests!`, `values!`, `check!` and the on-device runner used by `cargo ce test` |
| `entry!` | Exports `main` and the `ferrisce_exit` status hook; provides the panic and trap screen |

See [examples/flight](examples/flight/src/main.rs) for a GraphX animation
written entirely in Rust.

## What is tested

| Suite | Checks |
| --- | --- |
| [Save and relaunch](tests/persistence.py) | A generated app saves binary data, returns to arTIfiCE, relaunches and reads it back on the same disposable ROM |
| [tests/memory](tests/memory) (MEMTEST) | Containers, allocation failures, alignment through 256 bytes, heap pressure, reuse, journal recovery, an interrupted AppVar replace, archiving, stack depth, graphics and frame timing |
| [Benchmark suite](benchmarks) | Five matched Rust and C programs (sorting, strings, fixed point, f32 physics, rasterizing) whose checksums must match the host |
| [PULSE](examples/pulse) | Rust and C solve level one, compare three full LCD states, advance and verify score persistence on relaunch, then clear all three levels in one session with matching LCDs and wrap back to level one |
| [ROUTE](examples/route) and [CONTRAST](examples/contrast) | Breadth-first maze distances and histogram equalization with verified checksums and matched CEdev applications |
| [tests/device](tests/device) (DEVTEST) | 43 tests and 19 values compared with the host bit for bit: Rust and C ABI (scalars, records, callbacks, `sizeof` agreement with CEdev clang), 24-bit `usize`/`isize`, u8–u64 arithmetic, `core::fmt`, `str` and UTF-8, slices and sorting, fixed-capacity collections, fixed-point math, trait objects, closures, statics, the 0.4 CORETEST/FERRIS kernels and the SDK modules against TI-OS |
| [tests/floats](tests/floats) (DEVFLOAT) | f32/f64 arithmetic, conversions, formatting and parsing, IEEE special values, 1,600 pseudo-random f32 +−×÷ results and 300 pairs of remainders, compares and casts on arbitrary bit patterns, all compared with the host; the `math` functions against reference values, IEEE special cases and large-argument trigonometry |
| [tests/wide](tests/wide) (DEVWIDE) | u128/i128 arithmetic, division, checked and wrapping multiplication, shifts, rotates, conversions to and from f32/f64, `Display`, hex and `from_str_radix`, and large stack arrays of u128, compared with the host |
| [compiler/coverage.py](compiler/coverage.py) | Compiles each of core's 740 non-generic functions on its own (all 740 pass) |
| [tests/scaffold.py](tests/scaffold.py) | `cargo ce new`, name validation, a nonzero exit status, a failing `check!`, an out-of-bounds index and a `panic!` named by function, and a compile error all reported correctly |
| FLIGHT, PTRTEST, RUSTCRC, ORBIT | GraphX example, the no_core compiler smoke test and the 0.3 bridge programs |

See [BENCHMARKS.md](BENCHMARKS.md): native Rust and C use 72 bytes each for the slice sum and 46 bytes each for CRC-8.

## Floats

Rust's f32 and f64 are IEEE 754 on the calculator: NaN, infinities, signed
zero and subnormals behave as on a PC, and results are correctly rounded.
The TI-OS f32 routines that CEdev C uses are not (no NaN or infinity, flushed
subnormals, `-0.0 != 0.0`), so FerrisCE replaces them with its own
f32 routines in eZ80 assembly ([compiler/rt/ferrisce_f32.s](compiler/rt/ferrisce_f32.s)),
checked bit for bit against the host on 26,000 random operations. They take
1.05–1.5× the TI-OS routines' cycles per operation (1.16× on a mixed kernel;
see [BENCHMARKS.md](BENCHMARKS.md)), and the physics benchmark runs at 0.95×
CEdev C with them. To use the TI-OS routines instead, which
makes the physics benchmark 0.83× C, add
`float = "ti-os"` under `[package.metadata.ferrisce]` in Cargo.toml (or
build with `FERRISCE_FAST_F32=1`). f64 uses CEdev's Berkeley SoftFloat. Float formatting and parsing
add roughly 50 KiB of code and tables.

## Math and fixed point

`use ferrisce::math::Float;` adds `sqrt`, `sin`, `cos`, `tan`, `asin`,
`acos`, `atan`, `atan2`, `exp`, `ln`, `log10`, `powf`, `powi`,
`hypot`, `fmod`, `floor`, `ceil`, `round`, `trunc`, `fract` and friends to
f32 and f64, with the same names as `std`. They call CEdev's libm and add
what it lacks: IEEE results for NaN, infinities, signed zeros, domain errors
and subnormals, and argument reduction so `sin(10_000.0)` is accurate. On
CEmu the f32 functions measured within 3.3 ulp (`exp` near overflow within
54 ulp); rounding functions, `hypot` and `powi` are exact Rust.

[`fx`](ferrisce/src/fx.rs) is integer-only: `Fx16` is Q16.16 in an i32 and
`Fx8` is Q8.8 in an i16, with `+ - * /`, `sqrt`, `lerp`, saturating
operations and `sin`/`cos` that take angles in 1/65,536 of a turn from a
65-entry table.

## Panics and crashes

A panic, an out-of-bounds index, an `unwrap` on `None` or an arithmetic
overflow used to reset the calculator. Now the program stops, ends GraphX
and resets the keypad if it was using them, and shows:

```text
Rust panic
trap at D1AB33
cargo ce where D1AB33
```

Run that command in the project to name the function:
`ce_cetest::lookup+0x22`. `cargo ce test` and `cargo ce run` report the
same name automatically. Explicit `panic!` calls also show as traps because
release builds abort without formatting. Press any key to return to the
shell with exit status 0xFF.

To save the screen's code (200 to 400 bytes: ROUTE goes from 2,685 to
2,291 B), add this to Cargo.toml. A panic then restores the screen and keypad and exits at once
with status 0xFF; `cargo ce test` still names the function.

```toml
[package.metadata.ferrisce]
panic = "exit"
```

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
- Proc-macro crates remain unsupported. Physical hardware testing is still pending.
- Inspired by [Rust-CE](https://github.com/maddymakesgames/Rust-CE).
