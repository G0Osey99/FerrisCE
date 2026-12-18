#![no_std]

#[cfg(target_arch = "ez80")]
pub mod console;
#[cfg(target_arch = "ez80")]
pub mod rt;
pub mod testing;
#[cfg(target_arch = "ez80")]
#[path = "frame.rs"]
pub mod frame;

// All pointer ownership stays on the CE side. Only scalar values cross the ABI.
extern "C" {
    fn ce_clear();
    fn ce_put(c: u8);
    fn ce_key() -> u8;
}

pub mod display {
    #[inline(always)]
    pub fn clear() {
        unsafe { super::ce_clear() }
    }

    /// TI-OS text output. Non-printable and extended bytes become '?'.
    #[inline(always)]
    pub fn put(byte: u8) {
        unsafe { super::ce_put(byte) }
    }
}

pub mod keyboard {
    extern "C" {
        fn ce_keys(row: u8) -> u8;
    }
    pub const DOWN: u8 = 1;
    pub const LEFT: u8 = 2;
    pub const RIGHT: u8 = 4;
    pub const UP: u8 = 8;
    #[inline(always)]
    pub fn held(row: u8) -> u8 {
        unsafe { ce_keys(row) }
    }
    #[inline(always)]
    pub fn arrows() -> u8 {
        held(7)
    }
    #[inline(always)]
    pub fn poll() -> u8 {
        unsafe { super::ce_key() }
    }

    #[inline(always)]
    pub fn wait() {
        while poll() == 0 {}
    }
}

/// Provide the runtime entry points. Return zero from the application for PASS.
#[macro_export]
macro_rules! app {
    ($run:path) => {
        #[cfg(not(test))]
        #[no_mangle]
        pub extern "C" fn ce_main() -> u8 {
            $run()
        }
        #[cfg(not(test))]
        #[no_mangle]
        pub extern "C" fn ce_wait() {
            $crate::keyboard::wait()
        }
    };
}

/// A checked address in the 24-bit ADL address space. No arbitrary dereference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Addr24(u32);

impl Addr24 {
    #[inline(always)]
    pub fn new(value: u32) -> Option<Self> {
        if value <= 0xff_ffff {
            Some(Self(value))
        } else {
            None
        }
    }
    #[inline(always)]
    pub fn get(self) -> u32 {
        self.0
    }
    #[inline(always)]
    pub fn offset(self, bytes: u16) -> Option<Self> {
        Self::new(self.0 + bytes as u32)
    }
}

/// Per-program 4096-byte scratch region. C checks each access against the
/// actual array before converting the offset to a native pointer.
pub mod scratch {
    use super::Addr24;
    extern "C" {
        fn ce_base() -> u32;
        fn ce_read(address: u32) -> u16;
        fn ce_write(address: u32, value: u8) -> u8;
    }
    #[inline(always)]
    pub fn base() -> Option<Addr24> {
        Addr24::new(unsafe { ce_base() })
    }
    #[inline(always)]
    pub fn read(address: Addr24) -> Option<u8> {
        let n = unsafe { ce_read(address.get()) };
        if n < 256 {
            Some(n as u8)
        } else {
            None
        }
    }
    #[inline(always)]
    pub fn write(address: Addr24, byte: u8) -> bool {
        unsafe { ce_write(address.get(), byte) != 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn address_limits() {
        assert!(Addr24::new(0x1000000).is_none());
        let end = Addr24::new(0xfffffe).unwrap();
        assert_eq!(end.offset(1).unwrap().get(), 0xffffff);
        assert_eq!(end.offset(2), None);
        assert_eq!(
            Addr24::new(0xffff).unwrap().offset(1).unwrap().get(),
            0x10000
        );
    }
}

/// Checked byte-array view into the shared scratch arena. Views may overlap.
/// Copying a view copies its coordinates, not its contents.
#[derive(Clone, Copy)]
pub struct Buffer {
    start: u16,
    len: u16,
}
extern "C" {
    fn ce_index(offset: u16) -> u16;
    fn ce_store(offset: u16, byte: u8) -> u8;
    fn ce_sum(start: u16, len: u16) -> u32;
    fn ce_fill(start: u16, len: u16, byte: u8) -> u8;
    fn ce_move(dst: u16, src: u16, len: u16) -> u8;
}
impl Buffer {
    pub const CAPACITY: u16 = 4096;
    /// Sum the entire view with a single call across the CE ABI.
    #[inline(always)]
    pub fn sum(self) -> u32 {
        unsafe { ce_sum(self.start, self.len) }
    }
    #[inline(always)]
    pub const fn new(start: u16, len: u16) -> Option<Self> {
        if start <= Self::CAPACITY && len <= Self::CAPACITY - start {
            Some(Self { start, len })
        } else {
            None
        }
    }
    #[inline(always)]
    pub fn address(self, index: u16) -> Option<Addr24> {
        if index >= self.len {
            return None;
        }
        scratch::base()?.offset(self.start + index)
    }
    #[inline(always)]
    pub fn get(self, index: u16) -> Option<u8> {
        if index >= self.len {
            return None;
        }
        let value = unsafe { ce_index(self.start + index) };
        if value <= 255 {
            Some(value as u8)
        } else {
            None
        }
    }
    #[inline(always)]
    pub fn set(self, index: u16, byte: u8) -> bool {
        index < self.len && unsafe { ce_store(self.start + index, byte) != 0 }
    }
    #[inline(always)]
    pub fn fill(self, byte: u8) -> bool {
        unsafe { ce_fill(self.start, self.len, byte) != 0 }
    }
    #[inline(always)]
    pub fn copy_from(self, src: Self) -> bool {
        src.len <= self.len && unsafe { ce_move(self.start, src.start, src.len) != 0 }
    }
}

pub mod graphics {
    use super::Buffer;
    extern "C" {
        fn ce_rect(x: u16, y: u16, w: u16, h: u16, color: u16);
        fn ce_mask(x: u16, y: u16, offset: u16, scale: u8, color: u16);
        fn ce_sample(x: u16, y: u16) -> u32;
    }
    pub const WIDTH: u16 = 320;
    pub const HEIGHT: u16 = 240;
    #[inline(always)]
    pub fn rect(x: u16, y: u16, w: u16, h: u16, color: u16) {
        unsafe { ce_rect(x, y, w, h, color) }
    }
    #[inline(always)]
    pub fn pixel(x: u16, y: u16, color: u16) {
        rect(x, y, 1, 1, color)
    }
    #[inline(always)]
    pub fn read(x: u16, y: u16) -> Option<u16> {
        let p = unsafe { ce_sample(x, y) };
        if p <= 65535 {
            Some(p as u16)
        } else {
            None
        }
    }
    /// Transparent 8x8 mask, one byte per row, most significant bit on the left.
    #[inline(always)]
    pub fn sprite(x: u16, y: u16, mask: Buffer, scale: u8, color: u16) {
        if mask.len >= 8 {
            unsafe { ce_mask(x, y, mask.start, scale, color) }
        }
    }
}
