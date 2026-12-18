#![no_std]

ferrisce::app!(run);

#[cfg(not(test))]
#[inline(always)]
fn run() -> u8 {
    use ferrisce::display::{clear, put};
    clear();
    put(b'H');
    put(b'i');
    // The runtime prints PASS for zero, FAIL otherwise, then waits for a key.
    0
}
