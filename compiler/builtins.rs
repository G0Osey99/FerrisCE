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
// f32 arithmetic uses the u32 soft-float below (algorithms from compiler-rt's
// fp_add_impl/fp_mul_impl; division is exact long division). Results are
// correctly rounded to nearest, ties to even, with subnormals, infinities and
// quiet NaNs. tests/floats compares them bit for bit with the host.

/// 0 equal, 1 greater, 2 less, 3 unordered (see Z80LegalizerInfo.cpp).
#[inline(always)]
fn order32(a: u32, b: u32) -> u8 {
    let (ma, mb) = (a & 0x7fff_ffff, b & 0x7fff_ffff);
    if ma > 0x7f80_0000 || mb > 0x7f80_0000 {
        return 3;
    }
    if ma | mb == 0 {
        return 0;
    }
    let ka = if a >> 31 != 0 { -(ma as i32) } else { ma as i32 };
    let kb = if b >> 31 != 0 { -(mb as i32) } else { mb as i32 };
    if ka == kb { 0 } else if ka > kb { 1 } else { 2 }
}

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
pub extern "C" fn __ferrisce_fcmp32(a: f32, b: f32) -> u8 {
    order32(a.to_bits(), b.to_bits())
}

#[no_mangle]
pub extern "C" fn __ferrisce_fcmp64(a: f64, b: f64) -> u8 {
    order64(a.to_bits(), b.to_bits())
}

const SIGN: u32 = 0x8000_0000;
const INF: u32 = 0x7f80_0000;
const MANT: u32 = 0x007f_ffff;
const IMPLICIT: u32 = 0x0080_0000;
const QUIET: u32 = 0x0040_0000;
const QNAN: u32 = INF | QUIET;

/// Normalize a subnormal significand; returns the adjusted exponent.
#[inline(always)]
fn normalize(sig: &mut u32) -> i32 {
    let shift = sig.leading_zeros() as i32 - IMPLICIT.leading_zeros() as i32;
    *sig <<= shift;
    1 - shift
}

/// Pack a significand with 3 guard/round/sticky bits (implicit bit at
/// IMPLICIT << 3) and a biased exponent, rounding to nearest even.
#[inline(always)]
fn pack(sign: u32, mut exp: i32, mut sig: u32) -> u32 {
    if exp >= 0xff {
        return INF | sign;
    }
    if exp <= 0 {
        let shift = (1 - exp) as u32;
        sig = if shift < 32 { (sig >> shift) | (sig << (32 - shift) != 0) as u32 } else { (sig != 0) as u32 };
        exp = 0;
    }
    let grs = sig & 7;
    let mut r = ((sig >> 3) & MANT) | ((exp as u32) << 23) | sign;
    if grs > 4 || (grs == 4 && r & 1 == 1) {
        r += 1;
    }
    r
}

fn add_bits(a: u32, b: u32) -> u32 {
    let (a_abs, b_abs) = (a & !SIGN, b & !SIGN);
    if a_abs.wrapping_sub(1) >= INF - 1 || b_abs.wrapping_sub(1) >= INF - 1 {
        if a_abs > INF {
            return a | QUIET;
        }
        if b_abs > INF {
            return b | QUIET;
        }
        if a_abs == INF {
            return if a ^ b == SIGN { QNAN } else { a };
        }
        if b_abs == INF {
            return b;
        }
        if a_abs == 0 {
            return if b_abs == 0 { a & b } else { b };
        }
        if b_abs == 0 {
            return a;
        }
    }
    let (a, b) = if b_abs > a_abs { (b, a) } else { (a, b) };
    let mut a_exp = ((a >> 23) & 0xff) as i32;
    let mut b_exp = ((b >> 23) & 0xff) as i32;
    let mut a_sig = a & MANT;
    let mut b_sig = b & MANT;
    if a_exp == 0 {
        a_exp = normalize(&mut a_sig);
    }
    if b_exp == 0 {
        b_exp = normalize(&mut b_sig);
    }
    let sign = a & SIGN;
    a_sig = (a_sig | IMPLICIT) << 3;
    b_sig = (b_sig | IMPLICIT) << 3;
    let align = (a_exp - b_exp) as u32;
    if align != 0 {
        b_sig = if align < 32 { (b_sig >> align) | (b_sig << (32 - align) != 0) as u32 } else { 1 };
    }
    if (a ^ b) & SIGN != 0 {
        a_sig -= b_sig;
        if a_sig == 0 {
            return 0;
        }
        if a_sig < IMPLICIT << 3 {
            let shift = a_sig.leading_zeros() as i32 - (IMPLICIT << 3).leading_zeros() as i32;
            a_sig <<= shift;
            a_exp -= shift;
        }
    } else {
        a_sig += b_sig;
        if a_sig & (IMPLICIT << 4) != 0 {
            a_sig = (a_sig >> 1) | (a_sig & 1);
            a_exp += 1;
        }
    }
    pack(sign, a_exp, a_sig)
}

