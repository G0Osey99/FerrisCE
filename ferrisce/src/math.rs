//! Floating-point math for `f32` and `f64` without `std`.
//!
//! `use ferrisce::math::Float;` adds the usual methods (`sqrt`, `sin`,
//! `atan2`, `powf`, ...). On the calculator the core approximations come
//! from CEdev's libc, the routines a C program links: `f32` uses the
//! `float` functions and `f64` the 64-bit `long double` ones. Rust wraps
//! them so results follow IEEE 754 where CEdev does not:
//!
//! - NaN, infinity, signed zero and domain errors (`sqrt(-1)`, `ln(0)`,
//!   `asin(2)`) give the IEEE results. CEdev's `sqrtf(-1)` returns 1 and
//!   `expf(100)` a tiny subnormal instead of infinity.
//! - Subnormal inputs and results are rescaled, since CEdev flushes them.
//! - Trigonometric arguments are reduced to [-π/4, π/4] first (three-part
//!   Cody–Waite, in `f64` beyond 8192 for `f32`). CEdev's own reduction is
//!   off by up to 2e-4 at 10^4 radians.
//! - `floor`, `ceil`, `round`, `trunc`, `abs`, `hypot` and integer
//!   powers are implemented in Rust and are exact or correctly scaled.
//!
//! Measured `f32` accuracy in CEmu: `sqrt` 0.5 ulp, `ln` and `atan` about
//! 1 ulp, `log10` and `asin` about 2, `sin`, `cos` and `tan` at most 3.3 (to
//! 20,000 radians) and `exp` about 1e-6 × |x| relative. Host builds call the platform libm, so
//! expect last-bit differences between host and device.
//!
//! On a std host the inherent methods of `f32` and `f64` take precedence.

mod single {
    extern "C" {
        #[cfg_attr(target_arch = "ez80", link_name = "sqrtf")]
        #[cfg_attr(not(target_arch = "ez80"), link_name = "sqrtf")]
        pub fn sqrt(x: f32) -> f32;
        #[cfg_attr(target_arch = "ez80", link_name = "sinf")]
        #[cfg_attr(not(target_arch = "ez80"), link_name = "sinf")]
        pub fn sin(x: f32) -> f32;
        #[cfg_attr(target_arch = "ez80", link_name = "cosf")]
        #[cfg_attr(not(target_arch = "ez80"), link_name = "cosf")]
        pub fn cos(x: f32) -> f32;
        #[cfg_attr(target_arch = "ez80", link_name = "tanf")]
        #[cfg_attr(not(target_arch = "ez80"), link_name = "tanf")]
        pub fn tan(x: f32) -> f32;
        #[cfg_attr(target_arch = "ez80", link_name = "asinf")]
        #[cfg_attr(not(target_arch = "ez80"), link_name = "asinf")]
        pub fn asin(x: f32) -> f32;
        #[cfg_attr(target_arch = "ez80", link_name = "acosf")]
        #[cfg_attr(not(target_arch = "ez80"), link_name = "acosf")]
        pub fn acos(x: f32) -> f32;
        #[cfg_attr(target_arch = "ez80", link_name = "atanf")]
        #[cfg_attr(not(target_arch = "ez80"), link_name = "atanf")]
        pub fn atan(x: f32) -> f32;
        #[cfg_attr(target_arch = "ez80", link_name = "atan2f")]
        #[cfg_attr(not(target_arch = "ez80"), link_name = "atan2f")]
        pub fn atan2(x: f32, y: f32) -> f32;
        #[cfg_attr(target_arch = "ez80", link_name = "expf")]
        #[cfg_attr(not(target_arch = "ez80"), link_name = "expf")]
        pub fn exp(x: f32) -> f32;
        #[cfg_attr(target_arch = "ez80", link_name = "logf")]
        #[cfg_attr(not(target_arch = "ez80"), link_name = "logf")]
        pub fn log(x: f32) -> f32;
        #[cfg_attr(target_arch = "ez80", link_name = "log10f")]
        #[cfg_attr(not(target_arch = "ez80"), link_name = "log10f")]
        pub fn log10(x: f32) -> f32;
        #[cfg_attr(target_arch = "ez80", link_name = "fmodf")]
        #[cfg_attr(not(target_arch = "ez80"), link_name = "fmodf")]
        pub fn fmod(x: f32, y: f32) -> f32;
    }
}

