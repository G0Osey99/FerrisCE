# FerrisCE 0.9 benchmarks

Run `source env.sh` and `cargo ce bench` from the SDK root. The benchmark
builds an instrumented runner from the TI84-Custom headless CEmu checkout.
It needs the built libcemucore.a, a C compiler, pkg-config, libusb, zlib,
Pillow and the personal TI-OS ROM. Results go to `build/native/bench.json`
with logs and captures in the same directory.

## Heap-backed applications

Both implementations ran in instrumented CEmu on disposable copies of the
same TI-OS 5.8.0.0022 dump. Each measurement repeated identically over three
boots. Tests require a zero exit status, the expected image checksum, matching
288 by 192 output pixels, launcher return and an unchanged source ROM.

| Application | Rust cycles | C cycles | Rust / C | Rust .8xp | C .8xp |
| --- | ---: | ---: | ---: | ---: | ---: |
| [ROUTE](examples/route/src/main.rs) | 3,276,308 | 4,142,147 | 0.79× | 2,209 B | 1,692 B |
| [CONTRAST](examples/contrast/src/main.rs) | 7,197,530 | 7,211,604 | 0.998× | 1,856 B | 1,599 B |
| [PULSE](examples/pulse/src/main.rs), nine board draws | 19,934,667 | 19,694,285 | 1.01× | 5,980 B | 4,178 B |

The [C programs](tools/fixtures/images.c) use CEdev with the same packaging
and inputs. ROUTE and CONTRAST timings run from entry to return of
`workload`, including working storage allocation, initialization,
calculation, checksum and release. Output buffer allocation, display, key
wait and startup are outside the timed region. PULSE sums the nine
`draw_board` calls of a level-one playthrough against
[pulse.c](tools/fixtures/pulse.c). File sizes cover the complete
uncompressed programs. The Rust sizes include the panic screen, about 150 bytes
(`panic = "exit"` in Cargo.toml leaves it out: ROUTE 2,063 B, PULSE 5,834 B), and a three-byte-longer call at each bounds or overflow check,
which previously rebooted the calculator with a one-byte `rst 0`; before
that change ROUTE was 1,979 B and PULSE 5,118 B. The timed function sections alone occupy 585 versus
488 bytes for ROUTE and 399 versus 374 for CONTRAST. They exclude separately
linked helpers.

- ROUTE builds a 48 by 32 maze and computes a breadth-first distance field
  with a 1,536-entry queue of three-byte indices. The target cell contains
  225 when the starting cell is labeled 1. The rolling checksum is 64,416.
- CONTRAST builds a low-contrast 96 by 64 grayscale image and remaps it with
  a 256-bin cumulative histogram. Its rolling checksum is 17,248.

Both programs use `memory::try_zeroed_array` for fixed-size heap buffers.
ROUTE marks a cell before enqueueing it and reads its four neighbors through
one checked slice window. The 0.9 backend lowers 24-bit multiplication by
three to two additions instead of an `__imulu` call, which is the stride of
`usize` and pointer arrays. A broader multiplication rewrite made CONTRAST
slower and larger and was dropped. The C fixtures use the same algorithms,
so the 0.8 results (ROUTE 9,613,821 versus 7,577,289 cycles, CONTRAST
9,600,869 versus 8,805,648) measured different code on both sides and are
not directly comparable. These measurements do not predict other
applications' costs.

### Heap pressure

MEMTEST reports 60,674 bytes between the linker heap symbols. It held
fourteen 4,096-byte blocks simultaneously. The next request failed,
the live data remained intact, and the allocator reused 8,192 bytes after
the blocks were dropped. The test finished with zero live Rust bytes.
Peak and live totals exclude the allocator's metadata and C allocations.

## Benchmark suite

[benchmarks/](benchmarks) holds one Rust crate and one C file per workload,
written as the same algorithm with the same data: a pseudo-random generator
shared through [common.rs](benchmarks/common.rs) and
[common.h](benchmarks/common.h). Each program times `workload`, shows its
checksum and exits nonzero if it differs from the value Rust computes on the
host. The bench checks both screens match, then records three boots each.

