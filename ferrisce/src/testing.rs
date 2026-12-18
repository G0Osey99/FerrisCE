//! On-device test runner. Results go to the CEmu debug console as
//! FERRISCE-TEST, FERRISCE-VAL and FERRISCE-DONE lines that
//! tools/device.py parses. The runner itself avoids core::fmt.
#[cfg(target_arch = "ez80")]
use crate::console::{dec, flush, hex, write};

/// A device assertion test. Err carries the failing source line.
pub struct Test {
    pub name: &'static str,
    pub run: fn() -> Result<(), u32>,
}

/// A differential value. The host computes the same function and the
/// results must match bit for bit.
pub struct Value {
    pub name: &'static str,
    pub run: fn() -> u64,
}

#[cfg(target_arch = "ez80")]
pub fn run(tests: &[Test], values: &[Value]) -> u8 {
    run_iter(tests.iter(), values.iter())
}

/// Run every test, print every value and the summary. Returns 1 on failure.
#[cfg(target_arch = "ez80")]
pub fn run_iter<'a>(
    tests: impl Iterator<Item = &'a Test>,
    values: impl Iterator<Item = &'a Value>,
) -> u8 {
    crate::stack::paint();
    let (mut pass, mut fail) = (0u32, 0u32);
    for test in tests {
        write(b"FERRISCE-TEST ");
        write(test.name.as_bytes());
        match (test.run)() {
            Ok(()) => {
                pass += 1;
                write(b" ok\n");
            }
            Err(line) => {
                fail += 1;
                write(b" FAIL line ");
                dec(line);
                write(b"\n");
            }
        }
        flush();
    }
    for value in values {
        write(b"FERRISCE-VAL ");
        write(value.name.as_bytes());
        write(b" ");
        hex((value.run)());
        write(b"\n");
        flush();
    }
    // Deepest stack use across the tests, then the usable total.
    write(b"FERRISCE-STACK ");
    dec(crate::stack::high_water().unwrap_or(0) as u32);
    write(b" ");
    dec(crate::stack::capacity() as u32);
    write(b"\n");
    flush();
    write(b"FERRISCE-DONE pass ");
    dec(pass);
    write(b" fail ");
    dec(fail);
    write(b"\n");
    flush();
    (fail != 0) as u8
}

/// Host counterpart of [run_iter]: print the same lines with std and exit
/// nonzero on failure. Requires a std host build of the test crate.
#[cfg(not(target_arch = "ez80"))]
pub fn host_main<'a>(tests: impl Iterator<Item = &'a Test>, values: impl Iterator<Item = &'a Value>) -> ! {
    extern crate std;
    use std::println;
    let mut failed = false;
    for t in tests {
        match (t.run)() {
            Ok(()) => println!("FERRISCE-TEST {} ok", t.name),
            Err(line) => {
                failed = true;
                println!("FERRISCE-TEST {} FAIL line {line}", t.name)
            }
        }
    }
    for v in values {
        println!("FERRISCE-VAL {} {:x}", v.name, (v.run)());
    }
    std::process::exit(failed as i32)
}

/// Return Err(line) from a test when the condition is false.
#[macro_export]
macro_rules! check {
    ($cond:expr) => {
        if !$cond {
            return Err(line!());
        }
    };
}

/// Build a test table from function names.
#[macro_export]
macro_rules! tests {
    ($($name:ident),* $(,)?) => {
        &[$($crate::testing::Test { name: stringify!($name), run: $name }),*]
    };
}

/// Build a differential value table from function names.
#[macro_export]
macro_rules! values {
    ($($name:ident),* $(,)?) => {
        &[$($crate::testing::Value { name: stringify!($name), run: $name }),*]
    };
}
