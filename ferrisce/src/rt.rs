//! Native program entry and panic handling.

/// Export the C runtime's main. The function returns zero for success.
#[macro_export]
macro_rules! entry {
    ($run:path) => {
        #[no_mangle]
        pub extern "C" fn main() -> core::ffi::c_int {
            let status: u8 = $run();
            status as core::ffi::c_int
        }
    };
}

#[cfg(not(test))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    // core is built with panic_immediate_abort, so this is only reached by
    // explicit calls. Report on the emulator console and stop.
    crate::console::write(b"FERRISCE-PANIC\n");
    crate::console::flush();
    loop {}
}
