//! The native SDK (ferrisce::os, keypad, lcd, gfx) and the 0.4 native
//! fixtures (FERRIS, CORETEST), run against TI-OS and its libraries.
use core::fmt::{self, Write};
use core::hint::black_box as bb;
use ferrisce::testing::Test;
use ferrisce::{check, gfx, keypad, lcd, os};

pub const TESTS: &[Test] = ferrisce::tests![native_sum_vs_c, core_check, home_screen, keypad_idle, lcd_framebuffer, graphx];

extern "C" {
    fn c_sum(p: *const u8, len: usize) -> u32;
}

#[inline(never)]
#[no_mangle]
pub extern "C" fn native_sum(p: *const u8, len: usize) -> u32 {
    unsafe { core::slice::from_raw_parts(p, len) }.iter().map(|&b| b as u32).sum()
}

fn native_sum_vs_c() -> Result<(), u32> {
    let mut bytes = [bb(129u8); 32];
    bytes[31] = 255;
    let len = bb(bytes.len());
    check!(native_sum(bytes.as_ptr(), len) == 4254);
    check!(unsafe { c_sum(bytes.as_ptr(), len) } == 4254);
    let seed = bb(129usize);
    check!(0xffffffusize.wrapping_add(seed) == 128);
    check!(seed << 8 == 0x8100 && seed.swap_bytes() == 0x810000 && seed.wrapping_shl(32) == 0x8100);
    Ok(())
}

struct Buffer([u8; 24], usize);
impl Write for Buffer {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let end = self.1.checked_add(text.len()).ok_or(fmt::Error)?;
        self.0.get_mut(self.1..end).ok_or(fmt::Error)?.copy_from_slice(text.as_bytes());
        self.1 = end;
        Ok(())
    }
}

/// The 0.4 CORETEST kernel, which crashed the backend before 0.5.
fn core_check() -> Result<(), u32> {
    let (top, low, shift) = (bb(0xffffffusize), bb(isize::MIN), bb(32u32));
    let bytes = bb(b"16777215:Rust\xC3\xA9\xFF");
    check!(top.checked_add(1).is_none() && top.wrapping_add(2) == 1);
    check!(low.checked_sub(1).is_none() && low.wrapping_neg() == isize::MIN);
    check!(low >> 23 == -1 && top.wrapping_shr(shift) == 65535);
    check!(1usize.wrapping_shl(shift) == 256 && low.to_be_bytes() == [128, 0, 0]);
    check!(core::str::from_utf8(bytes).err().map(|e| e.valid_up_to()) == Some(15));
    let Ok(text) = core::str::from_utf8(&bytes[..15]) else { return Err(line!()) };
    let Some((number, word)) = text.split_once(':') else { return Err(line!()) };
    check!(number.parse::<usize>() == Ok(top) && word == "Rusté");
    let mut buf = Buffer([0; 24], 0);
    check!(write!(buf, "{top}:{low}").is_ok() && &buf.0[..buf.1] == b"16777215:-8388608");
    Ok(())
}

fn home_screen() -> Result<(), u32> {
    os::clear_home();
    os::set_cursor(0, 0);
    os::print("FerrisCE device tests");
    os::new_line();
    check!(write!(os::Home, "{} bit usize", usize::BITS).is_ok());
    check!(os::get_csc() == 0);
    Ok(())
}

fn keypad_idle() -> Result<(), u32> {
    let keys = keypad::scan();
    check!(!keys.any());
    check!(!keys.is_down(keypad::ENTER) && !keys.is_down(keypad::CLEAR));
    keypad::reset();
    Ok(())
}

fn lcd_framebuffer() -> Result<(), u32> {
    check!(lcd::rgb(255, 255, 255) == 0xffff && lcd::rgb(255, 0, 0) == 0xf800 && lcd::rgb(0, 4, 0) == 0x20);
    let fb = unsafe { lcd::framebuffer() };
    let saved = fb[lcd::WIDTH * 200 + 10];
    lcd::fill_rect(fb, 10, 200, 20, 3, 0x1234);
    lcd::fill_rect(fb, 318, 238, 50, 50, 0x4321);
    check!(fb[lcd::WIDTH * 200 + 10] == 0x1234 && fb[lcd::WIDTH * 202 + 29] == 0x1234);
    check!(fb[lcd::WIDTH * 203 + 10] != 0x1234 || saved == 0x1234);
    check!(fb[lcd::WIDTH * 239 + 319] == 0x4321 && fb[lcd::WIDTH * 237 + 319] != 0x4321);
    Ok(())
}

fn graphx() -> Result<(), u32> {
    let vram = 0xD4_0000 as *const u8;
    let mut g = gfx::Gfx::begin();
    g.draw_to_screen();
    g.fill_screen(7);
    g.set_color(42);
    g.fill_rect(10, 20, 5, 2);
    g.pixel(319, 239);
    let at = |x: usize, y: usize| unsafe { vram.add(y * 320 + x).read_volatile() };
    let ok = at(0, 0) == 7 && at(10, 20) == 42 && at(14, 21) == 42 && at(15, 21) == 7 && at(319, 239) == 42;
    drop(g);
    check!(ok);
    // TI-OS is back in 16 bpp mode.
    check!(unsafe { (0xE3_0018 as *const u8).read_volatile() } & 0x0E == 0x0C);
    Ok(())
}
