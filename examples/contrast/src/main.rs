//! Histogram equalization of a reproducible low-contrast 96 by 64 image.
#![no_std]
#![no_main]
use ferrisce::memory::try_zeroed_array;
#[path = "../../display.rs"]
mod display;

const W: usize = 96;
const H: usize = 64;
const N: usize = W * H;
ferrisce::entry!(run);

#[inline(never)]
#[no_mangle]
fn workload(image: &mut [u8; N]) -> u16 {
    let Some(mut histogram) = try_zeroed_array::<u16, 256>() else { return 0 };
    // x*(y+7) + 13*y modulo 64. Only the low six bits matter.
    for y in 0..H {
        let step = y as u8 + 7;
        let mut value = (y as u8).wrapping_mul(13);
        for x in 0..W {
            let v = 48 + (value & 63);
            image[y * W + x] = v;
            histogram[v as usize] += 1;
            value = value.wrapping_add(step);
        }
    }
    let mut total = 0usize;
    for bin in &mut *histogram {
        total += *bin as usize;
        *bin = (total * 255 / N) as u16;
    }
    for pixel in &mut *image {
        *pixel = histogram[*pixel as usize] as u8;
    }
    display::checksum(image)
}

fn run() -> u8 {
    let Some(mut pixels) = try_zeroed_array::<u8, N>() else { return 2 };
    let image = &mut *pixels;
    let digest = workload(image);
    display::show(image, W, 3);
    (digest != 17248) as u8
}
