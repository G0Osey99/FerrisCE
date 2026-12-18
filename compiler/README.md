# FerrisCE native compiler

Three pieces turn Rust into calculator programs:

1. **rustc fork** (`.tools/rustc-ce`, Rust 1.83 compiler and core with
   [ferrisce.patch](ferrisce.patch)). Adds the `ez80-none-elf` target.
2. **CE LLVM** (`.tools/llvm-ce`, CE-Programming/llvm-project ef28e9c with
   [llvm.patch](llvm.patch)). Machine code generation.
3. **Cargo integration**: [rustc-dispatch](rustc-dispatch) sends eZ80 builds to
   the fork and host builds (build scripts) to stock rustc.
   `-Clinker-plugin-lto` makes every rlib hold LLVM bitcode, and
   [ferrisce-ld](ferrisce-ld) is the linker: it links the crate graph's
   bitcode with `ez80-link`, optimizes it for size with `opt`, generates
   assembly with `llc` and hands it to CEdev's make for the C runtime,
   `csrc/` C files, LibLoad stubs and packaging.

[core.sh](core.sh) builds `libcore.rlib` and `libcompiler_builtins.rlib`
(from [builtins.rs](builtins.rs)) into `.tools/sysroot`. cargo-ce passes a
sysroot fingerprint so Cargo rebuilds when core changes.

## Rebuilding

Install CMake, Ninja, Apple command line tools, Python 3 and Git, provide the
host Rust and CEdev packages (see ../README.md) and run
`compiler/bootstrap.sh`. It downloads and verifies Rust 1.83.0 and CE LLVM,
applies both patches, builds the Z80-only LLVM with `llc`, `opt`,
`llvm-extract` and `llvm-nm`, builds rustc and the sysroot. Allow about
14 GiB. After editing the fork run `compiler/build-rustc.sh build --features
llvm` and `compiler/core.sh`; after editing LLVM run `ninja -C
.tools/llvm-ce/out llc opt`. `FERRISCE_CODEGEN=cedev` makes ferrisce-ld use
CEdev's prebuilt `ez80-clang` instead (same LLVM, without the fixes below).

## eZ80 ABI

* Pointers, `usize`, `isize` and C `int` are 3 bytes; `&[T]` is 6.
* C: `short` is 2-byte aligned in structs, so Rust `u16`/`i16` are too;
  `long` 4, `long long` 8, `double` 4 (`core::ffi::c_double` is `f32`),
  `char` signed. Structs and unions are passed by value on the stack and
  returned through a hidden pointer, like CEdev clang. `#[repr(C)]` types,
  callbacks and C-to-Rust calls are checked against clang in tests/device.
* Rust ABI: two-scalar values (`Option<usize>`, `&str`, `(u8, u16)`) are
  returned through memory because the backend cannot return first-class
  aggregates.

## Backend fixes (llvm.patch, ferrisce.patch, builtins.rs)

Each of these was found by the device or coverage tests:

| Problem | Effect before | Fix |
| --- | --- | --- |
| Calls returning `{i1, i24}` aggregates | Backend crash (`split_once`, `checked_*`) | rustc returns scalar pairs indirectly |
| `icmp` on i40 from `raw_eq` | Crash comparing `[u8; 5]` | rustc only uses integer compares for legal widths |
| `llvm.fpto[su]i.sat` | Every float-to-int `as` failed to compile | rustc clamps with compares around `fptosi` |
| Overflow flag of `__mulosi4` read as 4 bytes | Wrong `checked_mul` | builtins write a 4-byte flag |
| `selectInsert` with non-R register classes | Float parsing (`dec2flt`) failed to compile | Normalize classes, copy to the destination class |
| Tail-call checks mutate split flags | Wrong i64 results when a C-convention function returns a `fastcc` call's i64 (affects CEdev C with LTO too) | Analyze copies |
| TI-OS f32 routines and flag-based compares | NaN == NaN, `-0.0 != 0.0`, no infinity or subnormals, int-to-float truncates | `-z80-ieee-float` (default on) calls IEEE helpers in builtins.rs |
| `_drem` is IEEE `remainder`, not `fmod` | `7.5 % 2.0 == -0.5` | Integer fmod in builtins.rs |
| `_lltof` rounding | `16777217i64 as f32 == 16777218.0` | Correctly rounded conversion in builtins.rs |
| TI-OS `_ftol` | `-2147483648.0 as i32 == -1` | f32 runtime in compiler/rt/ferrisce_f32.s, called with the TI-OS register convention |
| i128 arguments and returns | "unable to translate instruction: call" for any non-inlined u128 function | rustc passes 128-bit scalars through memory in both the Rust and C ABIs |
| i128 division, remainder, multiplication, `checked_mul` and float casts | "unable to legalize" or tens of KB of inline code per use | Libcalls whose operands and result go through stack slots (`legalizeMemoryLibcall`), implemented in builtins.rs |
| i128 split into 24-bit pieces (5 × 24 + 8) | Byte shuffles through memory wherever i128 met i64 halves: 40 KB functions, and a wrong sign in `i128 as f64` | i128 is split into 64-bit halves first, which share the i64 layout |
| Frame offsets beyond IX's ±127 | The address arithmetic clobbered the carry of a folded `adc a, (ix+d)`, setting the top byte of every element of a large u128 array | Keep flags the rewritten instruction itself reads; reuse a scratch register only if nothing later reads it |
| LTO keeps every exported runtime helper | A new project was 24 KB | `llc -function-sections -data-sections`, so `--gc-sections` drops unused code (3 KB) |
| Liveness flags after pseudo expansion | `llc -verify-machineinstrs` failed in most functions: reads of "undefined" A, AF, HL and DE in saves, `or a, a` and ALU results that later code reads from A | Exact post-RA liveness (`Z80InstrInfo::isRegNeededAt`) decides undef and kill flags; the generated code was already correct |

## Known gaps

`python3 compiler/coverage.py` compiles every non-generic function in
`core.bc` separately; all 740 compile. `llc -verify-machineinstrs` passes on
the DEVTEST, DEVFLOAT and DEVWIDE programs except for one report: a libcall
the legalizer emits while a call's arguments are being pushed (`_iand` inside
`fmt_u64`, for example) nests a second call frame. The inner frame is empty,
so the code is right; the verifier only checks the nesting. There is no
`alloc` and proc-macro crates cannot be built for eZ80.
