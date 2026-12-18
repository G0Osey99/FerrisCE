// LLVM runtime helpers that CEdev's C runtime does not provide. CEdev
// supplies the ordinary arithmetic and memory helpers at final link.
// ferrisce-ld links this crate whole, because the backend introduces these
// calls only after bitcode linking.
#![feature(compiler_builtins)]
#![compiler_builtins]
#![no_std]

// CE LLVM's GlobalISel lowering of G_SMULO passes a 4-byte stack slot and
// loads the flag as an i32 (Z80LegalizerInfo.cpp), although C int is 24
// bits here. Writing an i32 keeps the backend's load fully defined.
type Flag = i32;

/// Signed 32-bit multiply that reports overflow (smul.with.overflow.i32).
#[no_mangle]
pub extern "C" fn __mulosi4(a: i32, b: i32, overflow: &mut Flag) -> i32 {
    let product = (a as i64).wrapping_mul(b as i64);
    *overflow = (product != product as i32 as i64) as Flag;
    product as i32
}

/// Signed 64-bit multiply that reports overflow (smul.with.overflow.i64).
#[no_mangle]
pub extern "C" fn __mulodi4(a: i64, b: i64, overflow: &mut Flag) -> i64 {
    let negative = (a < 0) != (b < 0);
    let (ua, ub) = (a.unsigned_abs(), b.unsigned_abs());
    let product = ua.wrapping_mul(ub);
    let wrapped = ua != 0 && product / ua != ub;
    let limit = if negative { 1u64 << 63 } else { (1u64 << 63) - 1 };
    *overflow = (wrapped || product > limit) as Flag;
    if negative { product.wrapping_neg() as i64 } else { product as i64 }
}

// IEEE-correct float support for the eZ80 backend's -z80-ieee-float mode.
// The TI-OS f32 routines flush subnormals, saturate overflow to 0x7fffffff
// instead of infinity and have no NaN; the flag-based compares treat NaN as
// ordered and -0.0 != 0.0. These helpers replace them for Rust code.
//
// f32 arithmetic, compares, negation and 32-bit integer conversions are
// eZ80 assembly in compiler/rt/ferrisce_f32.s (ferrisce-ld adds it to every
// program). This file keeps the rarer helpers: f64 compares, fmod and the
// 64-bit integer to f32 conversions. tests/floats compares all of them bit
// for bit with the host.

/// 0 equal, 1 greater, 2 less, 3 unordered (see Z80LegalizerInfo.cpp).
#[inline(always)]
fn order64(a: u64, b: u64) -> u8 {
    let (ma, mb) = (a & 0x7fff_ffff_ffff_ffff, b & 0x7fff_ffff_ffff_ffff);
    if ma > 0x7ff0_0000_0000_0000 || mb > 0x7ff0_0000_0000_0000 {
        return 3;
    }
    if ma | mb == 0 {
        return 0;
    }
    let ka = if a >> 63 != 0 { -(ma as i64) } else { ma as i64 };
    let kb = if b >> 63 != 0 { -(mb as i64) } else { mb as i64 };
    if ka == kb { 0 } else if ka > kb { 1 } else { 2 }
}

#[no_mangle]
pub extern "C" fn __ferrisce_fcmp64(a: f64, b: f64) -> u8 {
    order64(a.to_bits(), b.to_bits())
}

macro_rules! fmod_bits {
    // musl's integer-only fmod, generic over the float layout.
    ($name:ident, $u:ty, $i:ty, $f:ty, $bits:expr, $mant:expr, $expmax:expr) => {
        #[no_mangle]
        pub extern "C" fn $name(x: $f, y: $f) -> $f {
            const ONE: $u = 1;
            let (xi, yi) = (x.to_bits(), y.to_bits());
            let mut ex = ((xi >> $mant) & $expmax) as $i;
            let mut ey = ((yi >> $mant) & $expmax) as $i;
            let sign = xi & (ONE << ($bits - 1));
            let nan = <$f>::from_bits((($expmax as $u) << $mant) | (ONE << ($mant - 1)));
            let (ax, ay) = (xi << 1, yi << 1);
            if ay == 0 || ay > ((($expmax as $u) << $mant) << 1) || ex == $expmax as $i {
                return nan;
            }
            if ax <= ay {
                return if ax == ay { <$f>::from_bits(sign) } else { x };
            }
            let mut ux = xi;
            let mut uy = yi;
            if ex == 0 {
                let mut i = ux << ($bits - $mant);
                while i >> ($bits - 1) == 0 {
                    ex -= 1;
                    i <<= 1;
                }
                ux <<= (1 - ex) as u32;
            } else {
                ux &= <$u>::MAX >> ($bits - $mant);
                ux |= ONE << $mant;
            }
            if ey == 0 {
                let mut i = uy << ($bits - $mant);
                while i >> ($bits - 1) == 0 {
                    ey -= 1;
                    i <<= 1;
                }
                uy <<= (1 - ey) as u32;
            } else {
                uy &= <$u>::MAX >> ($bits - $mant);
                uy |= ONE << $mant;
            }
            while ex > ey {
                let i = ux.wrapping_sub(uy);
                if i >> ($bits - 1) == 0 {
                    if i == 0 {
                        return <$f>::from_bits(sign);
                    }
                    ux = i;
                }
                ux <<= 1;
                ex -= 1;
            }
            let i = ux.wrapping_sub(uy);
            if i >> ($bits - 1) == 0 {
                if i == 0 {
                    return <$f>::from_bits(sign);
                }
                ux = i;
            }
            while ux >> $mant == 0 {
                ux <<= 1;
                ex -= 1;
            }
            if ex > 0 {
                ux -= ONE << $mant;
                ux |= (ex as $u) << $mant;
            } else {
                ux >>= (1 - ex) as u32;
            }
            <$f>::from_bits(ux | sign)
        }
    };
}

fmod_bits!(__ferrisce_fmod, u64, i32, f64, 64, 52, 0x7ff);
fmod_bits!(__ferrisce_fmodf, u32, i32, f32, 32, 23, 0xff);

/// Correctly rounded (ties to even) u64 to f32 bits.
#[inline(always)]
fn u64_to_f32_bits(x: u64) -> u32 {
    if x == 0 {
        return 0;
    }
    let mut e = 63 - x.leading_zeros();
    let mut m = if e <= 23 {
        (x << (23 - e)) as u32
    } else {
        let shift = e - 23;
        let m = (x >> shift) as u32;
        let rest = x & ((1u64 << shift) - 1);
        let half = 1u64 << (shift - 1);
        if rest > half || (rest == half && m & 1 == 1) { m + 1 } else { m }
    };
    if m == 1 << 24 {
        m >>= 1;
        e += 1;
    }
    ((e + 127) << 23) | (m & 0x7f_ffff)
}

#[no_mangle]
pub extern "C" fn __ferrisce_ulltof(x: u64) -> f32 {
    f32::from_bits(u64_to_f32_bits(x))
}

#[no_mangle]
pub extern "C" fn __ferrisce_lltof(x: i64) -> f32 {
    let sign = if x < 0 { 0x8000_0000 } else { 0 };
    f32::from_bits(u64_to_f32_bits(x.unsigned_abs()) | sign)
}
