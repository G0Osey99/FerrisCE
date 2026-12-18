//! FerrisCE float tests (DEVFLOAT). Float formatting and parsing are large
//! on eZ80 (about 90 KB with soft-float), so they get their own program.
#![cfg_attr(target_arch = "ez80", no_std, no_main)]

mod floats;
mod math;

#[cfg(target_arch = "ez80")]
ferrisce::entry!(run);

#[cfg(target_arch = "ez80")]
fn run() -> u8 {
    ferrisce::testing::run_iter(floats::TESTS.iter().chain(math::TESTS), floats::VALUES.iter())
}

#[cfg(not(target_arch = "ez80"))]
fn main() {
    ferrisce::testing::host_main(floats::TESTS.iter().chain(math::TESTS), floats::VALUES.iter());
}
