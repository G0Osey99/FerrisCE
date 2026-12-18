//! Slices, arrays and iterators.
use core::hint::black_box as bb;
use ferrisce::check;
use ferrisce::testing::{Test, Value};

pub const TESTS: &[Test] = ferrisce::tests![sort_search, slice_moves, iter_adapters, bounds, loop_edges];
pub const VALUES: &[Value] = ferrisce::values![sort_digest, iter_digest];

fn lcg(seed: &mut u32) -> u32 {
    *seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
    *seed >> 8
}

fn sort_search() -> Result<(), u32> {
    let mut seed = bb(7);
    let mut v = [0u16; 200];
    for x in v.iter_mut() {
        *x = lcg(&mut seed) as u16;
    }
    v.sort_unstable();
    check!(v.windows(2).all(|w| w[0] <= w[1]));
    let probe = v[123];
    check!(v.binary_search(&probe).map(|i| v[i]) == Ok(probe));
    check!(v.binary_search(&u16::MAX).is_err() || v[199] == u16::MAX);
    let mut pairs = [(3u8, 'c'), (1, 'a'), (2, 'b'), (1, 'z')];
    pairs.sort_unstable_by_key(|p| p.0);
    check!(pairs[0].0 == 1 && pairs[3] == (3, 'c'));
    let mut w = bb([5i32, -1, 9, 0, 3, -7, 2]);
    let (_, median, _) = w.select_nth_unstable(3);
    check!(*median == 2);
    w.sort_unstable_by(|a, b| b.cmp(a));
    check!(w == [9, 5, 3, 2, 0, -1, -7]);
    Ok(())
}

fn slice_moves() -> Result<(), u32> {
    let mut a = bb([1u8, 2, 3, 4, 5, 6, 7, 8]);
    a.rotate_left(3);
    check!(a == [4, 5, 6, 7, 8, 1, 2, 3]);
    a.reverse();
    check!(a == [3, 2, 1, 8, 7, 6, 5, 4]);
    a.copy_within(0..4, 2);
    check!(a == [3, 2, 3, 2, 1, 8, 5, 4]);
    a[1..5].fill(9);
    check!(a == [3, 9, 9, 9, 9, 8, 5, 4]);
    let (l, r) = a.split_at_mut(4);
    l.swap_with_slice(r);
    check!(a == [9, 8, 5, 4, 3, 9, 9, 9]);
    check!(a.starts_with(&[9, 8]) && a.ends_with(&[9, 9]) && a.contains(&5));
    check!(a.iter().rposition(|&x| x == 9) == Some(7));
    let big = bb([0xa5u8; 600]);
    let mut copy = [0u8; 600];
    copy.copy_from_slice(&big);
    check!(copy == big && copy.iter().map(|&x| x as u32).sum::<u32>() == 0xa5 * 600);
    Ok(())
}

fn iter_adapters() -> Result<(), u32> {
    let a = bb([1u16, 2, 3, 4, 5, 6]);
    let s: u16 = a.iter().zip(a.iter().rev()).map(|(x, y)| x * y).sum();
    check!(s == 56);
    check!(a.chunks(4).map(|c| c.len()).eq([4, 2]));
    check!(a.iter().copied().filter(|x| x % 2 == 0).max() == Some(6));
    check!(a.iter().skip(1).step_by(2).copied().eq([2, 4, 6]));
    check!((0..10u8).rev().take_while(|&x| x > 6).count() == 3);
    check!((1..=5u32).product::<u32>() == 120 && (1..=100u16).sum::<u16>() == 5050);
    check!(a.iter().enumerate().find(|&(_, &v)| v == 4).map(|(i, _)| i) == Some(3));
    check!(a.iter().chain([7u16, 8].iter()).count() == 8);
    check!(a.iter().scan(0u16, |acc, &x| { *acc += x; Some(*acc) }).last() == Some(21));
    let mut it = a.iter().peekable();
    check!(it.peek() == Some(&&1) && it.nth(5) == Some(&6) && it.next().is_none());
    check!((0..30usize).step_by(7).len() == 5);
    check!(a.iter().flat_map(|&x| core::iter::repeat(x).take(x as usize)).count() == 21);
    Ok(())
}

fn bounds() -> Result<(), u32> {
    let a = bb([1u8, 2, 3]);
    let i = bb(3usize);
    check!(a.get(i).is_none() && a.get(..i).is_some() && a.get(1..5).is_none());
    check!(a.get(bb(usize::MAX)).is_none());
    check!(a.first() == Some(&1) && a.last() == Some(&3) && a.split_first().map(|(f, _)| *f) == Some(1));
    let empty: &[u32] = bb(&[]);
    check!(empty.iter().max().is_none() && empty.chunks(3).count() == 0);
    Ok(())
}

fn sort_digest() -> u64 {
    let mut seed = 12345;
    let mut v = [0u32; 256];
    for x in v.iter_mut() {
        *x = lcg(&mut seed);
    }
    v.sort_unstable();
    v.iter().enumerate().fold(0u64, |h, (i, &x)| h.wrapping_mul(1_000_003) ^ (x as u64 + i as u64))
}

fn iter_digest() -> u64 {
    let mut h = 0u64;
    for n in 1..40u32 {
        let n = bb(n);
        let collatz = core::iter::successors(Some(n), |&x| if x == 1 { None } else if x % 2 == 0 { Some(x / 2) } else { Some(3 * x + 1) });
        h = h.wrapping_mul(7919) ^ collatz.clone().count() as u64 ^ (collatz.max().unwrap_or(0) as u64) << 20;
    }
    h
}


// Exercise the pre-tested and bottom-tested shapes on both the host and CE.
#[inline(never)]
fn digest(bytes: &[u8], seed: u32) -> u32 {
    bytes.iter().fold(seed, |acc, &x| acc.wrapping_add(x as u32))
}

fn loop_edges() -> Result<(), u32> {
    let bytes = [bb(255u8); 257];
    for n in [0usize, 1, 2, 254, 255, 256, 257] {
        let seed = bb(u32::MAX - 256);
        check!(digest(&bytes[..bb(n)], seed) == seed.wrapping_add(n as u32 * 255));
    }
    // An observed induction variable must never become a countdown.
    let mut code = bb(0u16);
    for i in 0..8 {
        code = code * 2 + i as u16;
    }
    check!(code == 247);
    let mut count = 0u16;
    for _ in 0..255 { count = bb(count + 1); }
    check!(count == 255);
    for _ in 0..256 { count = bb(count + 1); }
    check!(count == 511);
    Ok(())
}
