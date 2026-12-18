//! Fixed-capacity collections without the heap.
use core::cell::Cell;
use core::fmt::Write;
use core::hint::black_box as bb;
use ferrisce::check;
use ferrisce::fixed::{CapacityError, FixedDeque, FixedString, FixedVec};
use ferrisce::testing::{Test, Value};

pub const TESTS: &[Test] = ferrisce::tests![fixed_vec, fixed_drops, fixed_deque, fixed_string, fixed_static];
pub const VALUES: &[Value] = ferrisce::values![fixed_digest];

fn fixed_vec() -> Result<(), u32> {
    let mut v = FixedVec::<u16, 8>::new();
    for x in [bb(500u16), 3, 70, 9, 1000, 2] {
        check!(v.push(x).is_ok());
    }
    check!(v.extend_from_slice(&[1, 2, 3]) == Err(CapacityError) && v.len() == 6);
    check!(v.insert(bb(2), 42).is_ok() && v.remove(bb(0)) == Some(500));
    v.sort_unstable();
    check!(v == [2, 3, 9, 42, 70, 1000]);
    check!(v.binary_search(&42) == Ok(3));
    v.retain(|&x| x % 3 != 0);
    check!(v == [2, 70, 1000] && v.swap_remove(0) == Some(2) && v == [1000, 70]);
    let mut ptrs = FixedVec::<&u16, 3>::new();
    for r in v.iter() {
        check!(ptrs.push(r).is_ok());
    }
    check!(ptrs.into_iter().rev().copied().eq([70, 1000]));
    Ok(())
}

struct Tracked<'a>(&'a Cell<u8>);
impl Drop for Tracked<'_> {
    fn drop(&mut self) { self.0.set(self.0.get() + 1); }
}

fn fixed_drops() -> Result<(), u32> {
    let drops = Cell::new(0);
    {
        let mut v = FixedVec::<Tracked, 5>::new();
        let mut d = FixedDeque::<Tracked, 3>::new();
        for _ in 0..5 {
            check!(v.push(Tracked(&drops)).is_ok());
        }
        for _ in 0..5 {
            // A full deque hands the value back; dropping it counts once.
            let _ = d.push_front(Tracked(&drops));
        }
        check!(drops.get() == 2);
        v.truncate(2);
        drop(d.pop_back());
        check!(drops.get() == 6);
    }
    check!(drops.get() == 10);
    Ok(())
}

/// Breadth-first distances from cell 0 on a W by H grid with a few walls.
const W: usize = 16;
const H: usize = 12;
fn distances() -> [u8; W * H] {
    let mut dist = [255u8; W * H];
    for (i, d) in dist.iter_mut().enumerate() {
        if i % 7 == 3 && i % W != 0 { *d = 254; }
    }
    let mut queue = FixedDeque::<usize, { W * H }>::new();
    dist[0] = 0;
    let _ = queue.push_back(0);
    while let Some(i) = queue.pop_front() {
        let next = dist[i] + 1;
        let (x, y) = (i % W, i / W);
        let around = [(x > 0, i.wrapping_sub(1)), (x + 1 < W, i + 1), (y > 0, i.wrapping_sub(W)), (y + 1 < H, i + W)];
        for (ok, j) in around {
            if ok && dist[j] == 255 {
                dist[j] = next;
                if queue.push_back(j).is_err() { return [0; W * H]; }
            }
        }
    }
    dist
}

fn fixed_deque() -> Result<(), u32> {
    let mut d = FixedDeque::<u32, 5>::new();
    for x in 0..5u32 {
        check!(d.push_back(bb(x) << 20).is_ok());
    }
    check!(d.push_front(9).is_err());
    for x in 5..40u32 {
        check!(d.pop_front() == Some((x - 5) << 20));
        check!(d.push_back(x << 20).is_ok());
    }
    let (a, b) = d.as_slices();
    check!(a.len() + b.len() == 5 && d.iter().map(|x| x >> 20).eq(35..40));
    check!(d.pop_back() == Some(39 << 20) && d.push_front(1).is_ok() && d.front() == Some(&1));
    let dist = distances();
    check!(dist[0] == 0 && dist[W * H - 1] != 255 && dist[1] == 1);
    Ok(())
}

fn fixed_string() -> Result<(), u32> {
    let mut s = FixedString::<16>::new();
    check!(write!(s, "x={} y={}", bb(-12i16), bb(300u16)).is_ok());
    check!(s == "x=-12 y=300");
    check!(write!(s, "{}", "overflowing").is_err() && s.len() == 11);
    check!(s.push('°').is_ok() && s.len() == 13 && !s.truncate(12));
    check!(s.pop() == Some('°') && s.truncate(5) && s == "x=-12");
    check!(s.parse::<u8>().is_err() && s[2..].parse::<i16>() == Ok(-12));
    Ok(())
}

// A large collection lives in static storage rather than the 4 KB stack.
static mut LOG: FixedVec<u32, 512> = FixedVec::new();

fn fixed_static() -> Result<(), u32> {
    // SAFETY: the tests run on one thread and nothing else touches LOG.
    let log = unsafe { &mut *core::ptr::addr_of_mut!(LOG) };
    log.clear();
    let mut n = 0u32;
    while log.push(bb(n) * 3).is_ok() {
        n += 1;
    }
    check!(n == 512 && log.is_full() && log[511] == 1533);
    check!(log.iter().copied().sum::<u32>() == 3 * 511 * 512 / 2);
    log.clear();
    check!(log.is_empty());
    Ok(())
}

fn fixed_digest() -> u64 {
    let dist = distances();
    let mut v = FixedVec::<u8, { W * H }>::new();
    for &d in dist.iter() {
        let _ = v.push(d);
    }
    v.sort_unstable();
    // Keep the first of each run of equal distances.
    let mut last = None;
    v.retain(|&x| last.replace(x) != Some(x));
    v.iter().fold(dist.iter().fold(0u64, |h, &d| h.wrapping_mul(131) ^ d as u64), |h, &d| h.wrapping_mul(31) + d as u64)
}