mod double {
    extern "C" {
        #[cfg_attr(target_arch = "ez80", link_name = "sqrtl")]
        #[cfg_attr(not(target_arch = "ez80"), link_name = "sqrt")]
        pub fn sqrt(x: f64) -> f64;
        #[cfg_attr(target_arch = "ez80", link_name = "sinl")]
        #[cfg_attr(not(target_arch = "ez80"), link_name = "sin")]
        pub fn sin(x: f64) -> f64;
        #[cfg_attr(target_arch = "ez80", link_name = "cosl")]
        #[cfg_attr(not(target_arch = "ez80"), link_name = "cos")]
        pub fn cos(x: f64) -> f64;
        #[cfg_attr(target_arch = "ez80", link_name = "tanl")]
        #[cfg_attr(not(target_arch = "ez80"), link_name = "tan")]
        pub fn tan(x: f64) -> f64;
        #[cfg_attr(target_arch = "ez80", link_name = "asinl")]
        #[cfg_attr(not(target_arch = "ez80"), link_name = "asin")]
        pub fn asin(x: f64) -> f64;
        #[cfg_attr(target_arch = "ez80", link_name = "acosl")]
        #[cfg_attr(not(target_arch = "ez80"), link_name = "acos")]
        pub fn acos(x: f64) -> f64;
        #[cfg_attr(target_arch = "ez80", link_name = "atanl")]
        #[cfg_attr(not(target_arch = "ez80"), link_name = "atan")]
        pub fn atan(x: f64) -> f64;
        #[cfg_attr(target_arch = "ez80", link_name = "atan2l")]
        #[cfg_attr(not(target_arch = "ez80"), link_name = "atan2")]
        pub fn atan2(x: f64, y: f64) -> f64;
        #[cfg_attr(target_arch = "ez80", link_name = "expl")]
        #[cfg_attr(not(target_arch = "ez80"), link_name = "exp")]
        pub fn exp(x: f64) -> f64;
        #[cfg_attr(target_arch = "ez80", link_name = "logl")]
        #[cfg_attr(not(target_arch = "ez80"), link_name = "log")]
        pub fn log(x: f64) -> f64;
        #[cfg_attr(target_arch = "ez80", link_name = "log10l")]
        #[cfg_attr(not(target_arch = "ez80"), link_name = "log10")]
        pub fn log10(x: f64) -> f64;
        #[cfg_attr(target_arch = "ez80", link_name = "fmodl")]
        #[cfg_attr(not(target_arch = "ez80"), link_name = "fmod")]
        pub fn fmod(x: f64, y: f64) -> f64;
    }
}

/// Elementary functions for `f32` and `f64`. Angles are in radians.
pub trait Float: Copy {
    fn sqrt(self) -> Self;
    fn sin(self) -> Self;
    fn cos(self) -> Self;
    fn tan(self) -> Self;
    fn asin(self) -> Self;
    fn acos(self) -> Self;
    fn atan(self) -> Self;
    /// Angle of the point (`other`, `self`), as `f32::atan2` in std.
    fn atan2(self, other: Self) -> Self;
    fn exp(self) -> Self;
    /// Natural logarithm.
    fn ln(self) -> Self;
    fn log10(self) -> Self;
    fn powf(self, n: Self) -> Self;
    /// Integer power by repeated squaring.
    fn powi(self, n: i32) -> Self;
    fn floor(self) -> Self;
    fn ceil(self) -> Self;
    /// Round half away from zero.
    fn round(self) -> Self;
    fn trunc(self) -> Self;
    fn fract(self) -> Self;
    fn abs(self) -> Self;
    fn signum(self) -> Self;
    fn copysign(self, sign: Self) -> Self;
    fn hypot(self, other: Self) -> Self;
    /// Remainder with the sign of `self`, as the `%` operator.
    fn fmod(self, other: Self) -> Self;
    fn sin_cos(self) -> (Self, Self);
}

