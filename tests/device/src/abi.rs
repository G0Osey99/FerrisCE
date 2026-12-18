//! Calls that cross function boundaries: Rust ABI pair and aggregate
//! returns, many arguments, and (on eZ80) the C ABI against CEdev clang.
use core::hint::black_box as bb;
use ferrisce::check;
use ferrisce::testing::{Test, Value};

pub const TESTS: &[Test] = ferrisce::tests![pair_returns, aggregates, many_args];
pub const VALUES: &[Value] = ferrisce::values![abi_mix];

#[inline(never)]
fn find(hay: &[u8], b: u8) -> Option<usize> {
    hay.iter().position(|&x| x == b)
}
#[inline(never)]
fn split(s: &str) -> (&str, &str) {
    s.split_at(3)
}
#[inline(never)]
fn pair(a: u8) -> (u8, u16) {
    (a.wrapping_add(1), (a as u16).wrapping_mul(300))
}
#[inline(never)]
fn res(a: u16) -> Result<u16, u8> {
    if a > 10 { Ok(a.wrapping_mul(2)) } else { Err(a as u8) }
}
#[inline(never)]
fn wide(x: u64, y: u64) -> (u64, u64) {
    (x.wrapping_mul(y), x ^ y.rotate_left(7))
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Big {
    a: u32,
    b: u16,
    c: [u8; 5],
    d: u64,
}

#[inline(never)]
fn big(x: Big) -> Big {
    Big { a: x.a.wrapping_add(1), b: x.b ^ 0xffff, c: [x.c[4], x.c[3], x.c[2], x.c[1], x.c[0]], d: x.d.rotate_left(13) }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn many(a: u8, b: u16, c: u32, d: u64, f: i8, g: i16, h: i32, i: i64, j: bool, k: char) -> u64 {
    (a as u64) + ((b as u64) << 8) + ((c as u64) << 16) + d
        + (f as i64 as u64) + (g as i64 as u64) + (h as i64 as u64) + i as u64
        + j as u64 + k as u64
}

fn pair_returns() -> Result<(), u32> {
    check!(find(bb(b"hello"), bb(b'l')) == Some(2));
    check!(find(bb(b"hello"), bb(b'z')).is_none());
    let (x, y) = split(bb("abcdef"));
    check!(x == "abc" && y == "def");
    check!(pair(bb(200)) == (201, 60000));
    check!(pair(bb(255)) == (0, 10964));
    check!(res(bb(50)) == Ok(100));
    check!(res(bb(7)) == Err(7));
    check!(wide(bb(0x1_0000_0001), bb(3)) == (0x3_0000_0003, 0x1_0000_0001 ^ 0x180));
    Ok(())
}

fn aggregates() -> Result<(), u32> {
    let x = Big { a: 0xffff_ffff, b: 0x1234, c: [1, 2, 3, 4, 5], d: 0x8000_0000_0000_0001 };
    let y = big(bb(x));
    check!(y == Big { a: 0, b: 0xedcb, c: [5, 4, 3, 2, 1], d: 0x3000 | (1 << 12) });
    check!(big(bb(y)).c == [1, 2, 3, 4, 5]);
    Ok(())
}

fn many_args() -> Result<(), u32> {
    let r = many(bb(1), bb(2), bb(3), bb(4), bb(-1), bb(-2), bb(-3), bb(-4), bb(true), bb('A'));
    check!(r == 1 + 512 + (3 << 16) + 4 - 10 + 1 + 65);
    Ok(())
}

fn abi_mix() -> u64 {
    let mut h = 0u64;
    for i in 0..40u16 {
        let (a, b) = pair(bb(i as u8 * 7));
        h = h.wrapping_mul(31).wrapping_add(a as u64 ^ b as u64);
        h ^= match res(bb(i)) { Ok(v) => v as u64, Err(e) => e as u64 * 1000 };
        h = h.wrapping_add(wide(bb(h), bb(i as u64)).1);
    }
    h
}

#[cfg(target_arch = "ez80")]
pub mod c {
    //! The C side lives in csrc/abi.c and is compiled by CEdev clang.
    use core::hint::black_box as bb;
    use ferrisce::check;
    use ferrisce::testing::Test;

    #[repr(C)]
    #[derive(Clone, Copy, PartialEq)]
    pub struct S1 { a: u8 }
    #[repr(C)]
    #[derive(Clone, Copy, PartialEq)]
    pub struct S3 { a: u8, b: u16 }
    #[repr(C)]
    #[derive(Clone, Copy, PartialEq)]
    pub struct S7 { a: u32, b: u8, c: u16 }
    #[repr(C)]
    #[derive(Clone, Copy, PartialEq)]
    pub struct S12 { bytes: [u8; 12] }
    #[repr(transparent)]
    #[derive(Clone, Copy, PartialEq)]
    pub struct T16(u16);

    extern "C" {
        fn c_u8(a: u8, b: u8) -> u8;
        fn c_i8(a: i8) -> i8;
        fn c_u16(a: u16, b: u16) -> u16;
        fn c_i16(a: i16) -> i16;
        fn c_u24(a: core::ffi::c_uint) -> core::ffi::c_uint;
        fn c_i24(a: core::ffi::c_int) -> core::ffi::c_int;
        fn c_u32(a: u32, b: u8) -> u32;
        fn c_i32(a: i32) -> i32;
        fn c_u64(a: u64, b: u64) -> u64;
        fn c_i64(a: i64) -> i64;
        fn c_bool(a: bool) -> bool;
        fn c_f32(a: f32, b: f32) -> f32;
        fn c_s1(x: S1) -> S1;
        fn c_s3(x: S3, k: u8) -> S3;
        fn c_s7(x: S7) -> S7;
        fn c_s12(x: S12) -> S12;
        fn c_t16(x: T16) -> T16;
        fn c_ptr(p: *const u8, n: usize) -> *const u8;
        fn c_many(a: u8, b: u16, c: core::ffi::c_uint, d: u32, e: u8, s: S3, f: u16) -> u32;
        fn c_calls_rust() -> u32;
        fn c_fnptr(f: extern "C" fn(u16) -> u16, x: u16) -> u16;
        fn c_sizeof(which: core::ffi::c_int) -> usize;
    }

    #[no_mangle]
    pub extern "C" fn rust_cb(a: u8, b: u16, s: S3) -> u16 {
        a as u16 + b + s.a as u16 * 100 + s.b
    }
    #[no_mangle]
    pub extern "C" fn rust_ret_s7(k: u8) -> S7 {
        S7 { a: 70000 + k as u32, b: k, c: 300 }
    }
    extern "C" fn double(x: u16) -> u16 {
        x * 2
    }

    pub const TESTS: &[Test] = ferrisce::tests![c_scalars, c_records, c_callbacks];

    fn c_scalars() -> Result<(), u32> {
        unsafe {
            check!(c_u8(bb(100), bb(7)) == 151);
            check!(c_i8(bb(-100)) == 100);
            check!(c_u16(bb(0xff00), bb(0x0ff0)) == 0xf0f0);
            check!(c_i16(bb(-400)) == -100);
            check!(c_u24(bb(0xfeffff)) == 0 && c_u24(bb(0x123456)) == 0x133457);
            check!(c_i24(bb(-3_000_000)) == -1_000_000);
            check!(c_u32(bb(0x1000_0001), bb(5)) == 0x8000_000d);
            check!(c_i32(bb(-70_000_000)) == 10_000_000);
            check!(c_u64(bb(0x1_0000_0000), bb(0x10)) == 0x10_0000_0001);
            check!(c_i64(bb(-5_000_000_000_000)) == -5_000_000_000);
            check!(c_bool(bb(false)) && !c_bool(bb(true)));
            check!(c_f32(bb(1.5), bb(4.0)) == 6.5);
            let p = bb(b"abcdef").as_ptr();
            check!(c_ptr(p, bb(4)) == p.add(4));
        }
        Ok(())
    }

    fn c_records() -> Result<(), u32> {
        unsafe {
            check!(c_s1(bb(S1 { a: 41 })) == S1 { a: 42 });
            check!(c_s3(bb(S3 { a: 0xf0, b: 1000 }), bb(0x0f)) == S3 { a: 0xff, b: 1015 });
            check!(c_s7(bb(S7 { a: 1, b: 2, c: 3 })) == S7 { a: 3, b: 4, c: 1 });
            let mut s = S12 { bytes: [0; 12] };
            for (i, b) in s.bytes.iter_mut().enumerate() { *b = i as u8; }
            check!(c_s12(bb(s)).bytes == [11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0]);
            check!(c_t16(bb(T16(0x1234))) == T16(0x3412));
            use core::mem::size_of;
            check!(c_sizeof(1) == size_of::<S1>() && c_sizeof(3) == size_of::<S3>());
            check!(c_sizeof(7) == size_of::<S7>() && c_sizeof(12) == size_of::<S12>());
            check!(size_of::<S3>() == 4 && size_of::<core::ffi::c_double>() == 4);
            check!(c_many(bb(1), bb(2), bb(3), bb(4), bb(5), bb(S3 { a: 6, b: 7 }), bb(8)) == 1 + 2 + 3 + 4 + 5 + 6 + 7 + 8);
        }
        Ok(())
    }

    fn c_callbacks() -> Result<(), u32> {
        unsafe {
            check!(c_calls_rust() == (10 + 1000 + 100 + 2) + 70005 + 5 + 300);
            check!(c_fnptr(double, bb(21)) == 42);
        }
        Ok(())
    }
}
