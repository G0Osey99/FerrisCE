# FerrisCE 0.4 native slice benchmark

Run `source ./env.sh` and `cargo ce native bench`. Three CEmu boots per
program on the personal ROM gave the following cycles for one 32-byte sum.
All three runs agreed for each implementation.

| Implementation | Cycles | Relative to direct C |
| --- | ---: | ---: |
| C pointer loop | 10,378 | 1.00× |
| Native Rust slice iterator | 11,504 | 1.11× |
| Rust through the 0.3 checked accessor | 28,175 | 2.71× |

Native Rust used 59.2% fewer cycles than the bridge and 10.9% more than C.
Both native routines run inside FERRIS.8xp. The benchmark checks that the
pointer and length on the emulated stack match. Both return 4,254 for 31
bytes of 129 and one byte of 255. A second Rust call exercises a stack array
and is excluded from timing. RUSTCRC uses identical data in its own buffer.
The earlier ce_sum C benchmark below includes range validation and a different
calling convention. The fixtures are small and code layout can affect timing.
See build/native/bench.json and build/{native,rust}/compare-*.log.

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
