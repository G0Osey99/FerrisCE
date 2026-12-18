//! FerrisCE 128-bit integer tests (DEVWIDE). i128 code is large on eZ80, so
//! these get their own program instead of joining DEVTEST.
#![cfg_attr(target_arch = "ez80", no_std, no_main)]

mod wide;

#[cfg(target_arch = "ez80")]
ferrisce::entry!(run);

#[cfg(target_arch = "ez80")]
fn run() -> u8 {
    ferrisce::testing::run(wide::TESTS, wide::VALUES)
}

#[cfg(not(target_arch = "ez80"))]
fn main() {
    ferrisce::testing::host_main(wide::TESTS.iter(), wide::VALUES.iter());
}
