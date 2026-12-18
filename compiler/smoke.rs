#![no_core]
#![feature(no_core, lang_items)]
#[lang = "sized"]
pub trait Sized {}
#[lang = "copy"]
pub trait Copy {}
impl Copy for u8 {}
impl Copy for *const u8 {}
impl Copy for usize {}
#[no_mangle]
pub unsafe extern "C" fn ferris_load(p: *const u8) -> u8 {
    *p
}
#[no_mangle]
pub extern "C" fn address(p: *const u8) -> usize {
    p as usize
}