/// Reduce x to r in [-π/4, π/4] with x = r + k·π/2. Returns (k mod 4, r).
fn reduce32(x: f32) -> (u8, f32) {
    if Float::abs(x) <= 8192.0 {
        // π/2 split so that k·P1 and k·P2 are exact for k < 2^13.
        const P1: f32 = 1.5703125;
        const P2: f32 = 4.837512969970703125e-4;
        const P3: f32 = 7.549789954891882e-8;
        let k = Float::round(x * core::f32::consts::FRAC_2_PI);
        (k as i32 as u8 & 3, ((x - k * P1) - k * P2) - k * P3)
    } else {
        let (q, r) = reduce64(x as f64);
        (q, r as f32)
    }
}

fn reduce64(x: f64) -> (u8, f64) {
    const P1: f64 = 1.570_796_251_296_997_070_31;
    const P2: f64 = 7.549_789_415_861_596_353_36e-8;
    const P3: f64 = 5.390_302_858_158_119_029_04e-15;
    let k = Float::round(x * core::f64::consts::FRAC_2_PI);
    (k as i64 as u8 & 3, ((x - k * P1) - k * P2) - k * P3)
}

macro_rules! float {
    ($t:ident, $bits:ty, $m:ident, $reduce:ident, mant: $mant:expr, scale: $scale:expr,
     ln_max: $ln_max:expr, ln_min_normal: $ln_norm:expr, ln_min: $ln_min:expr) => {
        impl Float for $t {
            fn sqrt(self) -> Self {
                if self.is_nan() || self < 0.0 { return <$t>::NAN; }
                if self == 0.0 || self.is_infinite() { return self; }
                if self.is_subnormal() {
                    // sqrt(x·2^2s) · 2^-s
                    let up = <$t>::from_bits((($scale * 2 + <$t>::MAX_EXP as $bits - 1) as $bits) << $mant);
                    let down = <$t>::from_bits((((<$t>::MAX_EXP - 1) - $scale) as $bits) << $mant);
                    return unsafe { $m::sqrt(self * up) } * down;
                }
                unsafe { $m::sqrt(self) }
            }
            fn sin(self) -> Self {
                if !self.is_finite() { return <$t>::NAN; }
                if Float::abs(self) <= core::$t::consts::FRAC_PI_4 { return unsafe { $m::sin(self) }; }
                let (q, r) = $reduce(self);
                let v = unsafe { if q & 1 == 0 { $m::sin(r) } else { $m::cos(r) } };
                if q & 2 == 0 { v } else { -v }
            }
            fn cos(self) -> Self {
                if !self.is_finite() { return <$t>::NAN; }
                if Float::abs(self) <= core::$t::consts::FRAC_PI_4 { return unsafe { $m::cos(self) }; }
                let (q, r) = $reduce(self);
                let v = unsafe { if q & 1 == 0 { $m::cos(r) } else { $m::sin(r) } };
                if (q + 1) & 2 == 0 { v } else { -v }
            }
            fn tan(self) -> Self {
                if !self.is_finite() { return <$t>::NAN; }
                if Float::abs(self) <= core::$t::consts::FRAC_PI_4 { return unsafe { $m::tan(self) }; }
                let (q, r) = $reduce(self);
                let t = unsafe { $m::tan(r) };
                if q & 1 == 0 { t } else { -1.0 / t }
            }
            fn asin(self) -> Self {
                if !(Float::abs(self) <= 1.0) { return <$t>::NAN; }
                unsafe { $m::asin(self) }
            }
            fn acos(self) -> Self {
                if !(Float::abs(self) <= 1.0) { return <$t>::NAN; }
                unsafe { $m::acos(self) }
            }
            fn atan(self) -> Self {
                if self.is_nan() { return self; }
                if self.is_infinite() { return Float::copysign(core::$t::consts::FRAC_PI_2, self); }
                unsafe { $m::atan(self) }
            }
            fn atan2(self, other: Self) -> Self {
                use core::$t::consts::{FRAC_PI_2, FRAC_PI_4, PI};
                let (y, x) = (self, other);
                if y.is_nan() || x.is_nan() { return <$t>::NAN; }
                let west = x.is_sign_negative();
                if y == 0.0 { return if west { Float::copysign(PI, y) } else { y }; }
                if x.is_infinite() {
                    let a = if y.is_infinite() { if west { 3.0 * FRAC_PI_4 } else { FRAC_PI_4 } }
                            else if west { PI } else { 0.0 };
                    return Float::copysign(a, y);
                }
                if x == 0.0 || y.is_infinite() { return Float::copysign(FRAC_PI_2, y); }
                unsafe { $m::atan2(y, x) }
            }
            fn exp(self) -> Self {
                if self.is_nan() { return self; }
                if self > $ln_max { return <$t>::INFINITY; }
                if self < $ln_min { return 0.0; }
                if self < $ln_norm {
                    // CEdev flushes subnormal results: exp(x + s·ln2) · 2^-s.
                    let down = <$t>::from_bits((((<$t>::MAX_EXP - 1) - $scale) as $bits) << $mant);
                    return unsafe { $m::exp(self + $scale as $t * core::$t::consts::LN_2) } * down;
                }
                unsafe { $m::exp(self) }
            }
            fn ln(self) -> Self {
                if self.is_nan() || self < 0.0 { return <$t>::NAN; }
                if self == 0.0 { return <$t>::NEG_INFINITY; }
                if self.is_infinite() { return self; }
                if self.is_subnormal() {
                    let up = <$t>::from_bits((($scale + <$t>::MAX_EXP as $bits - 1) as $bits) << $mant);
                    return unsafe { $m::log(self * up) } - $scale as $t * core::$t::consts::LN_2;
                }
                unsafe { $m::log(self) }
            }
            fn log10(self) -> Self {
                if self.is_subnormal() || !self.is_normal() { return Float::ln(self) * core::$t::consts::LOG10_E; }
                unsafe { $m::log10(self) }
            }
            fn powf(self, y: Self) -> Self {
                let x = self;
                if y == 0.0 || x == 1.0 { return 1.0; }
                if x.is_nan() || y.is_nan() { return <$t>::NAN; }
                let ay = Float::abs(y);
                let integer = Float::trunc(y) == y;
                // Beyond 2^mant every float is an even integer.
                let odd = integer && ay < (1u64 << $mant) as $t && Float::fmod(y, 2.0) != 0.0;
                let ax = Float::abs(x);
                let sign: $t = if x.is_sign_negative() && odd { -1.0 } else { 1.0 };
                if x < 0.0 && !integer && x.is_finite() && y.is_finite() { return <$t>::NAN; }
                if y.is_infinite() {
                    return if ax == 1.0 { 1.0 } else if (ax < 1.0) == (y < 0.0) { <$t>::INFINITY } else { 0.0 };
                }
                if ax == 0.0 { return sign * if y < 0.0 { <$t>::INFINITY } else { 0.0 }; }
                if ax.is_infinite() { return sign * if y < 0.0 { 0.0 } else { <$t>::INFINITY }; }
                if integer && ay <= 64.0 { return sign * Float::powi(ax, y as i32); }
                sign * Float::exp(y * Float::ln(ax))
            }
            fn powi(self, n: i32) -> Self {
                let mut base = self;
                let mut e = n.unsigned_abs();
                let mut acc: Self = 1.0;
                while e != 0 {
                    if e & 1 != 0 { acc *= base; }
                    base *= base;
                    e >>= 1;
                }
                if n < 0 { 1.0 / acc } else { acc }
            }
            fn trunc(self) -> Self {
                let bits = self.to_bits();
                let e = ((bits >> $mant) & ((1 << (<$bits>::BITS - 1 - $mant)) - 1)) as i32
                    - (<$t>::MAX_EXP - 1);
                if e >= $mant { return self; }
                if e < 0 { return <$t>::from_bits(bits & (1 << (<$bits>::BITS - 1))); }
                <$t>::from_bits(bits & !(((1 as $bits) << ($mant - e)) - 1))
            }
            fn floor(self) -> Self {
                let t = Float::trunc(self);
                if self < t { t - 1.0 } else { t }
            }
            fn ceil(self) -> Self {
                let t = Float::trunc(self);
                if self > t { t + 1.0 } else { t }
            }
            fn round(self) -> Self {
                let t = Float::trunc(self);
                if Float::abs(self - t) >= 0.5 { t + Float::copysign(1.0, self) } else { t }
            }
            #[inline] fn fract(self) -> Self { self - Float::trunc(self) }
            #[inline] fn abs(self) -> Self { <$t>::from_bits(self.to_bits() & !(1 << (<$bits>::BITS - 1))) }
            #[inline]
            fn signum(self) -> Self {
                if self.is_nan() { self } else { Float::copysign(1.0, self) }
            }
            #[inline]
            fn copysign(self, sign: Self) -> Self {
                let mask: $bits = 1 << (<$bits>::BITS - 1);
                <$t>::from_bits((self.to_bits() & !mask) | (sign.to_bits() & mask))
            }
            fn hypot(self, other: Self) -> Self {
                let (a, b) = (Float::abs(self), Float::abs(other));
                if a.is_infinite() || b.is_infinite() { return <$t>::INFINITY; }
                if a.is_nan() || b.is_nan() { return <$t>::NAN; }
                let (big, small) = if a >= b { (a, b) } else { (b, a) };
                if big == 0.0 { return 0.0; }
                let r = small / big;
                big * Float::sqrt(1.0 + r * r)
            }
            fn fmod(self, other: Self) -> Self {
                if self.is_nan() || other.is_nan() || self.is_infinite() || other == 0.0 { return <$t>::NAN; }
                if other.is_infinite() || self == 0.0 { return self; }
                unsafe { $m::fmod(self, other) }
            }
            #[inline] fn sin_cos(self) -> (Self, Self) { (Float::sin(self), Float::cos(self)) }
        }
    };
}

