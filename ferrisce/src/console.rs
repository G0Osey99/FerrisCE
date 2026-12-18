//! CEmu debug console. Bytes written to 0xFB0000 are buffered by the
//! emulator and printed when a zero byte arrives. On hardware the port is
//! unmapped, so keep console output to emulator builds and tests.
use core::fmt;

const PORT: *mut u8 = 0xFB_0000 as *mut u8;

#[inline(never)]
pub fn write(bytes: &[u8]) {
    for &b in bytes {
        // A zero byte would flush early. Substitute a visible marker.
        unsafe { PORT.write_volatile(if b == 0 { b'?' } else { b }) }
    }
}

/// Emit the buffered line.
#[inline(never)]
pub fn flush() {
    unsafe { PORT.write_volatile(0) }
}

pub struct Console;

impl fmt::Write for Console {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        write(s.as_bytes());
        Ok(())
    }
}

/// Write one unsigned number in lowercase hexadecimal without core::fmt.
pub fn hex(mut value: u64) {
    let mut digits = [0u8; 16];
    let mut i = digits.len();
    loop {
        i -= 1;
        digits[i] = b"0123456789abcdef"[(value & 15) as usize];
        value >>= 4;
        if value == 0 {
            break;
        }
    }
    write(&digits[i..]);
}

/// Write one unsigned number in decimal without core::fmt.
pub fn dec(mut value: u32) {
    let mut digits = [0u8; 10];
    let mut i = digits.len();
    loop {
        i -= 1;
        digits[i] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    write(&digits[i..]);
}

/// Print a formatted line on the CEmu debug console.
#[macro_export]
macro_rules! println {
    ($($arg:tt)*) => {{
        let _ = core::fmt::Write::write_fmt(&mut $crate::console::Console, format_args!($($arg)*));
        $crate::console::write(b"\n");
        $crate::console::flush();
    }};
}
