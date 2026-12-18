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
    #[cfg(not(ferrisce_panic_exit))]
    fn os_ClrLCDFull();
    fn ferrisce_exit(status: u8) -> u8;
    fn exit(code: core::ffi::c_int) -> !;
    // compiler/rt/trap.s
    fn __ferrisce_trap_console(pc: usize);
    #[cfg(not(ferrisce_panic_exit))]
    fn __ferrisce_trap_screen();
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
    // Traps (the usual case) are reported by compiler/rt/trap.s; the
    // FERRISCE-DONE line ends the wait of a ferrisce::testing run in CEmu.
    match location {
        Some(at) => {
            use crate::console::{flush, write};
            let mut digits = [0u8; 10];
            write(b"FERRISCE-PANIC ");
            write(at.file().as_bytes());
            write(b":");
            write(decimal(at.line(), &mut digits));
            write(b"\nFERRISCE-DONE panic\n");
            flush();
        }
        None => unsafe { __ferrisce_trap_console(pc) },
    }
    unsafe {
        for restore in (*core::ptr::addr_of!(CLEANUP)).iter().flatten() {
            restore();
        }
    }
    #[cfg(not(ferrisce_panic_exit))]
    match location {
        Some(at) => screen(at),
        None => unsafe { __ferrisce_trap_screen() },
    }
    unsafe {
        ferrisce_exit(PANIC_STATUS);
        exit(1)
    }
}

/// The panic screen for a source location; trap.s draws the one for traps.
/// [package.metadata.ferrisce] panic = "exit" leaves both out.
#[cfg(not(ferrisce_panic_exit))]
fn screen(at: &core::panic::Location) {
    use crate::os;
    // The launcher may have drawn outside the home screen's text area.
    unsafe { os_ClrLCDFull() };
    os::clear_home();
    os::print("Rust panic");
    os::new_line();
    // Keep the end of long paths: the home screen is 26 columns.
    let file = at.file().as_bytes();
    os::print_bytes(&file[file.len().saturating_sub(26)..]);
    os::new_line();
    os::print("line ");
    os::print_bytes(decimal(at.line(), &mut [0u8; 10]));
    os::new_line();
    os::new_line();
    os::print("Press any key");
    os::wait_key();
}

#[cfg(not(test))]
#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    // core is built with panic_immediate_abort, so panics (explicit ones
    // included) normally abort through a trap and report an address. This
    // handler covers any path that still reaches it.
    fatal(info.location(), 0)
}
