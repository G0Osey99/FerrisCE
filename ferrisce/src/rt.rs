//! Native program entry, panic and trap handling.

/// Export the C runtime's main. The function returns zero for success.
/// cargo ce test reads the status at `ferrisce_exit` in CEmu. Also exports
/// the reporter that failed bounds checks and other traps call.
#[macro_export]
macro_rules! entry {
    ($run:path) => {
        #[no_mangle]
        #[inline(never)]
        pub extern "C" fn ferrisce_exit(status: u8) -> u8 {
            core::hint::black_box(status)
        }

        #[no_mangle]
        pub extern "C" fn main() -> core::ffi::c_int {
            let status: u8 = $run();
            ferrisce_exit(status) as core::ffi::c_int
        }

        #[no_mangle]
        #[inline(never)]
        pub extern "C" fn ferrisce_trap_report(pc: usize) -> ! {
            $crate::rt::fatal(None, pc)
        }
    };
}

extern "C" {
    fn os_ClrLCDFull();
    fn ferrisce_exit(status: u8) -> u8;
    fn exit(code: core::ffi::c_int) -> !;
}

/// Exit status reported to `cargo ce test` after a panic or trap.
pub const PANIC_STATUS: u8 = 0xFF;

/// Restorers run before the panic screen: GraphX and keypad state.
pub(crate) const GFX: usize = 0;
pub(crate) const KEYPAD: usize = 1;
static mut CLEANUP: [Option<unsafe extern "C" fn()>; 2] = [None, None];

#[inline]
pub(crate) fn on_fatal(slot: usize, restore: Option<unsafe extern "C" fn()>) {
    // SAFETY: single-threaded; the table is only read by fatal().
    unsafe { CLEANUP[slot] = restore }
}

fn hex6(value: usize, out: &mut [u8; 6]) {
    for (i, b) in out.iter_mut().enumerate() {
        *b = b"0123456789ABCDEF"[(value >> (20 - 4 * i)) & 15];
    }
}

fn decimal(mut value: u32, out: &mut [u8; 10]) -> &[u8] {
    let mut i = out.len();
    loop {
        i -= 1;
        out[i] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 { return &out[i..]; }
    }
}

/// Report a panic (with its source location) or a trap (with the address of
/// the trapping instruction), restore the screen and keypad, wait for a key
/// and exit to TI-OS with [PANIC_STATUS]. Run `cargo ce where ADDRESS` to
/// name the function for a trap address.
#[doc(hidden)]
#[inline(never)]
#[cold]
pub fn fatal(location: Option<&core::panic::Location>, pc: usize) -> ! {
    use crate::console::{flush, write};
    use crate::os;
    let mut hex = [0u8; 6];
    let mut digits = [0u8; 10];
    hex6(pc, &mut hex);
    write(b"FERRISCE-PANIC ");
    match location {
        Some(at) => {
            write(at.file().as_bytes());
            write(b":");
            write(decimal(at.line(), &mut digits));
        }
        None => {
            write(b"trap at ");
            write(&hex);
        }
    }
    write(b"\n");
    flush();
    // Ends the wait of a ferrisce::testing run in CEmu.
    write(b"FERRISCE-DONE panic\n");
    flush();
    unsafe {
        for restore in (*core::ptr::addr_of!(CLEANUP)).iter().flatten() {
            restore();
        }
    }
    // The launcher may have drawn outside the home screen's text area.
    unsafe { os_ClrLCDFull() };
    os::clear_home();
    os::print("Rust panic");
    os::new_line();
    match location {
        Some(at) => {
            // Keep the end of long paths: the home screen is 26 columns.
            let file = at.file().as_bytes();
            os::print_bytes(&file[file.len().saturating_sub(26)..]);
            os::new_line();
            os::print("line ");
            os::print_bytes(decimal(at.line(), &mut digits));
        }
        None => {
            os::print("trap at ");
            os::print_bytes(&hex);
            os::new_line();
            os::print("cargo ce where ");
            os::print_bytes(&hex);
        }
    }
    os::new_line();
    os::new_line();
    os::print("Press any key");
    os::wait_key();
    unsafe {
        ferrisce_exit(PANIC_STATUS);
        exit(1)
    }
}

#[cfg(not(test))]
#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    // core is built with panic_immediate_abort, so panics (explicit ones
    // included) normally abort through a trap and report an address. This
    // handler covers any path that still reaches it.
    fatal(info.location(), 0)
}
