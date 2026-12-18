//! The 320x240 RGB565 LCD framebuffer TI-OS uses by default.
pub const WIDTH: usize = 320;
pub const HEIGHT: usize = 240;
const RAM: *mut u16 = 0xD4_0000 as *mut u16;

/// Pack 8-bit channels into RGB565.
pub const fn rgb(r: u8, g: u8, b: u8) -> u16 {
    ((r as u16 >> 3) << 11) | ((g as u16 >> 2) << 5) | (b as u16 >> 3)
}

/// The visible framebuffer in 16-bit mode.
///
/// # Safety
/// Only one mutable view may exist, and the LCD must be in TI-OS's default
/// 16 bpp mode (not inside a GraphX session).
pub unsafe fn framebuffer() -> &'static mut [u16; WIDTH * HEIGHT] {
    &mut *(RAM as *mut [u16; WIDTH * HEIGHT])
}

/// Fill a clipped rectangle.
pub fn fill_rect(fb: &mut [u16; WIDTH * HEIGHT], x: usize, y: usize, w: usize, h: usize, color: u16) {
    if x >= WIDTH || y >= HEIGHT {
        return;
    }
    let w = w.min(WIDTH - x);
    for row in fb[y * WIDTH..].chunks_exact_mut(WIDTH).take(h.min(HEIGHT - y)) {
        row[x..x + w].fill(color);
    }
}
