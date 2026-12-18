//! f32 and f64: soft-float arithmetic, conversions, formatting (flt2dec)
//! and parsing (dec2flt). Values compare bit patterns with the host.
use core::hint::black_box as bb;
use ferrisce::check;
use ferrisce::testing::{Test, Value};

use core::fmt::{self, Write};

pub struct Buf {
    data: [u8; 96],
    len: usize,
}

impl Buf {
    pub fn new() -> Self {
        Buf { data: [0; 96], len: 0 }
    }
    /// Replace the contents with formatted text and return it.
    pub fn put(&mut self, args: fmt::Arguments) -> &str {
        self.len = 0;
        if self.write_fmt(args).is_err() {
            return "<overflow>";
        }
        core::str::from_utf8(&self.data[..self.len]).unwrap_or("<utf8>")
    }
}

impl Write for Buf {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let end = self.len.checked_add(s.len()).ok_or(fmt::Error)?;
        self.data.get_mut(self.len..end).ok_or(fmt::Error)?.copy_from_slice(s.as_bytes());
        self.len = end;
        Ok(())
    }
}

pub const TESTS: &[Test] = ferrisce::tests![float_basics, float_format, float_parse];
pub const VALUES: &[Value] = ferrisce::values![f32_random, f32_random_ops, f32_targeted, f32_arith, f64_arith, float_convert, float_format_digest, float_parse_digest];

/// NaN sign and payload are unspecified in Rust, so hash every NaN alike.
fn bits32(x: f32) -> u64 {
    if x.is_nan() { 0x7fc0_0000 } else { x.to_bits() as u64 }
}

fn bits64(x: f64) -> u64 {
    if x.is_nan() { 0x7ff8_0000_0000_0000 } else { x.to_bits() }
}

fn mix(h: u64, x: u64) -> u64 {
    (h ^ x).wrapping_mul(0x100000001b3).rotate_left(5)
}

const F32S: [f32; 8] = [0.0, -1.5, 3.25, 1.0e-3, 16777217.0, -2.5e30, 1.1754942e-38, 0.1];
const F64S: [f64; 8] = [0.0, -1.5, 3.25, 1.0e-3, 9007199254740993.0, -2.5e300, 2.2250738585072014e-308, 0.1];

fn f32_arith() -> u64 {
    let mut h = 0;
    for &a in &F32S {
        for &b in &F32S {
            let (a, b) = (bb(a), bb(b));
            for r in [a + b, a - b, a * b, a / b] {
                h = mix(h, bits32(r));
            }
            h = mix(h, (a < b) as u64 | ((a == b) as u64) << 1 | (a.total_cmp(&b) as i8 as u8 as u64) << 2);
        }
        h = mix(h, f32::from_bits(a.to_bits() & 0x7fff_ffff).to_bits() as u64 ^ (-a).to_bits() as u64);
    }
    h
}

fn f64_arith() -> u64 {
    let mut h = 0;
    for &a in &F64S {
        for &b in &F64S {
            let (a, b) = (bb(a), bb(b));
            for r in [a + b, a - b, a * b, a / b] {
                h = mix(h, bits64(r));
            }
            h = mix(h, (a < b) as u64 | ((a == b) as u64) << 1);
        }
    }
    h
}

fn float_convert() -> u64 {
    let mut h = 0;
    for &a in &F64S {
        let a = bb(a);
        h = mix(h, (a as f32).to_bits() as u64);
        h = mix(h, a as i32 as u64);
        h = mix(h, a as u64);
        h = mix(h, a as i64 as u64);
        h = mix(h, a as u8 as u64);
    }
    for &a in &F32S {
        h = mix(h, (bb(a) as f64).to_bits());
        h = mix(h, bb(a) as i16 as u64);
    }
    for i in [0i64, 1, -1, 16777217, -9007199254740993, i64::MAX] {
        h = mix(h, (bb(i) as f32).to_bits() as u64);
        h = mix(h, (bb(i) as f64).to_bits());
    }
    h = mix(h, (bb(u32::MAX) as f32).to_bits() as u64);
    h = mix(h, (bb(0xffffffusize) as f64).to_bits());
    h
}

