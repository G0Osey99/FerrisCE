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

// 128-bit division, remainder and overflow-checked multiplication. The
// backend cannot return an i128 from a call, so it passes operands and the
// result through memory (legalizeMemoryLibcall in Z80LegalizerInfo.cpp).
// Nothing here may use u128 `/`, `%` or overflow-checked multiplication.

fn udivmod128(n: u128, d: u128) -> (u128, u128) {
    if d == 0 {
        return (0, 0); // Rust checks first; LLVM leaves this undefined.
    }
    if d > n {
        return (0, n);
    }
    if n >> 64 == 0 {
        let (n, d) = (n as u64, d as u64);
        return ((n / d) as u128, (n % d) as u128);
    }
    let shift = d.leading_zeros() - n.leading_zeros();
    let mut d = d << shift;
    let mut r = n;
    let mut q = 0u128;
    for _ in 0..=shift {
        q <<= 1;
        if r >= d {
            r -= d;
            q |= 1;
        }
        d >>= 1;
    }
    (q, r)
}

#[no_mangle]
pub unsafe extern "C" fn __ferrisce_udivti(a: *const u128, b: *const u128, r: *mut u128) {
    r.write_unaligned(udivmod128(a.read_unaligned(), b.read_unaligned()).0);
}

#[no_mangle]
pub unsafe extern "C" fn __ferrisce_umodti(a: *const u128, b: *const u128, r: *mut u128) {
    r.write_unaligned(udivmod128(a.read_unaligned(), b.read_unaligned()).1);
}

#[no_mangle]
pub unsafe extern "C" fn __ferrisce_divti(a: *const i128, b: *const i128, r: *mut i128) {
    let (a, b) = (a.read_unaligned(), b.read_unaligned());
    let q = udivmod128(a.unsigned_abs(), b.unsigned_abs()).0;
    r.write_unaligned(if (a < 0) != (b < 0) { q.wrapping_neg() } else { q } as i128);
}

#[no_mangle]
pub unsafe extern "C" fn __ferrisce_modti(a: *const i128, b: *const i128, r: *mut i128) {
    let (a, b) = (a.read_unaligned(), b.read_unaligned());
    let m = udivmod128(a.unsigned_abs(), b.unsigned_abs()).1;
    r.write_unaligned(if a < 0 { m.wrapping_neg() } else { m } as i128);
}

/// Full 64 x 64 -> 128-bit product as (high, low), from 32-bit pieces. It
/// must not use u128 multiplication, which is itself __ferrisce_multi3.
#[inline(never)]
fn mul64x64(a: u64, b: u64) -> (u64, u64) {
    const M: u64 = 0xffff_ffff;
    let (a1, a0, b1, b0) = (a >> 32, a & M, b >> 32, b & M);
    let (p00, p01, p10, p11) = (a0 * b0, a0 * b1, a1 * b0, a1 * b1);
    let mid = (p00 >> 32) + (p01 & M) + (p10 & M);
    (p11 + (p01 >> 32) + (p10 >> 32) + (mid >> 32), (p00 & M) | (mid << 32))
}

#[no_mangle]
pub unsafe extern "C" fn __ferrisce_multi3(a: *const u64, b: *const u64, r: *mut u64) {
    let ((a1, a0), (b1, b0)) = (read_halves(a), read_halves(b));
    let (hi, lo) = mul64x64(a0, b0);
    let hi = hi.wrapping_add(a0.wrapping_mul(b1)).wrapping_add(a1.wrapping_mul(b0));
    write_halves(r, (hi, lo));
}

/// Wrapping product and whether it overflowed, from 64-bit halves.
fn umulo128(a: u128, b: u128) -> (u128, bool) {
    let (a1, a0) = ((a >> 64) as u64, a as u64);
    let (b1, b0) = ((b >> 64) as u64, b as u64);
    let (lo_hi, lo_lo) = mul64x64(a0, b0);
    // At most one cross term is nonzero unless the product overflows.
    let (c1, c0) = mul64x64(a1, b0);
    let (d1, d0) = mul64x64(a0, b1);
    let (cross, cross_carry) = c0.overflowing_add(d0);
    let (hi, carry) = lo_hi.overflowing_add(cross);
    let overflow = (a1 != 0 && b1 != 0) || c1 != 0 || d1 != 0 || cross_carry || carry;
    ((hi as u128) << 64 | lo_lo as u128, overflow)
}

#[no_mangle]
pub unsafe extern "C" fn __ferrisce_umuloti(a: *const u128, b: *const u128, r: *mut u128) -> u8 {
    let (product, overflow) = umulo128(a.read_unaligned(), b.read_unaligned());
    r.write_unaligned(product);
    overflow as u8
}

#[no_mangle]
pub unsafe extern "C" fn __ferrisce_smuloti(a: *const i128, b: *const i128, r: *mut i128) -> u8 {
    let (a, b) = (a.read_unaligned(), b.read_unaligned());
    let negative = (a < 0) != (b < 0);
    let (product, wrapped) = umulo128(a.unsigned_abs(), b.unsigned_abs());
    let limit = if negative { 1u128 << 127 } else { (1u128 << 127) - 1 };
    r.write_unaligned(if negative { product.wrapping_neg() } else { product } as i128);
    (wrapped || product > limit) as u8
}

// i128/u128 <-> f32/f64 conversions, also through memory. LLVM's inline
// expansion of these is tens of kilobytes per cast and miscompiled on this
// target, so they are small libcalls written with u64 halves.

