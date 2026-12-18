//! Integer semantics. Values are differential (host vs eZ80); tests
//! cover 24-bit usize/isize behaviour that only exists on the device.
use core::hint::black_box as bb;
use ferrisce::check;
use ferrisce::testing::{Test, Value};

pub const TESTS: &[Test] = ferrisce::tests![usize_24, isize_24, shifts_24, conversions_24, wide_math];
pub const VALUES: &[Value] = ferrisce::values![
    u8_ops, i8_ops, u16_ops, i16_ops, u32_ops, i32_ops, u64_ops, i64_ops, bit_ops, checked_ops, int_parse_fold
];

fn mix(h: u64, v: u64) -> u64 {
    (h ^ v).wrapping_mul(0x0000_0100_0000_01b3)
}

macro_rules! ops {
    ($name:ident, $t:ty, [$($x:expr),*]) => {
        fn $name() -> u64 {
            let xs: &[$t] = &[$($x as $t),*];
            let mut h = 0xcbf2_9ce4_8422_2325u64;
            for &a in xs {
                for &b in xs {
                    let (a, b) = (bb(a), bb(b));
                    h = mix(h, a.wrapping_add(b) as u64);
                    h = mix(h, a.wrapping_sub(b) as u64);
                    h = mix(h, a.wrapping_mul(b) as u64);
                    if b != 0 {
                        h = mix(h, a.wrapping_div(b) as u64);
                        h = mix(h, a.wrapping_rem(b) as u64);
                    }
                    h = mix(h, a.wrapping_shl(b as u32) as u64);
                    h = mix(h, a.wrapping_shr(b as u32) as u64);
                    h = mix(h, a.rotate_left(b as u32) as u64);
                    h = mix(h, (a < b) as u64 | ((a == b) as u64) << 1);
                    h = mix(h, a.saturating_add(b) as u64 ^ a.saturating_sub(b) as u64);
                    h = mix(h, a.overflowing_mul(b).1 as u64);
                    h = mix(h, a.max(b) as u64);
                }
            }
            h
        }
    };
}

ops!(u8_ops, u8, [0, 1, 7, 0x80, 0xff, 42]);
ops!(i8_ops, i8, [0, 1, -1, 127, -128, -42, 5]);
ops!(u16_ops, u16, [0, 1, 255, 0x8000, 0xffff, 12345]);
ops!(i16_ops, i16, [0, -1, 300, i16::MAX, i16::MIN, -12345]);
ops!(u32_ops, u32, [0, 1, 0xffff, 0x0100_0000, 0xffff_ffff, 3_000_000_007u32]);
ops!(i32_ops, i32, [0, -1, 99, i32::MAX, i32::MIN, -1_000_000_007]);
ops!(u64_ops, u64, [0, 1, 0xffff_ffffu64, 1u64 << 63, u64::MAX, 0x0123_4567_89ab_cdef]);
ops!(i64_ops, i64, [0, -1, 1i64 << 40, i64::MAX, i64::MIN, -9_000_000_000_000_007i64]);

fn bit_ops() -> u64 {
    let mut h = 0;
    for x in [0u32, 1, 0x8000_0000, 0xf0f0_f0f0, 0x0001_0000, 12345678] {
        let x = bb(x);
        h = mix(h, x.leading_zeros() as u64 | (x.trailing_zeros() as u64) << 8 | (x.count_ones() as u64) << 16);
        h = mix(h, x.swap_bytes() as u64 ^ (x.reverse_bits() as u64) << 32);
        h = mix(h, (x as u16).leading_zeros() as u64 + (x as u8).count_ones() as u64);
        h = mix(h, (x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15).leading_zeros() as u64);
        h = mix(h, x.checked_ilog10().unwrap_or(99) as u64 ^ (x.checked_ilog2().unwrap_or(77) as u64) << 8);
    }
    h
}

fn checked_ops() -> u64 {
    let mut h = 0;
    for a in [0i32, 1, -1, i32::MAX, i32::MIN, 1000] {
        for b in [0i32, -1, 2, i32::MAX] {
            let (a, b) = (bb(a), bb(b));
            h = mix(h, a.checked_add(b).map_or(7, |v| v as u32 as u64));
            h = mix(h, a.checked_mul(b).map_or(9, |v| v as u32 as u64));
            h = mix(h, a.checked_div(b).map_or(11, |v| v as u32 as u64));
            h = mix(h, a.abs_diff(b) as u64 ^ (a.signum() as u64));
            h = mix(h, a.rem_euclid(b.max(1)) as u64);
        }
    }
    h
}

fn int_parse_fold() -> u64 {
    let mut h = 0;
    for s in ["0", "123", "-45", "4294967295", "99999999999", "+7", "x1", "", "0x10"] {
        h = mix(h, s.parse::<u32>().map_or(1 << 40, |v| v as u64));
        h = mix(h, s.parse::<i64>().map_or(1 << 41, |v| v as u64));
        h = mix(h, u16::from_str_radix(s, 16).map_or(1 << 42, |v| v as u64));
    }
    h
}

