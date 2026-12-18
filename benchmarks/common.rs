// Shared by every benchmark: show the checksum after the timed workload,
// wait for a key and return nonzero on a mismatch. On the host, print it.
#[cfg(target_arch = "ez80")]
pub fn report(sum: u32, expected: u32) -> u8 {
    use ferrisce::os;
    let mut digits = [0u8; 10];
    let mut i = digits.len();
    let mut v = sum;
    loop {
        i -= 1;
        digits[i] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 { break; }
    }
    os::clear_home();
    os::print("CHECK ");
    os::print_bytes(&digits[i..]);
    os::new_line();
    os::print(if sum == expected { "OK" } else { "BAD" });
    os::wait_key();
    (sum != expected) as u8
}

#[cfg(not(target_arch = "ez80"))]
pub fn report(sum: u32, expected: u32) -> u8 {
    extern crate std;
    std::println!("CHECK {sum} {}", if sum == expected { "OK" } else { "BAD" });
    (sum != expected) as u8
}

/// The C programs use the same generator.
pub fn lcg(seed: &mut u32) -> u32 {
    *seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
    *seed >> 16
}
