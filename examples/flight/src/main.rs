//! A GraphX scene drawn entirely from Rust. Hold Enter to leave.
#![no_std]
#![no_main]

use ferrisce::gfx::Gfx;
use ferrisce::keypad;

ferrisce::entry!(run);

const PALETTE: [u16; 10] = [
    0x0864, 0x192b, 0x390f, 0x79d1, 0xeb0d, 0xfc8b, 0xff2e, 0xf7bd, 0x26fd, 0x18c8,
];

fn run() -> u8 {
    let mut g = Gfx::begin();
    g.set_palette(&PALETTE, 0);
    g.set_text_colors(7, 0, 0);
    g.draw_to_buffer();
    let mut armed = false;
    for frame in (0u8..=255).cycle() {
        g.wait();
        g.fill_screen(0);
        draw(&mut g, frame);
        g.swap();
        let enter = keypad::scan().is_down(keypad::ENTER);
        if !enter {
            armed = true;
        } else if armed {
            break;
        }
    }
    0
}

fn rect(g: &mut Gfx, x: i32, y: i32, w: i32, h: i32, color: u8) {
    g.set_color(color);
    g.fill_rect(x, y, w, h);
}

fn text(g: &mut Gfx, x: i32, y: i32, scale: u8, color: u8, bytes: &[u8]) {
    g.set_text_colors(color, 0, 0);
    g.set_text_scale(scale, scale);
    g.text(x, y, bytes);
}

fn draw(g: &mut Gfx, t: u8) {
    rect(g, 0, 80, 320, 76, 1);
    rect(g, 0, 111, 320, 45, 2);
    rect(g, 0, 129, 320, 27, 3);
    rect(g, 0, 141, 320, 15, 4);
    // Sun and its horizontal gaps.
    for (x, y, w, h) in [(214, 85, 32, 65), (204, 89, 52, 60), (197, 96, 66, 52), (192, 105, 76, 43), (190, 115, 80, 32)] {
        rect(g, x, y, w, h, 6);
    }
    rect(g, 190, 123, 80, 2, 2);
    rect(g, 190, 132, 80, 3, 3);
    rect(g, 190, 141, 80, 4, 4);
    for i in 0u8..30 {
        let x = (i as i32 * 83 + 200) & 255;
        let y = 6 + (i.wrapping_mul(7) & 63) as i32;
        if x > 154 || y > 58 {
            rect(g, x, y, 2, 1, 7);
        }
    }
    for i in 0u8..42 {
        let x = i as i32 * 8;
        let h = (i.wrapping_mul(13) & 31) as i32 + 9;
        rect(g, x, 182 - h, 8, h, 1);
        let h = (i.wrapping_mul(23) & 15) as i32 + 8;
        rect(g, x, 190 - h, 8, h, 9);
    }
    rect(g, 0, 190, 320, 50, 0);
    for i in 0u8..5 {
        let x = (i as i32 * 53 + 255 - t as i32) & 255;
        rect(g, x, 194 + 3 * i as i32, 24, 1, 2);
    }
    // A small plane crosses the sky. Its contrail wraps with the frame counter.
    let x = 20 + t as i32;
    let y = 88 + (t >> 4) as i32;
    rect(g, x - 20, y + 6, 36, 1, 8);
    rect(g, x, y, 5, 9, 4);
    rect(g, x + 3, y + 4, 22, 6, 7);
    rect(g, x + 25, y + 6, 5, 3, 7);
    rect(g, x + 18, y + 4, 6, 3, 8);
    rect(g, x + 9, y + 8, 8, 5, 5);
    rect(g, x + 7, y + 12, 6, 3, 4);
    text(g, 16, 17, 3, 7, b"FERRIS");
    text(g, 18, 48, 1, 8, b"CE  /  RUST 0.5");
    text(g, 16, 218, 1, 7, b"FLIGHT 05");
    text(g, 222, 218, 1, 8, b"ENTER EXIT");
}
