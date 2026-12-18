# FerrisCE 0.6 benchmarks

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

Cycles for 8 operations on varied operands, in the instrumented CEmu on the
personal ROM. "0.5" is the Rust soft-float FerrisCE used before; "0.6" is the
eZ80 assembly in compiler/rt/ferrisce_f32.s; "TI-OS" is `FERRISCE_FAST_F32=1`.

| Kernel | 0.5 IEEE | 0.6 IEEE | TI-OS | 0.6 / TI-OS |
| --- | ---: | ---: | ---: | ---: |
| add | 15,291 | 2,363 | 2,025 | 1.17× |
| sub | — | 2,396 | 1,869 | 1.28× |
| mul | 24,024 | 2,484 | 2,278 | 1.09× |
| div | 51,897 | 3,349 | 3,003 | 1.12× |
| less than | 4,934 | 1,548 | 891 | 1.74× |
| i32 to f32 | 19,648 | 6,235 | 3,326 | 1.87× |
| f32 to i32 | 19,629 | 6,255 | 3,151 | 1.99× |

A kernel of 16 iterations of `a * 1.0001 + 0.5 - (i as f32) / 3.0` with a
compare took 2,006,465 cycles in 0.5, 205,266 in 0.6 and 146,075 with the
TI-OS routines (1.41×). The TI-OS routines are not IEEE-correct: besides
lacking NaN and infinity, about 15% of their additions and subtractions of
ordinary numbers are off by one unit in the last place.

## Code size

Bytes of the .8xp and its AppVars, built with the 0.6 toolchain without and
with per-function sections (`--gc-sections` can then drop unused code,
including the runtime helpers LTO keeps).

| Program | One section | Per function |
| --- | ---: | ---: |
| New project (`cargo ce new`) | 23,741 | 2,997 |
| FLIGHT | 24,043 | 3,539 |
| DEVTEST | 110,126 | 91,229 |
| DEVFLOAT | 131,136 | 116,753 |
| DEVWIDE | 100,685 | 96,739 |

Splitting i128 into 64-bit halves instead of 24-bit pieces shrank a probe of
21 u128 operations to 46 KB; a 16-operation version had been 141 KB.
`core::fmt::num::udiv_1e19` (u128 `Display`) went from 25,296 to 3,672
bytes.

## FerrisCE 0.3 measurements

Run `source ./env.sh` then `cargo ce bench` in this checkout. The command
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