fn mul_bits(a: u32, b: u32) -> u32 {
    let mut a_exp = ((a >> 23) & 0xff) as i32;
    let mut b_exp = ((b >> 23) & 0xff) as i32;
    let sign = (a ^ b) & SIGN;
    let mut a_sig = a & MANT;
    let mut b_sig = b & MANT;
    if (a_exp - 1) as u32 >= 0xfe || (b_exp - 1) as u32 >= 0xfe {
        let (a_abs, b_abs) = (a & !SIGN, b & !SIGN);
        if a_abs > INF {
            return a | QUIET;
        }
        if b_abs > INF {
            return b | QUIET;
        }
        if a_abs == INF {
            return if b_abs != 0 { a_abs | sign } else { QNAN };
        }
        if b_abs == INF {
            return if a_abs != 0 { b_abs | sign } else { QNAN };
        }
        if a_abs == 0 || b_abs == 0 {
            return sign;
        }
        if a_exp == 0 {
            a_exp = normalize(&mut a_sig);
        }
        if b_exp == 0 {
            b_exp = normalize(&mut b_sig);
        }
    }
    let product = ((a_sig | IMPLICIT) as u64) * ((b_sig | IMPLICIT) as u64);
    // product is in [2^46, 2^48): keep 24 bits plus guard, round and sticky.
    let mut exp = a_exp + b_exp - 127;
    let shift = if product >> 47 != 0 {
        exp += 1;
        21
    } else {
        20
    };
    let sig = (product >> shift) as u32 | (product & ((1u64 << shift) - 1) != 0) as u32;
    pack(sign, exp, sig)
}

fn div_bits(a: u32, b: u32) -> u32 {
    let mut a_exp = ((a >> 23) & 0xff) as i32;
    let mut b_exp = ((b >> 23) & 0xff) as i32;
    let sign = (a ^ b) & SIGN;
    let mut a_sig = a & MANT;
    let mut b_sig = b & MANT;
    if (a_exp - 1) as u32 >= 0xfe || (b_exp - 1) as u32 >= 0xfe {
        let (a_abs, b_abs) = (a & !SIGN, b & !SIGN);
        if a_abs > INF {
            return a | QUIET;
        }
        if b_abs > INF {
            return b | QUIET;
        }
        if a_abs == INF {
            return if b_abs == INF { QNAN } else { INF | sign };
        }
        if b_abs == INF {
            return sign;
        }
        if a_abs == 0 {
            return if b_abs == 0 { QNAN } else { sign };
        }
        if b_abs == 0 {
            return INF | sign;
        }
        if a_exp == 0 {
            a_exp = normalize(&mut a_sig);
        }
        if b_exp == 0 {
            b_exp = normalize(&mut b_sig);
        }
    }
    let mut rem = a_sig | IMPLICIT;
    let div = b_sig | IMPLICIT;
    let mut exp = a_exp - b_exp + 127;
    if rem < div {
        rem <<= 1;
        exp -= 1;
    }
    // 26 quotient bits: 24 significant, guard and round. Sticky from the rest.
    let mut q = 0u32;
    for _ in 0..26 {
        q <<= 1;
        if rem >= div {
            rem -= div;
            q |= 1;
        }
        rem <<= 1;
    }
    pack(sign, exp, (q << 1) | (rem != 0) as u32)
}

#[no_mangle]
pub extern "C" fn __ferrisce_fadd(a: f32, b: f32) -> f32 {
    f32::from_bits(add_bits(a.to_bits(), b.to_bits()))
}

#[no_mangle]
pub extern "C" fn __ferrisce_fsub(a: f32, b: f32) -> f32 {
    f32::from_bits(add_bits(a.to_bits(), b.to_bits() ^ SIGN))
}

#[no_mangle]
pub extern "C" fn __ferrisce_fmul(a: f32, b: f32) -> f32 {
    f32::from_bits(mul_bits(a.to_bits(), b.to_bits()))
}

#[no_mangle]
pub extern "C" fn __ferrisce_fdiv(a: f32, b: f32) -> f32 {
    f32::from_bits(div_bits(a.to_bits(), b.to_bits()))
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

#[no_mangle]
pub extern "C" fn __ferrisce_ftoul(a: f32) -> u32 {
    // Truncate toward zero. rustc clamps casts first, so a is NaN-free and
    // within [0, 2^32) here; anything else is undefined like LLVM's fptoui.
    let bits = a.to_bits();
    let exp = ((bits >> 23) & 0xff) as i32 - 127;
    if bits & SIGN != 0 || exp < 0 {
        return 0;
    }
    let sig = (bits & MANT) | IMPLICIT;
    if exp >= 23 { sig << (exp - 23) as u32 } else { sig >> (23 - exp) as u32 }
}

#[no_mangle]
pub extern "C" fn __ferrisce_fneg(a: f32) -> f32 {
    f32::from_bits(core::hint::black_box(a.to_bits()) ^ 0x8000_0000)
}

/// Correctly rounded (ties to even) u32 to f32 bits.
#[inline(always)]
fn u32_to_f32_bits(x: u32) -> u32 {
    if x == 0 {
        return 0;
    }
    let mut e = 31 - x.leading_zeros();
    let mut m = if e <= 23 {
        x << (23 - e)
    } else {
        let shift = e - 23;
        let m = x >> shift;
        let rest = x & ((1 << shift) - 1);
        let half = 1 << (shift - 1);
        if rest > half || (rest == half && m & 1 == 1) { m + 1 } else { m }
    };
    if m == 1 << 24 {
        m >>= 1;
        e += 1;
    }
    ((e + 127) << 23) | (m & MANT)
}

#[no_mangle]
pub extern "C" fn __ferrisce_ultof(x: u32) -> f32 {
    f32::from_bits(u32_to_f32_bits(x))
}

#[no_mangle]
pub extern "C" fn __ferrisce_ltof(x: i32) -> f32 {
    let sign = if x < 0 { SIGN } else { 0 };
    f32::from_bits(u32_to_f32_bits(x.unsigned_abs()) | sign)
}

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
