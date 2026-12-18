//! Shellsort 1,024 pseudo-random u16 values (Ciura gaps), then checksum.
#![cfg_attr(target_arch = "ez80", no_std, no_main)]
#[path = "../../common.rs"]
mod common;
#[allow(unused_imports)]
use common::lcg;

const EXPECTED: u32 = 1040757754;

const N: usize = 1024;
static mut DATA: [u16; N] = [0; N];

fn shellsort(a: &mut [u16]) {
    for &gap in &[701usize, 301, 132, 57, 23, 10, 4, 1] {
        for i in gap..a.len() {
            let v = a[i];
            let mut j = i;
            while j >= gap && a[j - gap] > v {
                a[j] = a[j - gap];
                j -= gap;
            }
            a[j] = v;
        }
    }
}

#[no_mangle]
#[inline(never)]
fn workload() -> u32 {
    // SAFETY: single-threaded; only this function touches DATA.
    let data = unsafe { &mut *core::ptr::addr_of_mut!(DATA) };
    let mut seed = 2026;
    for x in data.iter_mut() {
        *x = lcg(&mut seed) as u16;
    }
    shellsort(data);
    let mut sum = 0u32;
    for w in data.windows(2) {
        if w[0] > w[1] { return 0; }
    }
    for &x in data.iter() {
        sum = sum.wrapping_mul(31).wrapping_add(x as u32);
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
