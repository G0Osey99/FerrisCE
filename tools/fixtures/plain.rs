#![no_std]
#![no_main]

use ferrisce::os;
ferrisce::entry!(run);

fn run() -> u8 {
    os::clear_home();
    os::print("Hello from Rust!");
    os::new_line();
    os::print("usize is 24 bits");
    os::wait_key();
    0
}
