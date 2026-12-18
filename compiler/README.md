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
   bitcode with `ez80-link`, runs [ce-opt](ce-opt.cpp) around LLVM `opt -Oz`, generates
   assembly with `llc` and hands it to CEdev's make for the C runtime,
   `csrc/` C files, LibLoad stubs and packaging.

[core.sh](core.sh) builds `libcore.rlib`, `liballoc.rlib` and `libcompiler_builtins.rlib`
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

## Upgrading and testing the optimizer

A fresh bootstrap applies both current patches. Existing source trees are
reused. For 0.8 checkouts, apply only the final
`Z80PreLegalizerCombiner.cpp` diff in `compiler/llvm.patch` under
`.tools/llvm-ce`. Rebuild with `ninja -C .tools/llvm-ce/out llc`, then run
`source env.sh` and `cargo ce selftest`. No rustc rebuild is needed for 0.9.
The optimized ADL backend lowers 24-bit multiplication by three to two
additions, including for array strides of pointers and usize. This preserves
wrapping arithmetic and leaves Rust bounds checks in place.

On a 0.7 tree the 0.8 changes are the hunks in
`library/alloc/src/raw_vec.rs` and `llvm/lib/CodeGen/GlobalISel/RegBankSelect.cpp`.
The first sets the 24-bit capacity niche. The second preserves a preselected
register class when an alignment hint has the same source bank. Without it,
a pointer passed through PUSH24r can lose its required R24 constraint.
Apply only the missing hunks to an existing patched tree. Run
`ninja -C .tools/llvm-ce/out llc`, `compiler/core.sh`, `source env.sh` and
`cargo ce selftest`. This Mac already has the updated tools.

Ordinary dependencies contribute only referenced symbols. When alloc is
present, the linker resolves the dependency graph before internalization
because liballoc calls back into the global allocator's shims. The heap
feature delegates to CEdev malloc and free. Explicit alignment above one
byte uses a padded block with the original pointer stored before the payload.

The pre-LTO pass replaces SDK prints of complete, constant, nonempty
strings up to 32 bytes with a direct TI-OS call. Embedded zeroes, longer
strings and dynamic data go through the byte loop in [rt/print.s](rt/print.s). The post-LTO
pass counts down in a byte for private zero-based unit-step loops with
an exclusive bound up to 255. It also shares the length test of guarded
single-block 24-bit reductions with one escaping accumulator. Each pass
verifies the resulting LLVM module. Generic Rust integer semantics and
the target ABI are unchanged.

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
| `llvm.trap` lowered to `rst 0` | Every failed bounds check, `unwrap` of `None` or overflow rebooted the calculator; patching the assembly afterwards pushed short `jr` branches out of range | `-z80-trap-call=ferrisce_trap` (passed by ferrisce-ld) emits a call that branch selection sizes correctly; [rt/trap.s](rt/trap.s) passes the address to the panic screen |
| Rust's target CPU is `generic` | No eZ80 instructions such as `lea` register copies; each copy went through `push`/`pop` (about 28 cycles) | ce-opt sets `target-cpu="ez80"` on every function, as CEdev C does |
| Calls to TI-OS routines CEdev declares `__tiflags__` | They need IY to point at the OS flags; Rust used the C convention, where IY is scratch, so a program that kept a value in IY corrupted the home screen | ce-opt gives those declarations and calls the TI-flags convention, which loads IY before the call |
| `opt-level = "z"` marks every function `minsize` | Loop rotation stays off, so loop idioms never became `memset` or `memcpy` (byte loops in span fills and `extend_from_slice`) | ce-opt hides `minsize` from `opt`, which runs with `-enable-loop-header-duplication`, and restores it for `llc` |
| Bounds checks the optimizer cannot remove | A check on `a[j - gap]` in a down-counting loop, or on an index the same function already used on a fixed-size global | ce-opt removes a check when a dominating access, guard or loop-entry test proves the index is in range |
| Frame slots placed in creation order | Hot scalars beyond IX's ±127 reach cost a six-instruction sequence per access | `Z80FrameLowering::orderFrameObjects` puts the most-used slots (weighted by loop depth) nearest IX; a `TargetFrameLowering::allocateLocalStackBlockLast` hook in PrologEpilogInserter places large local arrays after them |
| Rotated loops with an inferred 32-bit counter | The CRC-8 loop used 32-bit compare and add helpers once loops were rotated | ce-opt narrows a private counter in a bottom-tested loop to an 8-bit down count |
| InstCombine widens a byte shift that feeds an index (`(b >> 4) as usize`) | A 24-bit `__ishru` call, pulling a 65-byte helper into programs that only shift bytes | Pre-legalizer combine `narrow_lshr_zext`: shift the byte, then zero-extend |
| No `isLegalAddressingMode` for Z80 | Loop strength reduction kept an extra pointer live in sort's inner loop | A global plus a doubled index counts as one address (`ld de, sym; add hl, hl; add hl, de`) |
| Scratch push in frame index elimination | `-verify-machineinstrs` rejected a push of a register that was not live | Mark the push `undef` when nothing later reads the register |
| Empty register-only helper frame inside an outgoing call | Machine verifier rejected nested frame markers during argument legalization | Omit the redundant inner setup and teardown after confirming all stack adjustments are zero |

## Coverage and boundaries

`cargo ce selftest` requires at least 740 non-generic core functions and
zero compilation failures. It enables `llc -verify-machineinstrs` on the
native apps. Tests cover instantiated generics and selected runtime cases.
The per-function compilation check alone cannot establish runtime correctness.
Proc-macro crates cannot be built for eZ80.
