//! Native program entry and panic handling.

/// Export the C runtime's main. The function returns zero for success.
/// cargo ce test reads the status at `ferrisce_exit` in CEmu.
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
    };
}

#[cfg(not(test))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    // core is built with panic_immediate_abort, so this is reached only by
    // explicit panics in user code. Report in CEmu and stop.
    crate::console::write(b"FERRISCE-PANIC\n");
    crate::console::flush();
    loop {}
}
