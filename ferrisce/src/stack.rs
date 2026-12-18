//! Stack measurement. The TI-OS stack is about 4 KB and shared with
//! interrupts; overflowing it writes the hardware stack limit and resets the
//! calculator. [paint] fills the free part with a pattern once, and
//! [high_water] later finds the deepest byte that was overwritten.
//! `ferrisce::testing` programs paint and report automatically
//! (`cargo ce test` prints the result); applications call these directly.

extern "C" {
    fn ferrisce_sp() -> usize;
    fn ferrisce_stack_top() -> usize;
}

const PATTERN: u8 = 0xC5;
/// The stack limit TI-OS 5.x programs into the memory controller. Programs
/// run unprivileged, where port reads return zero, so it cannot be queried.
/// Observed in CEmu with TI-OS 5.8.0; confirm on hardware.
const LIMIT: usize = 0xD1_9881;
/// Bytes above the limit that are never painted, in case another OS
/// version sets a slightly higher limit. Writing the limit itself resets
/// the calculator.
const GUARD: usize = 128;
/// Bytes below the current stack pointer left alone while painting, for
/// the painting call itself and an interrupt in progress.
const MARGIN: usize = 96;

static mut PAINTED: usize = 0;

/// The address just above the stack (the first push lands below it).
pub fn top() -> usize { unsafe { ferrisce_stack_top() } }

/// The hardware stack limit. The stack must never reach this address.
pub const fn limit() -> usize { LIMIT }

/// Usable stack bytes between the top and the limit.
pub fn capacity() -> usize { top() - limit() - 1 }

/// Bytes in use at the call, including the call itself.
pub fn used() -> usize { top().saturating_sub(unsafe { ferrisce_sp() }) }

/// Fill the unused stack with a pattern. Call early, from shallow code.
/// Takes about 2 ms on a 48 MHz calculator.
#[inline(never)]
pub fn paint() {
    let low = LIMIT + GUARD;
    let high = unsafe { ferrisce_sp() }.saturating_sub(MARGIN);
    if high <= low { return; }
    // SAFETY: [low, high) lies below the live stack and above the limit, so
    // nothing reads it before it is pushed again.
    unsafe {
        core::ptr::write_bytes(low as *mut u8, PATTERN, high - low);
        PAINTED = high;
    }
}

/// The most stack bytes used since [paint], or None if it was not called.
/// A deep frame that happened to store the pattern byte at its lowest
/// address can be undercounted by a few bytes. The unpainted guard band
/// caps the result at `capacity() - 127`; reaching that means the stack is
/// effectively full.
pub fn high_water() -> Option<usize> {
    let painted = unsafe { PAINTED };
    if painted == 0 { return None; }
    let mut p = LIMIT + GUARD;
    // SAFETY: reads stay in the stack region painted above.
    while p < painted && unsafe { (p as *const u8).read_volatile() } == PATTERN {
        p += 1;
    }
    Some(top() - p)
}
