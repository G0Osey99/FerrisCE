#![no_std]

// CRC-8/SMBUS, polynomial 0x07, initial value 0.
#[no_mangle]
#[inline(never)]
pub extern "C" fn crc_step(mut crc: u8, byte: u8) -> u8 {
    crc ^= byte;
    for _ in 0u8..8 {
        crc = (crc << 1) ^ if crc & 0x80 != 0 { 7 } else { 0 };
    }
    crc
}

#[cfg(test)]
mod tests {
    use super::crc_step;

    #[test]
    fn check_value() {
        let mut crc = 0;
        for byte in b"123456789" {
            crc = crc_step(crc, *byte);
        }
        assert_eq!(crc, 0xf4);
    }

    #[test]
    fn all_inputs_match_polynomial_division() {
        for crc in 0..=255u8 {
            for byte in 0..=255u8 {
                let mut dividend = u16::from(crc ^ byte) << 8;
                for bit in (0..8).rev() {
                    if dividend & (0x100 << bit) != 0 {
                        dividend ^= 0x107 << bit;
                    }
                }
                assert_eq!(crc_step(crc, byte), dividend as u8);
            }
        }
    }
}

#[no_mangle]
#[inline(never)]
pub extern "C" fn mix16(x: u16, y: u16) -> u16 {
    x.wrapping_add(y) ^ (x >> 3)
}

#[no_mangle]
#[inline(never)]
pub extern "C" fn mix32(x: u32, y: u32) -> u32 {
    x.wrapping_add(y) ^ (x >> 7)
}

ferrisce::app!(run);

#[cfg(not(test))]
#[inline(always)]
fn run() -> u8 {
    use ferrisce::display::{clear, put};
    clear();
    put(b'R');
    put(b'u');
    put(b's');
    put(b't');
    put(b' ');
    put(b'C');
    put(b'R');
    put(b'C');
    put(b'-');
    put(b'8');
    let mut crc = 0;
    for byte in b'1'..=b'9' {
        crc = crc_step(crc, byte);
    }
    let ok = crc == 0xf4
        && mix16(0xffff, 2) == 0x1ffe
        && mix32(0xffffffff, 2) == 0x01fffffe
        && mix16(0x8001, 0x0123) == 0x9124
        && mix32(0x80000000, 0x12345678) == 0x93345678
        && memory_check();
    (!ok) as u8
}

#[cfg(not(test))]
#[inline(always)]
fn memory_check() -> bool {
    use ferrisce::scratch::{base, read, write};
    let Some(start) = base() else { return false };
    let Some(last) = start.offset(4095) else {
        return false;
    };
    let Some(outside) = start.offset(4096) else {
        return false;
    };
    let Some(block) = ferrisce::Buffer::new(300, 32) else {
        return false;
    };
    if !block.fill(0x81)
        || !block.set(31, 0xff)
        || buffer_sum(300, 32) != 4254
        || block.sum() != 4254
    {
        return false;
    }
    write(start, 0x55)
        && write(last, 0xff)
        && !write(outside, 1)
        && read(outside).is_none()
        && read(last) == Some(0xff)
        && read(start) == Some(0x55)
}

// Measure the Rust loop with checked byte access against a single native pass.
#[cfg(not(test))]
#[no_mangle]
#[inline(never)]
pub extern "C" fn buffer_sum(start: u16, len: u16) -> u32 {
    let Some(view) = ferrisce::Buffer::new(start, len) else {
        return u32::MAX;
    };
    let mut sum = 0u32;
    for i in 0..len {
        let Some(byte) = view.get(i) else {
            return u32::MAX;
        };
        sum += byte as u32;
    }
    sum
}
