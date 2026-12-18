// Render the result outside the timed function. Both programs use the
// default TI-OS RGB565 display and leave it on Enter.
use ferrisce::{lcd, os};

pub fn show(image: &[u8], width: usize, scale: usize) {
    os::clear_home();
    let fb = unsafe { lcd::framebuffer() };
    let x0 = (lcd::WIDTH - width * scale) / 2;
    for (y, row) in image.chunks_exact(width).enumerate() {
        for (x, &v) in row.iter().enumerate() {
            lcd::fill_rect(fb, x0 + x * scale, 32 + y * scale, scale, scale, lcd::rgb(v, v, v));
        }
    }
    os::wait_key();
}

pub fn checksum(image: &[u8]) -> u16 {
    image.iter().fold(0u16, |h, &x| h.wrapping_mul(33).wrapping_add(x as u16))
}
