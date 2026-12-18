//! GraphX (CEdev's graphics library) bindings for 8 bpp double-buffered
//! drawing. Create a [Gfx] to enter graphics mode; dropping it returns the
//! LCD to TI-OS.
use core::ffi::{c_char, c_int, c_uint};

extern "C" {
    fn gfx_Begin();
    fn gfx_End();
    fn gfx_SetColor(index: u8) -> u8;
    fn gfx_SetPalette(palette: *const u16, size: c_uint, offset: u8);
    fn gfx_FillScreen(index: u8);
    fn gfx_SetPixel(x: c_uint, y: u8);
    fn gfx_Line(x0: c_int, y0: c_int, x1: c_int, y1: c_int);
    fn gfx_Rectangle(x: c_int, y: c_int, w: c_int, h: c_int);
    fn gfx_FillRectangle(x: c_int, y: c_int, w: c_int, h: c_int);
    fn gfx_FillCircle(x: c_int, y: c_int, r: c_uint);
    fn gfx_SetDraw(location: u8);
    fn gfx_SwapDraw();
    fn gfx_Wait();
    fn gfx_SetTextScale(w: u8, h: u8);
    fn gfx_SetTextFGColor(color: u8) -> u8;
    fn gfx_SetTextBGColor(color: u8) -> u8;
    fn gfx_SetTextTransparentColor(color: u8) -> u8;
    fn gfx_SetTextXY(x: c_int, y: c_int);
    fn gfx_PrintChar(c: c_char);
}

pub const WIDTH: i32 = 320;
pub const HEIGHT: i32 = 240;

/// An active GraphX session.
pub struct Gfx {
    _private: (),
}

impl Gfx {
    /// Enter 8 bpp mode with the default palette.
    pub fn begin() -> Gfx {
        unsafe { gfx_Begin() };
        Gfx { _private: () }
    }
    /// Load RGB565 colors starting at palette index offset.
    pub fn set_palette(&mut self, colors: &[u16], offset: u8) {
        let n = colors.len().min(256 - offset as usize);
        unsafe { gfx_SetPalette(colors.as_ptr(), (n * 2) as c_uint, offset) }
    }
    pub fn set_color(&mut self, index: u8) {
        unsafe { gfx_SetColor(index) };
    }
    pub fn fill_screen(&mut self, index: u8) {
        unsafe { gfx_FillScreen(index) }
    }
    pub fn pixel(&mut self, x: u16, y: u8) {
        unsafe { gfx_SetPixel(x as c_uint, y) }
    }
    pub fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        unsafe { gfx_Line(x0 as c_int, y0 as c_int, x1 as c_int, y1 as c_int) }
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        unsafe { gfx_Rectangle(x as c_int, y as c_int, w as c_int, h as c_int) }
    }
    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        unsafe { gfx_FillRectangle(x as c_int, y as c_int, w as c_int, h as c_int) }
    }
    pub fn fill_circle(&mut self, x: i32, y: i32, r: u16) {
        unsafe { gfx_FillCircle(x as c_int, y as c_int, r as c_uint) }
    }
    /// Draw to the back buffer; show it with [Gfx::swap].
    pub fn draw_to_buffer(&mut self) {
        unsafe { gfx_SetDraw(1) }
    }
    pub fn draw_to_screen(&mut self) {
        unsafe { gfx_SetDraw(0) }
    }
    /// Exchange the visible and back buffers at the next frame.
    pub fn swap(&mut self) {
        unsafe { gfx_SwapDraw() }
    }
    /// Wait until a pending swap completes.
    pub fn wait(&mut self) {
        unsafe { gfx_Wait() }
    }
    pub fn set_text_colors(&mut self, fg: u8, bg: u8, transparent: u8) {
        unsafe {
            gfx_SetTextFGColor(fg);
            gfx_SetTextBGColor(bg);
            gfx_SetTextTransparentColor(transparent);
        }
    }
    pub fn set_text_scale(&mut self, w: u8, h: u8) {
        unsafe { gfx_SetTextScale(w, h) }
    }
    /// Print font bytes at a position with the current text settings.
    pub fn text(&mut self, x: i32, y: i32, bytes: &[u8]) {
        unsafe {
            gfx_SetTextXY(x as c_int, y as c_int);
            for &b in bytes {
                gfx_PrintChar(b as c_char);
            }
        }
    }
}

impl Drop for Gfx {
    fn drop(&mut self) {
        unsafe {
            gfx_Wait();
            gfx_End();
        }
    }
}
