#![no_std]
use core::fmt::{self, Write};

struct Buffer([u8; 24], usize);
impl Write for Buffer {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let end = self.1.checked_add(text.len()).ok_or(fmt::Error)?;
        self.0.get_mut(self.1..end).ok_or(fmt::Error)?.copy_from_slice(text.as_bytes());
        self.1 = end;
        Ok(())
    }
}

/// Safety: p points to len initialized bytes for the duration of this call.
#[no_mangle]
pub unsafe extern "C" fn core_check(p: *const u8, len: usize, top: usize, low: isize, shift: usize) -> u8 {
    if top.checked_add(1).is_some() || top.wrapping_add(2) != 1 { return 1; }
    if low.checked_sub(1).is_some() || low.wrapping_neg() != isize::MIN { return 2; }
    if (low >> 23) != -1 || top.wrapping_shr(shift as u32) != 65535 { return 3; }
    if 1usize.wrapping_shl(shift as u32) != 256 || low.to_be_bytes() != [128, 0, 0] { return 4; }
    let bytes = core::slice::from_raw_parts(p, len);
    if core::str::from_utf8(bytes).err().map(|e| e.valid_up_to()) != Some(15) { return 5; }
    let Ok(text) = core::str::from_utf8(&bytes[..15]) else { return 6 };
    let Some((number, word)) = text.split_once(':') else { return 7 };
    if number.parse::<usize>() != Ok(top) || word != "Rusté" { return 8; }
    let mut buf = Buffer([0; 24], 0);
    if write!(buf, "{top}:{low}").is_err() || &buf.0[..buf.1] != b"16777215:-8388608" { return 9; }
    0
}
