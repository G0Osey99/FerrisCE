//! 128-bit integers. Division, remainder, overflow-checked multiplication and
//! float conversion are memory-passed libcalls (compiler/builtins.rs); the
//! rest is inline code that splits each value into 24-bit pieces.
use core::fmt::Write;
use core::hint::black_box as bb;
use ferrisce::check;
use ferrisce::testing::{Test, Value};

pub const TESTS: &[Test] = ferrisce::tests![wide_edges, wide_text, wide_arrays];
pub const VALUES: &[Value] = ferrisce::values![u128_ops, i128_ops, wide_floats];

fn mix(h: u64, v: u128) -> u64 {
    let h = (h ^ v as u64).wrapping_mul(0x0000_0100_0000_01b3);
    (h ^ (v >> 64) as u64).wrapping_mul(0x0000_0100_0000_01b3)
}

const U: [u128; 8] = [
    0,
    1,
    10,
    u64::MAX as u128,
    1 << 64,
    0xdc1b_77ae_0bf3_4dad_64f0_eeb9_026e_6076,
    u128::MAX / 3,
    u128::MAX,
];

fn u128_ops() -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &a in &U {
        for &b in &U {
            let (a, b) = (bb(a), bb(b));
            h = mix(h, a.wrapping_add(b) ^ a.wrapping_sub(b).rotate_left(7));
            h = mix(h, a.wrapping_mul(b));
            if b != 0 {
                h = mix(h, a / b);
                h = mix(h, a % b);
            }
            h = mix(h, a.checked_mul(b).map_or(1, |p| p ^ 2));
            h = mix(h, a.wrapping_shl(b as u32) ^ a.wrapping_shr(b as u32));
            h = mix(h, (a < b) as u128 | ((a == b) as u128) << 1);
        }
        h = mix(h, a.leading_zeros() as u128 | (a.trailing_zeros() as u128) << 8 | (a.count_ones() as u128) << 16);
        h = mix(h, a.checked_ilog10().map_or(255, |l| l as u128));
        h = mix(h, a.swap_bytes());
    }
    h
}

fn i128_ops() -> u64 {
    let mut h = 0x8422_2325_cbf2_9ce4u64;
    for &a in &U {
        for &b in &U {
            let (a, b) = (bb(a as i128), bb(b as i128));
            if b != 0 {
                h = mix(h, a.wrapping_div(b) as u128);
                h = mix(h, a.wrapping_rem(b) as u128);
                h = mix(h, a.wrapping_div_euclid(b) as u128);
            }
            h = mix(h, a.checked_mul(b).map_or(1, |p| p as u128 ^ 2));
            h = mix(h, a.wrapping_shr(b as u32) as u128);
            h = mix(h, (a < b) as u128 | (a.max(b) as u128) << 1);
            h = mix(h, a.saturating_sub(b) as u128);
        }
        let a = bb(a as i128);
        h = mix(h, a.wrapping_abs() as u128 ^ a.signum() as u128);
    }
    h
}

fn wide_floats() -> u64 {
    let mut h = 0;
    for &a in &U {
        let a = bb(a);
        h = mix(h, (a as f64).to_bits() as u128 | ((a as f32).to_bits() as u128) << 64);
        h = mix(h, ((a as i128) as f64).to_bits() as u128 | (((a as i128) as f32).to_bits() as u128) << 64);
        h = mix(h, (a >> 11) as f64 as u128);
    }
    for f in [0.0f64, -0.0, 0.75, 1.0, -1.5, 1e19, -1e19, 1.7e38, -1.7e38, 3.5e38, 1e300, -1e300, f64::NAN, f64::INFINITY] {
        let f = bb(f);
        h = mix(h, f as u128 ^ (f as i128) as u128);
        h = mix(h, (f as f32) as u128 ^ ((f as f32) as i128) as u128);
    }
    h
}

fn wide_edges() -> Result<(), u32> {
    let max = bb(u128::MAX);
    check!(max / bb(3) == 0x5555_5555_5555_5555_5555_5555_5555_5555 && max % bb(10) == 5);
    check!(bb(i128::MIN).wrapping_div(bb(-1)) == i128::MIN && bb(i128::MIN) % bb(7) == -2);
    check!(bb(-7i128) / bb(2) == -3 && bb(-7i128).rem_euclid(bb(2)) == 1);
    check!(max.checked_mul(bb(2)).is_none() && bb(1u128 << 64).checked_mul(bb(1 << 63)) == Some(1 << 127));
    check!(bb(1i128 << 126).checked_mul(bb(2)).is_none() && bb(-(1i128 << 126)).checked_mul(bb(2)) == Some(i128::MIN));
    check!((max as f64).to_bits() == 0x47f0_0000_0000_0000 && max as f32 == f32::INFINITY);
    check!((bb(i128::MIN) as f64).to_bits() == 0xc7e0_0000_0000_0000);
    check!(bb(f64::MAX) as u128 == max && bb(-1.0f64) as u128 == 0 && bb(f64::NAN) as i128 == 0);
    check!(bb(-1e30f64) as i128 == -1_000_000_000_000_000_019_884_624_838_656);
    check!(bb(1e38f32) as u128 == 99_999_996_802_856_924_650_656_260_769_173_209_088);
    Ok(())
}

struct Buf([u8; 48], usize);
impl Write for Buf {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let end = self.1 + s.len();
        self.0.get_mut(self.1..end).ok_or(core::fmt::Error)?.copy_from_slice(s.as_bytes());
        self.1 = end;
        Ok(())
    }
}

fn shown(args: core::fmt::Arguments) -> Buf {
    let mut b = Buf([0; 48], 0);
    let _ = b.write_fmt(args);
    b
}

fn wide_text() -> Result<(), u32> {
    let b = shown(format_args!("{}", bb(u128::MAX)));
    check!(&b.0[..b.1] == b"340282366920938463463374607431768211455");
    let b = shown(format_args!("{}", bb(i128::MIN)));
    check!(&b.0[..b.1] == b"-170141183460469231731687303715884105728");
    let b = shown(format_args!("{:x}", bb(0xdc1b_77ae_0bf3_4dad_64f0_eeb9_026e_6076u128)));
    check!(&b.0[..b.1] == b"dc1b77ae0bf34dad64f0eeb9026e6076");
    check!(u128::from_str_radix(bb("ffffffffffffffffffffffffffffffff"), 16) == Ok(u128::MAX));
    check!(u128::from_str_radix(bb("340282366920938463463374607431768211456"), 10).is_err());
    check!(i128::from_str_radix(bb("-170141183460469231731687303715884105728"), 10) == Ok(i128::MIN));
    Ok(())
}

/// A large frame of u128 values: offsets beyond IX's 8-bit displacement once
/// corrupted the top byte of every element (Z80InstrInfo::rewriteFrameIndex).
fn wide_arrays() -> Result<(), u32> {
    let (h, l) = (bb(0xdc1b_77ae_0bf3_4dadu64), bb(0x64f0_eeb9_026e_6076u64));
    let x = (h as u128) << 64 | l as u128;
    let xs = bb([x, x, x, x, x, x, x, x, x, x, x, x, x, x, x, x]);
    for v in xs {
        check!(v == 0xdc1b_77ae_0bf3_4dad_64f0_eeb9_026e_6076);
    }
    let sum = xs.iter().fold(0u128, |s, &v| s.wrapping_add(v));
    check!(sum == x.wrapping_mul(16));
    Ok(())
}
