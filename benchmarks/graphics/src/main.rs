//! Software rasterizer on a 160 by 120 8 bpp buffer: Bresenham lines, filled circles and triangles.
#![cfg_attr(target_arch = "ez80", no_std, no_main)]
#[path = "../../common.rs"]
mod common;
#[allow(unused_imports)]
use common::lcg;

const EXPECTED: u32 = 4076279790;

const W: i32 = 160;
const H: i32 = 120;
static mut FRAME: [u8; (W * H) as usize] = [0; (W * H) as usize];

fn span(f: &mut [u8], y: i32, x0: i32, x1: i32, c: u8) {
    if y < 0 || y >= H { return; }
    let (a, b) = (x0.max(0), x1.min(W - 1));
    if a > b { return; }
    let row = (y * W) as usize;
    f[row + a as usize..=row + b as usize].fill(c);
}

fn line(f: &mut [u8], mut x0: i32, mut y0: i32, x1: i32, y1: i32, c: u8) {
    let dx = (x1 - x0).abs();
    let dy = -(y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        if x0 >= 0 && x0 < W && y0 >= 0 && y0 < H {
            f[(y0 * W + x0) as usize] = c;
        }
        if x0 == x1 && y0 == y1 { break; }
        let e2 = 2 * err;
        if e2 >= dy { err += dy; x0 += sx; }
        if e2 <= dx { err += dx; y0 += sy; }
    }
}

fn circle(f: &mut [u8], cx: i32, cy: i32, r: i32, c: u8) {
    let (mut x, mut y, mut d) = (r, 0, 1 - r);
    while x >= y {
        span(f, cy + y, cx - x, cx + x, c);
        span(f, cy - y, cx - x, cx + x, c);
        span(f, cy + x, cx - y, cx + y, c);
        span(f, cy - x, cx - y, cx + y, c);
        y += 1;
        if d < 0 { d += 2 * y + 1; } else { x -= 1; d += 2 * (y - x) + 1; }
    }
}

fn triangle(f: &mut [u8], mut p: [(i32, i32); 3], c: u8) {
    p.sort_unstable_by_key(|v| v.1);
    let [(x0, y0), (x1, y1), (x2, y2)] = p;
    if y2 == y0 { return; }
    for y in y0..=y2 {
        let xa = x0 + (x2 - x0) * (y - y0) / (y2 - y0);
        let xb = if y < y1 {
            x0 + (x1 - x0) * (y - y0) / (y1 - y0)
        } else if y2 == y1 {
            x1
        } else {
            x1 + (x2 - x1) * (y - y1) / (y2 - y1)
        };
        span(f, y, xa.min(xb), xa.max(xb), c);
    }
}

#[no_mangle]
#[inline(never)]
fn workload() -> u32 {
    // SAFETY: single-threaded; only this function touches FRAME.
    let f = unsafe { &mut *core::ptr::addr_of_mut!(FRAME) };
    f.fill(0);
    let mut seed = 5;
    let mut coord = |range: u32| (lcg(&mut seed) % range) as i32 - 10;
    for i in 0..48 {
        let (a, b, c, d) = (coord(180), coord(140), coord(180), coord(140));
        line(f, a, b, c, d, (i & 15) as u8 + 1);
    }
    for i in 0..16 {
        let (x, y, r) = (coord(180), coord(140), coord(20) + 13);
        circle(f, x, y, r, (i & 7) as u8 + 20);
    }
    for i in 0..12 {
        let p = [(coord(180), coord(140)), (coord(180), coord(140)), (coord(180), coord(140))];
        triangle(f, p, i as u8 + 40);
    }
    f.iter().fold(0u32, |h, &v| h.wrapping_mul(31).wrapping_add(v as u32))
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
