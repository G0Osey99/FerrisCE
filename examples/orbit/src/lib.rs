#![no_std]
#![cfg(not(test))]

use ferrisce::{
    graphics::{pixel, read, rect, sprite},
    keyboard, Buffer,
};

#[no_mangle]
pub extern "C" fn ce_main() -> u8 {
    let Some(a) = Buffer::new(4000, 8) else {
        return 1;
    };
    let Some(b) = Buffer::new(4002, 8) else {
        return 2;
    };
    if !a.fill(0x44)
        || !a.set(0, 0xaa)
        || !b.copy_from(a)
        || b.get(0) != Some(0xaa)
        || b.get(2) != Some(0x44)
        || b.get(8).is_some()
        || b.set(8, 5)
    {
        return 3;
    }
    rect(318, 238, 65535, 65535, 0x7777);
    pixel(319, 239, 0x1234);
    pixel(320, 239, 0);
    if read(318, 238) != Some(0x7777) || read(319, 239) != Some(0x1234) || read(320, 239).is_some()
    {
        return 4;
    }
    a.set(0, 0x18);
    a.set(1, 0x3c);
    a.set(2, 0x3c);
    a.set(3, 0x66);
    a.set(4, 0x66);
    a.set(5, 0xff);
    a.set(6, 0xff);
    a.set(7, 0x81);
    0
}

#[no_mangle]
pub extern "C" fn ce_wait() {
    let Some(ship) = Buffer::new(4000, 8) else {
        return;
    };
    rect(0, 0, 320, 240, 0x10c4);
    rect(0, 128, 320, 112, 0x296b);
    rect(0, 150, 320, 90, 0x6172);
    rect(0, 167, 320, 73, 0xaa54);
    rect(0, 179, 320, 61, 0xf350);
    rect(0, 190, 320, 50, 0xfcae);
    for i in 0u16..37 {
        let x = (i * 137 + 13) % 316;
        let y = (i * 43 + 7) % 120;
        if x < 110 || x > 210 {
            pixel(x, y, 0xffff);
        }
    }
    for i in 0u16..8 {
        let x = (i * 83 + 23) % 310;
        let y = (i * 31 + 22) % 108;
        if x < 105 || x > 210 {
            rect(x, y + 2, 5, 1, 0xffff);
            rect(x + 2, y, 1, 5, 0xffff);
        }
    }
    // Stepped sun and silhouettes.
    rect(218, 141, 32, 60, 0xff50);
    rect(210, 145, 48, 56, 0xff50);
    rect(204, 151, 60, 50, 0xff50);
    rect(200, 159, 68, 42, 0xff50);
    rect(198, 167, 72, 32, 0xff50);
    rect(198, 179, 72, 3, 0xf350);
    rect(198, 189, 72, 5, 0xf350);
    for i in 0u16..40 {
        let h = (i * 13) % 32 + 19;
        rect(i * 8, 240 - h, 8, h, 0x296b);
        let h = (i * 17) % 25 + 12;
        rect(i * 8, 240 - h, 8, h, 0x10c4);
        pixel(i * 8 + 4, 244 - h, 0xff50);
    }
    while keyboard::held(6) & 1 != 0 {}
    let mut last = 255u8;
    loop {
        let keys = keyboard::arrows();
        if keys != last {
            last = keys;
            rect(106, 10, 104, 118, 0x10c4);
            let x = if keys & keyboard::RIGHT != 0 {
                154
            } else if keys & keyboard::LEFT != 0 {
                114
            } else {
                134
            };
            let y = if keys & keyboard::UP != 0 {
                17
            } else if keys & keyboard::DOWN != 0 {
                60
            } else {
                38
            };
            rect(x + 19, y + 42, 10, 19, 0xfa86);
            rect(x + 21, y + 42, 6, 12, 0xff50);
            sprite(x, y, ship, 6, 0xffff);
            rect(x + 18, y + 18, 12, 12, 0x05bf);
            rect(x + 20, y + 19, 4, 4, 0xffff);
        }
        if keyboard::held(6) & 1 != 0 {
            break;
        }
    }
}