float!(f32, u32, single, reduce32, mant: 23, scale: 24,
       ln_max: 88.722_839, ln_min_normal: -87.336_544, ln_min: -103.972_08);
float!(f64, u64, double, reduce64, mant: 52, scale: 54,
       ln_max: 709.782_712_893_384, ln_min_normal: -708.396_418_532_264_1, ln_min: -745.133_219_101_941_2);

#[cfg(test)]
mod tests {
    use super::Float;

    fn close(a: f64, b: f64, tol: f64) -> bool { (a - b).abs() <= tol * (1.0 + b.abs()) }

    #[test]
    fn single_and_double() {
        let x = 0.7f32;
        assert!(close(Float::sqrt(2.0f32) as f64, 1.4142135, 1e-6));
        assert!(close(Float::atan2(1.0f32, -1.0) as f64, 2.3561945, 1e-6));
        assert!(close(Float::powf(x, 2.5) as f64, 0.40996, 1e-4));
        assert!(close(Float::powi(3.0f64, -2), 1.0 / 9.0, 1e-15));
        assert_eq!(Float::round(-2.5f32), -3.0);
        assert_eq!(Float::abs(-0.0f64).to_bits(), 0);
        assert_eq!(Float::copysign(3.0f32, -0.0), -3.0);
        assert_eq!(Float::fract(-1.25f64), -0.25);
        assert!(close(Float::ln(Float::exp(1.5f64)), 1.5, 1e-15));
        assert!(Float::signum(f32::NAN).is_nan());
    }
}
