#![no_std]
#![no_main]

use ferrisce::os;
ferrisce::entry!(run);

#[inline(never)]
#[no_mangle]
pub extern "C" fn crc_step(mut crc: u8, byte: u8) -> u8 {
    crc ^= byte;
    // Deliberately leave the counter type inferred.
    for _ in 0..8 {
        crc = (crc << 1) ^ if crc & 128 != 0 { 7 } else { 0 };
    }
    crc
}

fn run() -> u8 {
    let mut crc = 0;
    for &byte in b"123456789" {
        crc = crc_step(crc, byte);
    }
    os::clear_home();
    os::print(if crc == 244 { "CRC PASS" } else { "CRC FAIL" });
    os::wait_key();
    (crc != 244) as u8
}
