#![no_std]
#![no_main]

use core::fmt::Write;
use ferrisce::os;

ferrisce::entry!(run);

/// Return zero for success. cargo ce test checks the status in CEmu.
fn run() -> u8 {
    os::clear_home();
    os::print("Hello from Rust!");
    os::new_line();
    let _ = write!(os::Home, "usize is {} bits", usize::BITS);
    os::wait_key();
    0
}