#[inline(always)]
unsafe fn read_halves(p: *const u64) -> (u64, u64) {
    (p.add(1).read_unaligned(), p.read_unaligned())
}

#[inline(always)]
unsafe fn write_halves(p: *mut u64, (hi, lo): (u64, u64)) {
    p.write_unaligned(lo);
    p.add(1).write_unaligned(hi);
}

/// Two's complement negation of a (hi, lo) pair.
#[inline(always)]
fn neg_halves((hi, lo): (u64, u64)) -> (u64, u64) {
    let lo = (!lo).wrapping_add(1);
    ((!hi).wrapping_add((lo == 0) as u64), lo)
}

/// Correctly rounded float bits for a nonzero high half: the value is
/// normalized so bit 127 is set, then `MANT` bits are kept and the rest
/// rounds to nearest even.
#[inline(always)]
fn wide_to_float<const MANT: u32, const BIAS: u64>(hi: u64, lo: u64) -> u64 {
    let n = hi.leading_zeros();
    let (mh, ml) = if n == 0 { (hi, lo) } else { ((hi << n) | (lo >> (64 - n)), lo << n) };
    let drop = 64 - MANT;
    let mut m = mh >> drop;
    let rem = mh & ((1 << drop) - 1);
    let half = 1u64 << (drop - 1);
    let mut e = BIAS + 127 - n as u64;
    if rem > half || (rem == half && (ml != 0 || m & 1 != 0)) {
        m += 1;
        if m == 1 << MANT {
            m >>= 1;
            e += 1;
        }
    }
    (e << (MANT - 1)) | (m & ((1 << (MANT - 1)) - 1))
}

#[inline(always)]
fn halves_to_f64((hi, lo): (u64, u64)) -> u64 {
    if hi == 0 { (lo as f64).to_bits() } else { wide_to_float::<53, 1023>(hi, lo) }
}

#[inline(always)]
fn halves_to_f32((hi, lo): (u64, u64)) -> u32 {
    if hi == 0 { (lo as f32).to_bits() } else { wide_to_float::<24, 127>(hi, lo) as u32 }
}

#[no_mangle]
pub unsafe extern "C" fn __ferrisce_floatuntidf(a: *const u64, r: *mut u64) {
    r.write_unaligned(halves_to_f64(read_halves(a)));
}

#[no_mangle]
pub unsafe extern "C" fn __ferrisce_floattidf(a: *const u64, r: *mut u64) {
    let x = read_halves(a);
    let sign = x.0 & (1 << 63);
    r.write_unaligned(halves_to_f64(if sign != 0 { neg_halves(x) } else { x }) | sign);
}

#[no_mangle]
pub unsafe extern "C" fn __ferrisce_floatuntisf(a: *const u64, r: *mut u32) {
    r.write_unaligned(halves_to_f32(read_halves(a)));
}

#[no_mangle]
pub unsafe extern "C" fn __ferrisce_floattisf(a: *const u64, r: *mut u32) {
    let x = read_halves(a);
    let sign = (x.0 >> 32) as u32 & (1 << 31);
    r.write_unaligned(halves_to_f32(if sign != 0 { neg_halves(x) } else { x }) | sign);
}

/// Truncates |value| = m * 2^shift to (hi, lo). Out-of-range casts are
/// undefined in LLVM (Rust saturates before calling), so any result will do.
#[inline(always)]
fn scaled_halves(m: u64, shift: i32) -> (u64, u64) {
    if shift <= -64 {
        (0, 0)
    } else if shift < 0 {
        (0, m >> -shift)
    } else if shift == 0 {
        (0, m)
    } else if shift < 64 {
        (m >> (64 - shift), m << shift)
    } else if shift < 128 {
        (m << (shift - 64), 0)
    } else {
        (!0, !0)
    }
}

#[inline(always)]
fn f64_to_halves(bits: u64) -> (u64, u64) {
    let exp = ((bits >> 52) & 0x7ff) as i32;
    if exp < 1023 {
        return (0, 0);
    }
    scaled_halves((bits & ((1 << 52) - 1)) | (1 << 52), exp - 1075)
}

#[inline(always)]
fn f32_to_halves(bits: u32) -> (u64, u64) {
    let exp = ((bits >> 23) & 0xff) as i32;
    if exp < 127 {
        return (0, 0);
    }
    scaled_halves(((bits & 0x7f_ffff) | 0x80_0000) as u64, exp - 150)
}

#[no_mangle]
pub unsafe extern "C" fn __ferrisce_fixunsdfti(a: *const u64, r: *mut u64) {
    write_halves(r, f64_to_halves(a.read_unaligned()));
}

#[no_mangle]
pub unsafe extern "C" fn __ferrisce_fixdfti(a: *const u64, r: *mut u64) {
    let bits = a.read_unaligned();
    let x = f64_to_halves(bits & !(1 << 63));
    write_halves(r, if bits >> 63 != 0 { neg_halves(x) } else { x });
}

#[no_mangle]
pub unsafe extern "C" fn __ferrisce_fixunssfti(a: *const u32, r: *mut u64) {
    write_halves(r, f32_to_halves(a.read_unaligned()));
}

#[no_mangle]
pub unsafe extern "C" fn __ferrisce_fixsfti(a: *const u32, r: *mut u64) {
    let bits = a.read_unaligned();
    let x = f32_to_halves(bits & !(1 << 31));
    write_halves(r, if bits >> 31 != 0 { neg_halves(x) } else { x });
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
