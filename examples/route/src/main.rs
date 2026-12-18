//! Compute a shortest-distance map in a 48 by 32 maze using breadth-first search.
#![no_std]
#![no_main]
use ferrisce::memory::try_zeroed_array;
#[path = "../../display.rs"]
mod display;

const W: usize = 48;
const H: usize = 32;
const N: usize = W * H;
ferrisce::entry!(run);

#[inline(never)]
#[no_mangle]
fn workload(map: &mut [u8; N]) -> u16 {
    // The output buffer is zeroed by the caller. Only paint walls.
    map[..W].fill(255);
    map[N-W..].fill(255);
    for y in 1..H-1 {
        let row = &mut map[y*W..][..W];
        row[0] = 255;
        row[W-1] = 255;
        let mut gap = 28;
        for x in (6..W-1).step_by(6) {
            if y != gap { row[x] = 255; }
            gap = 31 - gap;
        }
    }
    // Solid borders keep all four neighbor indices in range. Marking a
    // cell before enqueueing it bounds the queue at one entry per cell.
    let Some(mut queue) = try_zeroed_array::<usize, N>() else { return 0 };
    map[W + 1] = 1;
    queue[0] = W + 1;
    let mut tail = 1;
    let mut head = 0;
    while head < tail {
        let i = queue[head];
        head += 1;
        // One checked window covers north, west, east and south.
        let base = i - W;
        let window = &mut map[base..=i + W];
        let next = window[W] + 1;
        for &offset in &[0u8, (W-1) as u8, (W+1) as u8, (2*W) as u8] {
            let j = offset as usize;
            if window[j] == 0 {
                window[j] = next;
                queue[tail] = base + j;
                tail += 1;
            }
        }
    }
    display::checksum(map)
}

fn run() -> u8 {
    let Some(mut pixels) = try_zeroed_array::<u8, N>() else { return 2 };
    let map = &mut *pixels;
    let digest = workload(map);
    display::show(map, W, 6);
    (digest != 64416 || map[N - W - 2] != 225) as u8
}
