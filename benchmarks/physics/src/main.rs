//! f32 particles: 24 bodies, gravity, wall bounces and pairwise collisions over 12 steps.
#![cfg_attr(target_arch = "ez80", no_std, no_main)]
#[path = "../../common.rs"]
mod common;
#[allow(unused_imports)]
use common::lcg;

const EXPECTED: u32 = 70903253;

#[allow(unused_imports)]
use ferrisce::math::Float;

const N: usize = 24;
const R: f32 = 4.0;

#[derive(Clone, Copy)]
struct Body { x: f32, y: f32, vx: f32, vy: f32 }

fn unit(seed: &mut u32) -> f32 {
    (lcg(seed) & 1023) as f32 / 1024.0
}

#[no_mangle]
#[inline(never)]
fn workload() -> u32 {
    let mut seed = 31;
    let mut b = [Body { x: 0.0, y: 0.0, vx: 0.0, vy: 0.0 }; N];
    for p in b.iter_mut() {
        p.x = 10.0 + unit(&mut seed) * 140.0;
        p.y = 10.0 + unit(&mut seed) * 100.0;
        p.vx = unit(&mut seed) * 4.0 - 2.0;
        p.vy = unit(&mut seed) * 4.0 - 2.0;
    }
    for _ in 0..12 {
        for p in b.iter_mut() {
            p.vy = p.vy + 0.15;
            p.x = p.x + p.vx;
            p.y = p.y + p.vy;
            if p.x < R { p.x = R; p.vx = -p.vx * 0.8; }
            if p.x > 160.0 - R { p.x = 160.0 - R; p.vx = -p.vx * 0.8; }
            if p.y < R { p.y = R; p.vy = -p.vy * 0.8; }
            if p.y > 120.0 - R { p.y = 120.0 - R; p.vy = -p.vy * 0.8; }
        }
        for i in 0..N {
            for j in i + 1..N {
                let dx = b[j].x - b[i].x;
                let dy = b[j].y - b[i].y;
                let d2 = dx * dx + dy * dy;
                if d2 < 4.0 * R * R && d2 > 0.0001 {
                    let d = d2.sqrt();
                    let overlap = (2.0 * R - d) * 0.5;
                    let nx = dx / d;
                    let ny = dy / d;
                    b[i].x = b[i].x - nx * overlap;
                    b[i].y = b[i].y - ny * overlap;
                    b[j].x = b[j].x + nx * overlap;
                    b[j].y = b[j].y + ny * overlap;
                    let p = (b[j].vx - b[i].vx) * nx + (b[j].vy - b[i].vy) * ny;
                    if p < 0.0 {
                        b[i].vx = b[i].vx + p * nx;
                        b[i].vy = b[i].vy + p * ny;
                        b[j].vx = b[j].vx - p * nx;
                        b[j].vy = b[j].vy - p * ny;
                    }
                }
            }
        }
    }
    b.iter().fold(0u32, |h, p| {
        h.wrapping_mul(31) ^ ((p.x * 64.0) as i32 as u32) ^ ((p.y * 64.0) as i32 as u32) << 12
    })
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
