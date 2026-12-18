//! Native eZ80 GraphX drawing API. The C runner owns the two display pages.
extern "C" {
    fn frame_rect(x: u16, y: u8, w: u16, h: u8, color: u8);
    fn frame_text(x: u16, y: u8, scale: u8, color: u8, ptr: *const u8, len: usize);
}

#[inline(always)]
pub fn rect(x: u16, y: u8, w: u16, h: u8, color: u8) {
    unsafe { frame_rect(x, y, w, h, color) }
}

#[inline(always)]
pub fn text(x: u16, y: u8, scale: u8, color: u8, bytes: &[u8]) {
    if scale > 0 && scale <= 4 {
        unsafe { frame_text(x, y, scale, color, bytes.as_ptr(), bytes.len()) }
    }
}