fn float_basics() -> Result<(), u32> {
    let (a, b) = (bb(1.5f32), bb(2.25f32));
    check!(a + b == 3.75 && a * b == 3.375 && b - a == 0.75 && b / a == 1.5);
    let (c, d) = (bb(1.5f64), bb(0.1f64));
    check!(c * 2.0 == 3.0 && d + 0.2 != 0.3 && (d + 0.2 - 0.3) < 1e-15 && (d + 0.2 - 0.3) > -1e-15);
    check!(bb(f32::NAN).is_nan() && (bb(1.0f32) / 0.0).is_infinite());
    check!(bb(-0.0f64) == 0.0 && bb(-0.0f64).is_sign_negative());
    check!(bb(3.99f32) as u8 == 3 && bb(-1.0f32) as u8 == 0 && bb(1e10f32) as i32 == i32::MAX);
    check!(bb(f64::NAN) as i32 == 0 && bb(300.7f64) as u8 == 255);
    check!(bb(16777217u32) as f32 == 16777216.0 && bb(0.5f32).max(0.25) == 0.5);
    check!(bb(2.5f32).clamp(0.0, 1.0) == 1.0 && bb(-7.5f64).is_sign_negative());
    // IEEE special values (the TI-OS f32 routines get these wrong).
    let nan = bb(f32::NAN);
    check!(nan != nan && !(nan < 1.0) && !(nan >= 1.0) && !(nan == nan));
    check!(bb(f64::NAN) != bb(f64::NAN) && bb(-0.0f32) == bb(0.0f32) && bb(-0.0f64) == 0.0);
    check!(bb(1e30f32) * 1e30 == f32::INFINITY && bb(-1.0f32) / 0.0 == f32::NEG_INFINITY);
    check!((bb(0.0f32) / 0.0).is_nan() && (bb(f32::INFINITY) - f32::INFINITY).is_nan());
    check!(bb(f32::MIN_POSITIVE) / 2.0 == f32::from_bits(0x0040_0000));
    check!(bb(f32::from_bits(1)) * 0.5 == 0.0 && bb(f32::from_bits(3)) * 0.5 == f32::from_bits(2));
    check!(bb(16777216.0f32) + 1.0 == 16777216.0 && bb(16777216.0f32) + 3.0 == 16777220.0);
    check!(bb(1.0f32) / 3.0 == f32::from_bits(0x3eaa_aaab) && bb(f32::NAN) as i32 == 0);
    check!(bb(f32::INFINITY) as u8 == 255 && bb(f32::NEG_INFINITY) as i64 == i64::MIN);
    check!((-bb(0.0f32)).is_sign_negative() && (-bb(0.0f64)).is_sign_negative());
    check!(bb(7.5f32) % 2.0 == 1.5 && bb(-7.5f64) % 2.0 == -1.5 && bb(1e30f32) % 7.0 == 1.0);
    check!((bb(1.0f64) % 0.0).is_nan() && bb(2.0f32) % f32::INFINITY == 2.0);
    check!(bb(3e9f32) as u32 == 3_000_000_000 && bb(16777219u32) as f32 == 16777220.0);
    check!(bb(-16777219i32) as f32 == -16777220.0 && bb(0xffffffusize) as f32 == 16777215.0);
    Ok(())
}

fn float_format() -> Result<(), u32> {
    let mut b = Buf::new();
    check!(b.put(format_args!("{}", bb(1.5f32))) == "1.5");
    check!(b.put(format_args!("{}", bb(0.1f32))) == "0.1");
    check!(b.put(format_args!("{}", bb(0.1f64 + 0.2))) == "0.30000000000000004");
    check!(b.put(format_args!("{:.3}", bb(3.14159f64))) == "3.142");
    check!(b.put(format_args!("{:e}", bb(1234.5f32))) == "1.2345e3");
    check!(b.put(format_args!("{:?}", bb(-0.0f64))) == "-0.0");
    check!(b.put(format_args!("{} {} {}", f32::INFINITY, f64::NEG_INFINITY, f32::NAN)) == "inf -inf NaN");
    check!(b.put(format_args!("{:8.2}|{:<7}|{:+}", bb(2.5f32), bb(1.25f64), bb(1.0f32))) == "    2.50|1.25   |+1");
    check!(b.put(format_args!("{}", bb(1e21f64))) == "1000000000000000000000");
    check!(b.put(format_args!("{:?}", bb(1e-7f32))) == "1e-7");
    Ok(())
}

fn float_format_digest() -> u64 {
    let mut h = 0;
    let mut b = Buf::new();
    for &a in &F64S {
        for s in [b.put(format_args!("{}|{:e}|{:.5}", a, a, a)).as_bytes()] {
            for &c in s {
                h = mix(h, c as u64);
            }
        }
    }
    for &a in &F32S {
        for &c in b.put(format_args!("{:?}|{:E}", a, a)).as_bytes() {
            h = mix(h, c as u64);
        }
    }
    h
}