| Case | Workload |
| --- | --- |
| sort | Shellsort (Ciura gaps) of 1,024 pseudo-random u16, then verify and hash |
| strings | Build 600 words of text, count words in an open-addressing table, parse numbers, uppercase and hash |
| fixed | Q8.8 Mandelbrot (32 by 24, 16 iterations) and rotation of 64 points by 32 table-based angles |
| physics | 24 f32 bodies over 12 steps: gravity, wall bounces and pairwise collisions with `sqrt` |
| graphics | Bresenham lines, filled circles and triangles into a 160 by 120 byte buffer |

| Benchmark | Rust cycles | C cycles | Rust / C | Rust workload | C workload | Rust .8xp | C .8xp |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| [sort](benchmarks/sort/src/main.rs) | 11,455,704 | 10,343,662 | 1.11× | 513 B | 479 B | 1,801 B | 1,260 B |
| [strings](benchmarks/strings/src/main.rs) | 15,826,641 | 17,313,312 | 0.91× | 1,476 B | 2,223 B | 3,237 B | 3,356 B |
| [fixed](benchmarks/fixed/src/main.rs) | 43,729,256 | 44,782,301 | 0.98× | 1,164 B | 1,166 B | 2,980 B | 2,527 B |
| [physics](benchmarks/physics/src/main.rs) | 31,534,313 | 33,347,275 | 0.95× | 2,081 B | 3,731 B | 5,397 B | 4,641 B |
| physics, `float = "ti-os"` | 27,658,567 | 33,347,275 | 0.83× | 1,896 B | 3,731 B | 3,300 B | 4,641 B |
| [graphics](benchmarks/graphics/src/main.rs) | 41,918,214 | 41,938,066 | 1.00× | 3,530 B | 3,687 B | 5,702 B | 4,689 B |

