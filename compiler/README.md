# FerrisCE native compiler

The local Git checkout at `.tools/rustc-ce` tracks the compiler and core
subtrees of the verified Rust 1.83 source release on branch codex/ferrisce.
Commit 2b6905d contains the changes. [ferrisce.patch](ferrisce.patch) is
the same diff, checked against the baseline index. No remote fork is required.

## Build and test

This Mac already has a built compiler. From the SDK root run

```sh
source ./env.sh
cargo ce probe
cargo ce native test
cargo ce native bench
(cd examples/orbit && cargo ce native test)
python3 tests/scaffold.py
```

To recreate the local tools on Apple Silicon, first provide the Rust and
CEdev host packages in ../README.md. Install CMake, Ninja, Apple command
line tools, Python 3 and Git. Run `compiler/bootstrap.sh`. It downloads
and checks Rust 1.83.0 and CE LLVM ef28e9c54cd1333a6091ab2ffbd315b465fc5090,
applies the patch on initial extraction, builds the Z80-only LLVM shared
library, builds rustc with the llvm feature and produces the target sysroot.
The local tools and builds use about 13 GiB. Allow extra space for rebuilding.
Existing source directories are reused. For changes to rustc in this checkout
run `compiler/build-rustc.sh build --features llvm` and `compiler/core.sh`.
The executable wrapper is `compiler/rustc-ce`. It sets its own dynamic
library paths. The unmodified compiler stays installed alongside it.

## Scope

* The eZ80 ADL target has a three-byte data pointer, usize, isize and C int.
  A byte slice reference is six bytes. The backend emits GNU-style assembly
  directly. CEdev assembles it, links the C runtime and packages the program.
* Core builds as target metadata with encoded MIR. LLVM generates machine
  code for the functions used by these tests. This is a partial core port.
  No complete core archive, allocator, standard library or general panic
  runtime is supplied. CEdev provides the arithmetic and memory helpers.
  Untested intrinsics, non-inlined dependencies or unusual layouts can
  still fail to compile or link. Only pass tested scalar and pointer types
  through the C ABI. Avoid passing slices or structs directly to C.
* The CLI directly invokes the fork on src/lib.rs and the local ferrisce
  crate. It does not yet resolve arbitrary Cargo dependency graphs for eZ80.
* PTRTEST checks a high RAM pointer and its byte. FERRIS checks slice
  iteration, a local array, layout and arithmetic. The C harness owns
  startup and output. FLIGHT uses a Rust animation loop body with the
  GraphX font, palette and page swap managed by C. Its display test
  checks a stable title, movement in three frames and launcher return.
  GraphX and LibLoad were already present on the test ROM.
* Recreate the optional 10-second video with FFmpeg installed by running
  `FERRISCE_CAPTURE=1 cargo ce native test`. The 200 frames come from CEmu
  at 50 ms intervals. The result is build/flight/flight.mp4.
