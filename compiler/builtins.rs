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