Every case repeated identically over three boots. Before the backend work
below, the five cases ran at 1.23, 1.25, 1.25, 1.46 and 1.16 times C.
Rust is now faster on strings, fixed and physics and level on graphics.
Physics is faster even though Rust's f32 is IEEE-correct and the TI-OS
routines CEdev C calls are not (see [IEEE f32 cost](#ieee-f32-cost)); with
the same TI-OS routines (`float = "ti-os"`) Rust is 0.83× C. Sort still
spends about 1.1M extra cycles in its inner loop: it keeps five values live
across the loop and the eZ80 has room for about four, so the pointer, bound
and loaded value go through IX frame slots (about 25 cycles a load) more
often than in C. LLVM's register-allocator and strength-reduction options
did not change that.

Rust programs are larger than C mainly because of the panic screen (about
150 bytes; C has none) and `report`'s checked decimal loop. The size work
below took 460–480 bytes off every benchmark; strings and physics with
TI-OS floats are now smaller than C.

What changed, each confirmed on the ROM with
`python3 tools/profile.py PROGRAM.8xp NAME [FUNCTION]`, which charges every
cycle of one call to the function and instruction that spent it (the total
matches the benchmark's own count; `PROF_LIST=FUNCTION` adds an annotated
listing):

- Frame layout. Hot scalars sat beyond IX's ±127 reach behind large local
  arrays, so each access cost six instructions. Slots are now ordered by
  use, weighted by loop depth, with arrays placed last (fixed 1.25× → 1.01×,
  strings 1.25× → 0.99×).
- Loop rotation. `opt-level = "z"` disabled it, so byte loops never became
  `memset` and `memcpy` (graphics 1.13× → 1.03×, strings → 0.92×).
- eZ80 instructions. Rust compiled for the generic Z80 CPU, without
  `lea` register copies (sort 1.27× → 1.12×).
- Bounds checks proven by a dominating access, guard or loop-entry test are
  removed.
- TI-OS calls now load IY with the OS flags pointer as CEdev C does. Before,
  a program that kept a value in IY could corrupt the screen.
- IEEE f32 runtime. `fadd` orders and aligns normal operands in registers
  with one shift routine, `fmul` keeps the operand bytes and exponent in
  registers and packs in range results directly, and rounding, normalizing
  and compares no longer round-trip through the frame (physics 1.22× →
  0.95×).
- Addressing modes. The backend tells loop strength reduction that a global
  plus a doubled index is one address (`ld de, sym; add hl, hl; add hl, de`),
  so it keeps fewer pointers live (sort 1.12× → 1.11×).
- Size. The trap report (console line and panic screen) is assembly in
  [compiler/rt/trap.s](compiler/rt/trap.s) instead of about 500 bytes of
  Rust, `print` is one byte loop in [compiler/rt/print.s](compiler/rt/print.s)
  instead of a 33-byte chunk buffer, and a byte shifted for an index
  (`(b >> 4) as usize`) stays an 8-bit shift instead of calling the 24-bit
  `__ishru`. Each benchmark lost 460–480 bytes. Run one case quickly with
`cd benchmarks/sort && cargo ce test`, or just the suite with
`FERRISCE_CEMU=… python3 tools/suite.py`. Each case fails `cargo ce bench` if
its ratio rises more than about 5% above the figure above (see `BUDGET` in
[tools/suite.py](tools/suite.py)).

## Native routines

The 0.7 microbenchmarks were repeated under 0.9.

| Workload | Rust cycles | C cycles | Rust bytes | C bytes |
| --- | ---: | ---: | ---: | ---: |
| Sum 32 bytes | 10,357 | 10,357 | 72 | 72 |
| CRC-8, nine calls for 123456789 | 8,989 | 9,784 | 44 | 46 |

Three boots agreed for each timing. Counts cover entry through return
including helper calls. The sizes are the routine's own linked text section.
These differences are small enough to vary with code placement. The same
0.6 Rust CRC source using an inferred counter took 27,928 cycles and 65
bytes. The 0.7 optimizer reduced the private loop counter to one byte.

### Complete programs

| Workload | Rust 0.6 | Rust 0.7 to 0.8 | Rust 0.9 | CEdev C |
| --- | ---: | ---: | ---: | ---: |
| Two static lines | 533 B | 330 B | 348 B | 336 B |
| Starter project with integer formatting | 2,997 B | 2,992 B | 3,548 B | 8,248 B |
| CRC-8 with result display | 680 B | 463 B | 474 B | 465 B |

The [fixtures](tools/fixtures) and actual Cargo starter use size optimization
and uncompressed CEdev packaging. Totals include the .8xp, any AppVars and
the exit hook for CEmu. The harness compares the rendered text rows, exit
status and launcher return on temporary copies of the personal ROM.
The formatter comparison uses Rust `write!` with `usize::BITS` and C
`sprintf` with `24UL`. It measures those library choices. The static
variant shows the cost when both use literal text.

Regression limits are 1.01 times C cycles for the sum, 1.05 times for CRC,
routine sizes no larger than C, and 400 bytes for the Rust static greeting.
The old checked accessor still took 28,175 cycles in the 0.7 run.

## Earlier measurements

## Native slice benchmark (0.5)

Run `source ./env.sh` and `cargo ce bench` from the SDK root. Each program
boots three times in an instrumented CEmu on the personal ROM. All three runs
agreed for each implementation.

| Implementation | Cycles | Relative to direct C |
| --- | ---: | ---: |
| C pointer loop (`c_sum`) | 10,357 | 1.00× |
| Native Rust slice iterator (`native_sum`) | 10,533 | 1.02× |
| Rust through the 0.3 checked accessor | 28,175 | 2.72× |

Both native routines are in DEVTEST (tests/device, `sdk.rs` and
`csrc/sdk.c`), built by Cargo with linker-plugin LTO. Each sums 31 bytes of
129 and one byte of 255 and must return 4,254. The benchmark checks that the
length on the emulated stack is 32 for both calls and that the whole device
suite passes during each run. The bridge figure is RUSTCRC's `buffer_sum`.
In 0.4 the same Rust took 11,504 cycles (1.11×). Raw logs are in
build/native/.

## IEEE f32 cost

Cycles for one call of each kernel below (8 operations on varied operands
plus the loop), in the instrumented CEmu on the personal ROM. "IEEE" is
FerrisCE's eZ80 assembly in compiler/rt/ferrisce_f32.s; "TI-OS" is
`FERRISCE_FAST_F32=1` (the routines CEdev C calls).

| Kernel | IEEE | TI-OS | IEEE / TI-OS |
| --- | ---: | ---: | ---: |
| add | 14,093 | 13,396 | 1.05× |
| sub | 15,535 | 13,972 | 1.11× |
| mul | 16,966 | 15,988 | 1.06× |
| div | 26,411 | 22,971 | 1.15× |
| less than | 7,625 | 6,267 | 1.22× |
| i32 to f32 | 8,330 | 5,688 | 1.46× |
| f32 to i32 | 27,679 | 19,512 | 1.42× |

A kernel of 16 iterations of `a * 1.0001 + 0.5 - (i as f32) / 3.0` with a
compare took 146,613 cycles, against 126,218 with the TI-OS routines (1.16×;
0.6's routines were 1.41× on the same kernel, and its single operations
1.09–1.99×). The TI-OS routines are not IEEE-correct: besides lacking NaN
and infinity, about 15% of their additions and subtractions of ordinary
numbers are off by one unit in the last place.

## Code size

Bytes of the .8xp and its AppVars, built with the 0.6 toolchain without and
with per-function sections (`--gc-sections` can then drop unused code,
including the runtime helpers LTO keeps).

| Program | One section | Per function |
| --- | ---: | ---: |
| New project (`cargo ce new`) | 23,741 | 2,997 |
| FLIGHT | 24,043 | 3,539 |
| DEVTEST | 110,126 | 91,229 |
| DEVFLOAT | 131,136 | 116,751 |
| DEVWIDE | 100,685 | 96,741 |

Splitting i128 into 64-bit halves instead of 24-bit pieces shrank a probe of
21 u128 operations to 46 KB; a 16-operation version had been 141 KB.
`core::fmt::num::udiv_1e19` (u128 `Display`) went from 25,296 to 3,672
bytes.

## FerrisCE 0.3 measurements

Run `source ./env.sh` then `cargo ce bridge bench` in this checkout. The command
requires the TI-OS dump, the local TI84-Custom headless source and its built
libcemucore.a, a C compiler, pkg-config, libusb and zlib. It compiles an
instrumented runner in a temporary directory without changing the emulator
checkout. Raw cycles are saved in build/bench.json. The three traces per
build are in build/rust/ and build/reference/ as cycles-0.log through cycles-2.log.

| Workload | Rust cycles | C cycles | Rust bytes | C bytes |
| --- | ---: | ---: | ---: | ---: |
| CRC-8, nine calls for 123456789 | 9,807 | 9,807 | 46 | 46 |
| mix16, two calls | 1,092 | 1,092 | 36 | 36 |
| mix32, two calls | 2,198 | 2,198 | 39 | 39 |
| Sum 32 bytes, one call | 28,175 | 12,657 | 174 | 133 |

Each number is the median of three identical batch totals in CEmu with
the personal TI-OS dump. Both builds were optimized for size. Function
sizes exclude separately linked helpers. Cycle counts include those helpers
and emulator wait states. They start at the first instruction and end at
the return PC, excluding the caller's argument setup, call instruction,
startup, display and transfer. Rebuilding with different code layout can
change counts. These results cover these inputs only.

The scalar comparison uses the same Rust caller and the same CEdev LLVM 19
backend. The reference build substitutes C implementations from reference.c
for three functions before assembly. Both builds verified the expected
answers and returned to the launcher. The root test also compared the
linked payloads and found them identical.

The buffer comparison measures two access strategies. Both routines run in
both programs on the same 31 bytes of 129 followed by 255, with expected
sum 4254. The Rust loop calls the checked byte accessor 32 times. The C
routine validates the range once and indexes the array directly. The latter
is also the implementation of Rust's Buffer::sum(). This is a measure of
per-byte interface overhead, not a general language speed ratio. The
previous address-based Rust loop took 71,508 cycles in its own build.
Switching to relative offsets cut the measured total by about 61%.

## Stock compiler probe (0.3)

`cargo ce probe` derives the eZ80 data layout from CEdev and tests a temporary
target specification with the pinned rustc 1.83.0. No built-in eZ80 target
was listed. The compiler rejected target-pointer-width 24 during target
validation, before code generation. A native port needs a pointer-width
and usize representation strategy, a matching LLVM backend, ABI tests and
a compatible core library. Simply relabeling pointers as 32-bit would
disagree with the CE layout. Version 0.3 keeps native pointers in C. The 0.4 probe also checks the patched compiler.
