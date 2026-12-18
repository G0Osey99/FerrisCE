//! TI-OS home screen, keys and timing through CEdev's libce.
use core::ffi::{c_char, c_uint};
use core::fmt;

extern "C" {
    fn os_ClrLCD();
    fn os_HomeUp();
    fn os_DrawStatusBar();
    fn os_PutStrFull(string: *const c_char) -> c_uint;
    fn os_NewLine();
    fn os_SetCursorPos(row: u8, col: u8);
    fn os_GetCSC() -> u8;
    fn os_DisableCursor();
    fn os_EnableCursor();
    fn delay(msec: u16);
}

/// Clear the home screen, move the cursor home and redraw the status bar.
pub fn clear_home() {
    unsafe {
        os_ClrLCD();
        os_HomeUp();
        os_DrawStatusBar();
    }
}

/// Print text at the cursor, wrapping at the screen edge. Bytes are TI font
/// codes, which match ASCII for printable characters. Zero bytes are skipped.
// The pre-LTO optimizer recognizes this SDK entry for single-chunk literals.
#[export_name = "__ferrisce_print_str"]
#[inline(never)]
pub fn print(text: &str) {
    print_bytes(text.as_bytes())
}

/// Print raw TI font bytes.
pub fn print_bytes(bytes: &[u8]) {
    let mut chunk = [0u8; 33];
    let mut n = 0;
    for &b in bytes {
        if b == 0 {
            continue;
        }
        chunk[n] = b;
        n += 1;
        if n == chunk.len() - 1 {
            flush(&mut chunk, &mut n);
        }
    }
    flush(&mut chunk, &mut n);
}

fn flush(chunk: &mut [u8; 33], n: &mut usize) {
    if *n > 0 {
        chunk[*n] = 0;
        unsafe { os_PutStrFull(chunk.as_ptr() as *const c_char) };
        *n = 0;
    }
}

/// Move the cursor to the start of the next line.
pub fn new_line() {
    unsafe { os_NewLine() }
}

/// Place the text cursor. The home screen has 10 rows and 26 columns.
pub fn set_cursor(row: u8, col: u8) {
    unsafe { os_SetCursorPos(row, col) }
}

pub fn show_cursor(on: bool) {
    unsafe {
        if on { os_EnableCursor() } else { os_DisableCursor() }
    }
}

/// The scan code of a key pressed since the last call, or zero. See [sk].
pub fn get_csc() -> u8 {
    unsafe { os_GetCSC() }
}

/// Block until a key is pressed and return its scan code.
pub fn wait_key() -> u8 {
    loop {
        let key = get_csc();
        if key != 0 {
            return key;
        }
    }
}

/// Busy-wait for a number of milliseconds.
pub fn delay_ms(ms: u16) {
    unsafe { delay(ms) }
}

/// Home screen writer for core::fmt, e.g. `write!(Home, "{n}")`.
pub struct Home;

impl fmt::Write for Home {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        print(s);
        Ok(())
    }
}

/// Scan codes returned by [get_csc] (CEdev ti/getcsc.h).
pub mod sk {
    pub const DOWN: u8 = 0x01;
    pub const LEFT: u8 = 0x02;
    pub const RIGHT: u8 = 0x03;
    pub const UP: u8 = 0x04;
    pub const ENTER: u8 = 0x09;
    pub const ADD: u8 = 0x0A;
    pub const SUB: u8 = 0x0B;
    pub const MUL: u8 = 0x0C;
    pub const DIV: u8 = 0x0D;
    pub const CLEAR: u8 = 0x0F;
    pub const ALPHA: u8 = 0x30;
    pub const SECOND: u8 = 0x36;
    pub const MODE: u8 = 0x37;
    pub const DEL: u8 = 0x38;
    pub const NUM: [u8; 10] = [0x21, 0x22, 0x1A, 0x12, 0x23, 0x1B, 0x13, 0x24, 0x1C, 0x14];
}
