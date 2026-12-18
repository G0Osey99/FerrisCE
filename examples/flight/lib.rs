#![no_std]
#[path = "../../ferrisce/src/frame.rs"]
mod frame;
use frame::{rect, text};

#[no_mangle]
pub extern "C" fn draw_frame(t: u8) {
    rect(0, 80, 320, 76, 1);
    rect(0, 111, 320, 45, 2);
    rect(0, 129, 320, 27, 3);
    rect(0, 141, 320, 15, 4);
    // Sun and its horizontal gaps.
    rect(214, 85, 32, 65, 6);
    rect(204, 89, 52, 60, 6);
    rect(197, 96, 66, 52, 6);
    rect(192, 105, 76, 43, 6);
    rect(190, 115, 80, 32, 6);
    rect(190, 123, 80, 2, 2);
    rect(190, 132, 80, 3, 3);
    rect(190, 141, 80, 4, 4);
    for i in 0u8..30 {
        let x = (i as u16 * 83 + 200) & 255;
        let y = 6 + (i.wrapping_mul(7) & 63);
        if x > 154 || y > 58 {
            rect(x, y, 2, 1, 7);
        }
    }
    for i in 0u8..42 {
        let x = i as u16 * 8;
        let h = (i.wrapping_mul(13) & 31) + 9;
        rect(x, 182 - h, 8, h, 1);
        let h = (i.wrapping_mul(23) & 15) + 8;
        rect(x, 190 - h, 8, h, 9);
    }
    rect(0, 190, 320, 50, 0);
    for i in 0u8..5 {
        let x = (i as u16 * 53 + 255 - t as u16) & 255;
        rect(x, 194 + 3 * i, 24, 1, 2);
    }
    // A small plane crosses the sky. Its contrail wraps with the frame counter.
    let x = 20 + t as u16;
    let y = 88 + (t >> 4);
    rect(x - 20, y + 6, 36, 1, 8);
    rect(x, y, 5, 9, 4);
    rect(x + 3, y + 4, 22, 6, 7);
    rect(x + 25, y + 6, 5, 3, 7);
    rect(x + 18, y + 4, 6, 3, 8);
    rect(x + 9, y + 8, 8, 5, 5);
    rect(x + 7, y + 12, 6, 3, 4);
    text(16, 17, 3, 7, b"FERRIS");
    text(18, 48, 1, 8, b"CE  /  NATIVE 24");
    text(16, 218, 1, 7, b"FLIGHT 04");
    text(222, 218, 1, 8, b"ENTER EXIT");
}
