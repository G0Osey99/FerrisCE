//! Fixed-point numbers for code that cannot afford soft-float.
//!
//! [Fx16] is Q16.16 in an `i32` (range about ±32768, step 1/65536) and
//! [Fx8] is Q8.8 in an `i16` (range about ±128, step 1/256). Arithmetic
//! wraps on overflow, like the equivalent C integer code. Multiplication
//! widens to the next integer size and rounds toward negative infinity;
//! division rounds toward zero, as C does. Division by zero panics. Angles for [Fx16::sin] use binary turns: a
//! `u16` where 65536 is one full turn, so wrapping is free.
use core::fmt;
use core::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Neg, Sub, SubAssign};

/// sin(i/64 of a quarter turn) in Q1.15, i = 0..=64.
const QUARTER_SINE: [u16; 65] = [
    0, 804, 1608, 2411, 3212, 4011, 4808, 5602, 6393, 7180, 7962, 8740, 9512,
    10279, 11039, 11793, 12540, 13279, 14010, 14733, 15447, 16151, 16846, 17531, 18205, 18868,
    19520, 20160, 20788, 21403, 22006, 22595, 23170, 23732, 24279, 24812, 25330, 25833, 26320,
    26791, 27246, 27684, 28106, 28511, 28899, 29269, 29622, 29957, 30274, 30572, 30853, 31114,
    31357, 31581, 31786, 31972, 32138, 32286, 32413, 32522, 32610, 32679, 32729, 32758, 32768,
];

/// Sine of a binary angle in Q16.16, linearly interpolated from a 65-entry
/// quarter-wave table. Maximum error is about 0.0002.
fn sine_q16(turns: u16) -> i32 {
    let quadrant = turns >> 14;
    let mut within = turns & 0x3fff;
    if quadrant & 1 != 0 {
        within = 0x4000 - within;
    }
    let i = (within >> 8) as usize;
    let step = (within & 0xff) as i32;
    let a = QUARTER_SINE[i] as i32;
    let value = if i == 64 { a } else { a + (((QUARTER_SINE[i + 1] as i32 - a) * step) >> 8) };
    let q16 = value << 1;
    if quadrant & 2 != 0 { -q16 } else { q16 }
}