fn float_parse() -> Result<(), u32> {
    check!("1.5".parse::<f32>() == Ok(1.5) && "-0.125".parse::<f64>() == Ok(-0.125));
    check!(bb("3.4028235e38").parse::<f32>() == Ok(f32::MAX));
    check!(bb("1e400").parse::<f64>() == Ok(f64::INFINITY));
    check!(bb("inf").parse::<f32>() == Ok(f32::INFINITY) && bb("NaN").parse::<f64>().map(|x| x.is_nan()) == Ok(true));
    check!(bb("1.2.3").parse::<f64>().is_err() && bb("").parse::<f32>().is_err());
    check!(bb("0.30000000000000004").parse::<f64>() == Ok(0.1 + 0.2));
    Ok(())
}

fn float_parse_digest() -> u64 {
    let mut h = 0;
    for s in ["0.1", "2.718281828459045", "1e-310", "123456789012345678901234567890", "-7.25e-3",
              "9007199254740993", "0.000000000000000000000000000000000000011754943", "1_0", "+.5", "5."] {
        h = mix(h, s.parse::<f64>().map(f64::to_bits).unwrap_or(1));
        h = mix(h, s.parse::<f32>().map(|x| x.to_bits() as u64).unwrap_or(2));
    }
    h
}

const SPECIAL: [u32; 16] = [0, 0x8000_0000, 0x7f80_0000, 0xff80_0000, 0x7fc0_0000, 1, 0x807f_ffff,
                            0x0080_0000, 0x7f7f_ffff, 0x3f80_0000, 0x4b80_0000, 0x3eaa_aaab,
                            0x0000_0003, 0x4f80_0000, 0xcf00_0000, 0x3f00_0000];

/// Pseudo-random f32 bit patterns, about one in four from SPECIAL and the
/// rest spread over every exponent, subnormals included.
fn operands(n: u32) -> impl Iterator<Item = (f32, f32)> {
    let mut s = 0x2545_f491u32;
    let mut next = move || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        s
    };
    (0..n).map(move |_| {
        let mut pick = || {
            let r = next();
            if r & 3 == 0 { SPECIAL[((r >> 2) % SPECIAL.len() as u32) as usize] } else { next() }
        };
        (f32::from_bits(pick()), f32::from_bits(pick()))
    })
}

fn f32_random() -> u64 {
    let mut h = 0;
    for (a, b) in operands(400) {
        let (a, b) = (bb(a), bb(b));
        for r in [a + b, a - b, a * b, a / b] {
            h = mix(h, bits32(r));
        }
    }
    h
}

fn f32_random_ops() -> u64 {
    let mut h = 0;
    for (a, b) in operands(300) {
        let (a, b) = (bb(a), bb(b));
        h = mix(h, bits32(a % b));
        h = mix(h, (a < b) as u64 | ((a <= b) as u64) << 1 | ((a == b) as u64) << 2 | ((a != b) as u64) << 3 | ((a > b) as u64) << 4);
        h = mix(h, a as i32 as u64 ^ (b as u32 as u64) << 32);
        h = mix(h, a as i64 as u64 ^ b as u8 as u64);
        h = mix(h, bits32(-a) ^ (bits32(a.to_bits() as i32 as f32) << 32));
        h = mix(h, bits32(b.to_bits() as f32) ^ bits32((a.to_bits() as i64 * 977) as f32) << 32);
    }
    h
}

/// Operand pairs aimed at the hard cases of rounding: nearby exponents,
/// exact ties, cancellation, and results that underflow or overflow.
fn f32_targeted() -> u64 {
    let mut s = 0x9e37_79b9u32;
    let mut next = move || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        s
    };
    let mut h = 0;
    for i in 0..1200u32 {
        let (a, b) = match i % 4 {
            0 => ((next() & 0x807f_ffff) | ((112 + next() % 32) << 23), (next() & 0x807f_ffff) | ((112 + next() % 32) << 23)),
            1 => ((next() & 0x807f_ffff) | ((100 + next() % 56) << 23) | 1,
                  ((next() & 0x8000_0000) | (0x3fc0_0000 + ((next() % 9) << 23))) - (4 << 23)),
            2 => {
                let a = (next() & 0x807f_ffff) | ((60 + next() % 140) << 23);
                (a, (a ^ 0x8000_0000) ^ (next() >> (8 + next() % 24)))
            }
            _ => {
                let ea = if next() & 1 == 0 { next() % 30 } else { 225 + next() % 31 };
                let eb = if next() & 1 == 0 { next() % 30 } else { 100 + next() % 156 };
                ((next() & 0x807f_ffff) | (ea << 23), (next() & 0x807f_ffff) | (eb << 23))
            }
        };
        let (a, b) = (bb(f32::from_bits(a)), bb(f32::from_bits(b)));
        for r in [a + b, a - b, a * b, a / b] {
            h = mix(h, bits32(r));
        }
        h = mix(h, a as i32 as u64 ^ (a as u32 as u64) << 32);
    }
    h
}
