//! FerrisCE device tests. On eZ80 the tables run in CEmu (tools/device.py).
//! On the host, `cargo run` prints the differential values to compare.
#![cfg_attr(target_arch = "ez80", no_std, no_main)]

mod abi;
mod dispatch;
mod fmt;
mod ints;
#[cfg(target_arch = "ez80")]
mod sdk;
mod slices;
mod strs;

use ferrisce::testing::{Test, Value};

fn tests() -> impl Iterator<Item = &'static Test> {
    let native: &'static [Test] = {
        #[cfg(target_arch = "ez80")]
        { abi::c::TESTS }
        #[cfg(not(target_arch = "ez80"))]
        { &[] }
    };
    let sdk: &'static [Test] = {
        #[cfg(target_arch = "ez80")]
        { sdk::TESTS }
        #[cfg(not(target_arch = "ez80"))]
        { &[] }
    };
    [abi::TESTS, native, ints::TESTS, fmt::TESTS, strs::TESTS, slices::TESTS, dispatch::TESTS, sdk]
        .into_iter()
        .flatten()
}

fn values() -> impl Iterator<Item = &'static Value> {
    [abi::VALUES, ints::VALUES, fmt::VALUES, strs::VALUES, slices::VALUES, dispatch::VALUES]
        .into_iter()
        .flatten()
}

#[cfg(target_arch = "ez80")]
ferrisce::entry!(run);

#[cfg(target_arch = "ez80")]
fn run() -> u8 {
    ferrisce::testing::run_iter(tests(), values())
}

#[cfg(not(target_arch = "ez80"))]
fn main() {
    let mut failed = false;
    for t in tests() {
        let r = (t.run)();
        failed |= r.is_err();
        println!("FERRISCE-TEST {} {}", t.name, match r { Ok(()) => "ok".into(), Err(l) => format!("FAIL line {l}") });
    }
    for v in values() {
        println!("FERRISCE-VAL {} {:x}", v.name, (v.run)());
    }
    std::process::exit(failed as i32);
}
