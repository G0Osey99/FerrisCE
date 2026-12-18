//! Q8.8 Mandelbrot (32 by 24, 16 iterations) and table-based rotation of 64 points by 32 angles.
#![cfg_attr(target_arch = "ez80", no_std, no_main)]
#[path = "../../common.rs"]
mod common;
#[allow(unused_imports)]
use common::lcg;

const EXPECTED: u32 = 415154034;

use ferrisce::fx::Fx8;

#[no_mangle]
#[inline(never)]
fn workload() -> u32 {
    let mut sum = 0u32;
    let four = Fx8::from_int(4);
    for py in 0..24i16 {
        let cy = Fx8::from_bits(-256 + py * 22);
        for px in 0..32i16 {
            let cx = Fx8::from_bits(-512 + px * 24);
            let (mut zx, mut zy) = (Fx8::ZERO, Fx8::ZERO);
            let mut n = 0u32;
            while n < 16 {
                let (x2, y2) = (zx * zx, zy * zy);
                if x2 + y2 > four { break; }
                zy = (zx * zy).mul_int(2) + cy;
                zx = x2 - y2 + cx;
                n += 1;
            }
            sum = sum.wrapping_mul(7).wrapping_add(n);
        }
    }
    let mut seed = 9;
    let mut points = [(Fx8::ZERO, Fx8::ZERO); 64];
    for p in points.iter_mut() {
        *p = (Fx8::from_bits((lcg(&mut seed) & 2047) as i16 - 1024),
              Fx8::from_bits((lcg(&mut seed) & 2047) as i16 - 1024));
    }
    for k in 0..32u16 {
        let (s, c) = (Fx8::sin(k * 2048 + 77), Fx8::cos(k * 2048 + 77));
        let (mut ax, mut ay) = (Fx8::ZERO, Fx8::ZERO);
        for &(x, y) in points.iter() {
            ax += x * c - y * s;
            ay += x * s + y * c;
        }
        sum = sum.wrapping_mul(31) ^ (ax.to_bits() as u16 as u32) << 8 ^ ay.to_bits() as u16 as u32;
    }
    sum
}

#[cfg(target_arch = "ez80")]
ferrisce::entry!(run);

fn run() -> u8 {
    common::report(workload(), EXPECTED)
}

#[cfg(not(target_arch = "ez80"))]
fn main() {
    std::process::exit(run() as i32);
}