macro_rules! fixed_point {
    ($(#[$doc:meta])* $name:ident, $raw:ty, $wide:ty, $uwide:ty, $frac:expr) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
        #[repr(transparent)]
        pub struct $name($raw);

        impl $name {
            pub const FRAC_BITS: u32 = $frac;
            pub const ZERO: Self = Self(0);
            pub const ONE: Self = Self(1 << $frac);
            pub const HALF: Self = Self(1 << ($frac - 1));
            pub const MAX: Self = Self(<$raw>::MAX);
            pub const MIN: Self = Self(<$raw>::MIN);
            /// The smallest positive value.
            pub const EPSILON: Self = Self(1);

            pub const fn from_bits(bits: $raw) -> Self { Self(bits) }
            pub const fn to_bits(self) -> $raw { self.0 }
            /// Wraps if `n` is outside the integer range.
            pub const fn from_int(n: $raw) -> Self { Self(n.wrapping_shl($frac)) }
            /// Largest integer not above the value.
            pub const fn floor(self) -> $raw { self.0 >> $frac }
            /// Nearest integer, halves rounded up.
            pub const fn round(self) -> $raw { (self.0 >> ($frac - 1)).wrapping_add(1) >> 1 }
            /// Smallest integer not below the value.
            pub const fn ceil(self) -> $raw { (self.0 >> $frac) + ((self.0 & ((1 << $frac) - 1)) != 0) as $raw }
            /// Always in [0, 1).
            pub const fn fract(self) -> Self { Self(self.0 & ((1 << $frac) - 1)) }
            pub const fn abs(self) -> Self { Self(self.0.wrapping_abs()) }
            pub const fn is_negative(self) -> bool { self.0 < 0 }
            /// A ratio such as `from_ratio(1, 3)`. Panics if `den` is zero.
            pub const fn from_ratio(num: $raw, den: $raw) -> Self {
                Self((((num as $wide) << $frac) / den as $wide) as $raw)
            }
            /// Saturates at the range limits; NaN becomes zero.
            pub fn from_f32(x: f32) -> Self { Self((x * (1u32 << $frac) as f32) as $raw) }
            pub fn to_f32(self) -> f32 { self.0 as f32 / (1u32 << $frac) as f32 }
            /// Multiply by an integer without widening.
            pub const fn mul_int(self, n: $raw) -> Self { Self(self.0.wrapping_mul(n)) }
            pub fn checked_div(self, rhs: Self) -> Option<Self> {
                if rhs.0 == 0 { None } else { Some(self / rhs) }
            }
            pub fn saturating_add(self, rhs: Self) -> Self { Self(self.0.saturating_add(rhs.0)) }
            pub fn saturating_sub(self, rhs: Self) -> Self { Self(self.0.saturating_sub(rhs.0)) }
            /// Linear interpolation: `self` at t = 0, `other` at t = 1.
            pub fn lerp(self, other: Self, t: Self) -> Self { self + (other - self) * t }
            /// Square root, rounded down. Negative inputs give zero.
            pub fn sqrt(self) -> Self {
                if self.0 <= 0 { return Self::ZERO; }
                // Integer square root of the value scaled by 2^FRAC, bit by bit.
                let n = (self.0 as $uwide) << $frac;
                let mut bit: $uwide = 1 << ((<$uwide>::BITS - 1 - n.leading_zeros()) & !1);
                let (mut x, mut rest) = (0 as $uwide, n);
                while bit != 0 {
                    if rest >= x + bit {
                        rest -= x + bit;
                        x = (x >> 1) + bit;
                    } else {
                        x >>= 1;
                    }
                    bit >>= 2;
                }
                Self(x as $raw)
            }
            /// Sine of a binary angle (65536 = one turn).
            pub fn sin(turns: u16) -> Self { Self((sine_q16(turns) >> (16 - $frac)) as $raw) }
            /// Cosine of a binary angle (65536 = one turn).
            pub fn cos(turns: u16) -> Self { Self::sin(turns.wrapping_add(0x4000)) }
        }

        impl Add for $name {
            type Output = Self;
            #[inline] fn add(self, rhs: Self) -> Self { Self(self.0.wrapping_add(rhs.0)) }
        }
        impl Sub for $name {
            type Output = Self;
            #[inline] fn sub(self, rhs: Self) -> Self { Self(self.0.wrapping_sub(rhs.0)) }
        }
        impl Mul for $name {
            type Output = Self;
            #[inline] fn mul(self, rhs: Self) -> Self { Self(((self.0 as $wide * rhs.0 as $wide) >> $frac) as $raw) }
        }
        impl Div for $name {
            type Output = Self;
            #[inline] fn div(self, rhs: Self) -> Self { Self((((self.0 as $wide) << $frac) / rhs.0 as $wide) as $raw) }
        }
        impl Neg for $name {
            type Output = Self;
            #[inline] fn neg(self) -> Self { Self(self.0.wrapping_neg()) }
        }
        impl AddAssign for $name { #[inline] fn add_assign(&mut self, rhs: Self) { *self = *self + rhs; } }
        impl SubAssign for $name { #[inline] fn sub_assign(&mut self, rhs: Self) { *self = *self - rhs; } }
        impl MulAssign for $name { #[inline] fn mul_assign(&mut self, rhs: Self) { *self = *self * rhs; } }
        impl DivAssign for $name { #[inline] fn div_assign(&mut self, rhs: Self) { *self = *self / rhs; } }

        /// Decimal with four places, truncated toward zero, e.g. `-1.5000`.
        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
                let magnitude = (self.0 as $wide).unsigned_abs();
                let whole = magnitude >> $frac;
                let part = ((magnitude & ((1 << $frac) - 1)) * 10000) >> $frac;
                let sign = if self.0 < 0 { "-" } else { "" };
                write!(f, "{sign}{whole}.{part:04}")
            }
        }
        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { fmt::Display::fmt(self, f) }
        }
    };
}

fixed_point!(
    /// Q16.16 fixed point in an `i32`.
    Fx16, i32, i64, u64, 16
);
fixed_point!(
    /// Q8.8 fixed point in an `i16`. Cheap to multiply on the eZ80.
    Fx8, i16, i32, u32, 8
);

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::string::ToString;

    #[test]
    fn arithmetic() {
        let a = Fx16::from_ratio(3, 2);
        let b = Fx16::from_int(-2);
        assert_eq!((a * b).to_f32(), -3.0);
        assert_eq!((b / a).to_bits(), -87381);
        assert_eq!((a + b).to_string(), "-0.5000");
        assert_eq!(Fx16::from_f32(-0.25).floor(), -1);
        assert_eq!(Fx16::from_f32(-0.25).ceil(), 0);
        assert_eq!(Fx16::from_f32(2.5).round(), 3);
        assert_eq!(Fx16::from_f32(-2.5).round(), -2);
        assert_eq!(Fx16::from_f32(-1.75).fract().to_f32(), 0.25);
        assert_eq!(Fx16::from_int(2).sqrt().to_bits(), 92681);
        assert_eq!(Fx16::from_int(30000).sqrt().floor(), 173);
        assert_eq!(Fx8::from_int(9).sqrt(), Fx8::from_int(3));
        assert_eq!(Fx8::from_ratio(1, 3).to_string(), "0.3320");
        assert_eq!(Fx8::MAX + Fx8::EPSILON, Fx8::MIN);
        assert_eq!(Fx8::from_f32(1e9), Fx8::MAX);
        assert_eq!(Fx16::ONE.checked_div(Fx16::ZERO), None);
        assert_eq!(Fx16::ZERO.lerp(Fx16::from_int(10), Fx16::HALF), Fx16::from_int(5));
    }

    #[test]
    fn square_roots() {
        let mut raw = 1i32;
        while raw > 0 {
            let exact = ((raw as f64) * 65536.0).sqrt().floor() as i32;
            assert_eq!(Fx16::from_bits(raw).sqrt().to_bits(), exact, "{raw}");
            raw = raw.wrapping_mul(3).wrapping_add(1);
        }
        for raw in 1..=i16::MAX {
            let exact = ((raw as f64) * 256.0).sqrt().floor() as i16;
            assert_eq!(Fx8::from_bits(raw).sqrt().to_bits(), exact, "{raw}");
        }
    }

    #[test]
    fn trigonometry() {
        for t in (0..=65535u16).step_by(97) {
            let exact = (t as f64 / 65536.0 * core::f64::consts::TAU).sin();
            assert!((Fx16::sin(t).to_f32() as f64 - exact).abs() < 3e-4, "{t}");
            let exact = (t as f64 / 65536.0 * core::f64::consts::TAU).cos();
            assert!((Fx8::cos(t).to_f32() as f64 - exact).abs() < 6e-3, "{t}");
        }
        assert_eq!(Fx16::sin(0x4000), Fx16::ONE);
        assert_eq!(Fx16::sin(0xc000), -Fx16::ONE);
    }
}
