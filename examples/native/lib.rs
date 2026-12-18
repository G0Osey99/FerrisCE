#![no_std]
use core::mem::size_of;

const _: () = {
    assert!(size_of::<usize>() == 3);
    assert!(size_of::<isize>() == 3);
    assert!(size_of::<*const u8>() == 3);
    assert!(size_of::<&[u8]>() == 6);
    assert!(size_of::<core::ffi::c_int>() == 3);
    assert!(usize::MAX == 0xffffff);
    assert!(isize::MAX == 0x7fffff);
};

#[inline(always)]
fn total(bytes: &[u8]) -> u32 {
    let mut result = 0u32;
    for byte in bytes {
        result += *byte as u32;
    }
    result
}

/// The caller provides a live array of len bytes.
#[no_mangle]
#[inline(never)]
pub unsafe extern "C" fn native_sum(p: *const u8, len: usize) -> u32 {
    total(core::slice::from_raw_parts(p, len))
}

#[no_mangle]
pub extern "C" fn native_check(seed: u8) -> u8 {
    let mut bytes = [seed; 32];
    bytes[31] = 255;
    if unsafe { native_sum(bytes.as_ptr(), bytes.len()) } != 4254 || bytes.get(32).is_some() {
        return 1;
    }
    if 0xffffffusize.wrapping_add(seed as usize) != 128 {
        return 2;
    }
    let value = seed as usize;
    if (value << 8) != 0x8100 || value.swap_bytes() != 0x810000 {
        return 3;
    }
    if value.wrapping_shl(32) != 0x8100 {
        return 4;
    }
    0
}