fn usize_24() -> Result<(), u32> {
    #[cfg(target_arch = "ez80")]
    {
        check!(core::mem::size_of::<usize>() == 3 && usize::BITS == 24);
        let top = bb(usize::MAX);
        check!(top == 0xff_ffff);
        // Three-byte strides must keep the low 24 bits, including wraps.
        for n in [0usize, 1, 0x555555, 0x555556, 0x800000, 0xffffff] {
            let v = bb(n);
            check!(v.wrapping_mul(3) == ((n as u32 * 3) & 0xffffff) as usize);
        }
        let table = bb([top, 17, 0, 0xabc123]);
        check!(table[bb(3usize)] == 0xabc123);
        check!(top.checked_add(1).is_none() && top.wrapping_add(2) == 1);
        check!(bb(0x1000usize) * bb(0x1000) == 0);
        check!(bb(0x800000usize).leading_zeros() == 0 && bb(1usize).leading_zeros() == 23);
        check!(bb(0x123456usize).swap_bytes() == 0x563412);
        check!(bb(0x123456usize).to_le_bytes() == [0x56, 0x34, 0x12]);
        check!(usize::from_be_bytes(bb([1, 2, 3])) == 0x010203);
        check!(bb(10_000_000usize) / bb(7) == 1_428_571 && bb(10_000_000usize) % bb(7) == 3);
        check!(bb(0xffffffusize).count_ones() == 24 && bb(0x800000usize).trailing_zeros() == 23);
        check!(bb(1usize).rotate_right(1) == 0x800000);
        check!(bb(16777215usize).ilog2() == 23 && bb(16777215usize).ilog10() == 7);
    }
    Ok(())
}

fn isize_24() -> Result<(), u32> {
    #[cfg(target_arch = "ez80")]
    {
        let low = bb(isize::MIN);
        check!(low == -8_388_608 && isize::MAX == 8_388_607);
        check!(low.checked_sub(1).is_none() && low.wrapping_neg() == low);
        check!(low >> 23 == -1 && (bb(-1isize) as usize) == 0xffffff);
        check!(bb(-7isize) / bb(2) == -3 && bb(-7isize).rem_euclid(bb(2)) == 1);
        check!(bb(-100_000isize).abs() == 100_000 && bb(-5isize).signum() == -1);
        check!(low.to_be_bytes() == [0x80, 0, 0]);
        check!(bb(3_000_000isize).checked_mul(3).is_none());
    }
    Ok(())
}

fn shifts_24() -> Result<(), u32> {
    #[cfg(target_arch = "ez80")]
    {
        let one = bb(1usize);
        check!(one.wrapping_shl(bb(32)) == 0x100);
        check!(one.wrapping_shl(bb(24)) == 1 && one.wrapping_shl(bb(23)) == 0x800000);
        check!(bb(0x800000usize).wrapping_shr(bb(47)) == 1);
        check!(one.checked_shl(bb(24)).is_none() && one.checked_shl(bb(23)) == Some(0x800000));
        check!(bb(-1isize).wrapping_shr(bb(30)) == -1);
        check!(one.overflowing_shl(bb(25)) == (2, true));
        check!(bb(0xabcdefusize).rotate_left(bb(28)) == 0xbcdefa);
        let mut w = core::num::Wrapping(bb(3usize));
        w <<= bb(26usize);
        check!(w.0 == 12);
    }
    Ok(())
}

fn conversions_24() -> Result<(), u32> {
    #[cfg(target_arch = "ez80")]
    {
        check!(usize::try_from(bb(0x1000000u32)).is_err() && usize::try_from(bb(0xffffffu32)) == Ok(0xffffff));
        check!(u16::try_from(bb(0x10000usize)).is_err() && isize::try_from(bb(0x800000usize)).is_err());
        check!(i32::from(bb(i16::MIN)) == -32768 && u32::try_from(bb(-1isize)).is_err());
        check!(bb(-1i32) as usize == 0xffffff && bb(0x1ffffffu32) as usize == 0xffffff);
        check!(bb(0xffffffusize) as u64 == 0xffffff && bb(-2isize) as i64 == -2);
        check!(bb(200u8) as isize == 200 && bb(-56i8) as usize == 0xffffc8);
        check!(core::mem::size_of::<core::ffi::c_int>() == 3 && core::mem::size_of::<&[u8]>() == 6);
        check!(core::mem::size_of::<Option<&u8>>() == 3 && core::mem::align_of::<u64>() == 1);
    }
    Ok(())
}

fn wide_math() -> Result<(), u32> {
    let a = bb(0xffff_ffff_ffff_fffeu64);
    check!(a / bb(3) == 0x5555_5555_5555_5554 && a % bb(10) == 4);
    check!(bb(-9_000_000_000i64) / bb(-3) == 3_000_000_000);
    check!(bb(1u64 << 40).leading_zeros() == 23);
    check!(bb(0x1234_5678u32).widening_mul_check());
    Ok(())
}

trait WideningCheck {
    fn widening_mul_check(self) -> bool;
}
impl WideningCheck for u32 {
    fn widening_mul_check(self) -> bool {
        (self as u64) * (self as u64) == 0x14b66dc1df4d840
    }
}
