#![no_std]
//! FerrisCE: Rust for the TI-84 Plus CE.
//!
//! Native builds (target ez80-none-elf, the default for `cargo ce`) use
//! [os], [keypad], [lcd], [gfx], [console] and [testing]. The remaining
//! items are the 0.3 bridge API, which calls C helpers in the SDK's main.c
//! and is only available to `cargo ce bridge` builds.

#[cfg(target_arch = "ez80")]
pub mod console;
#[cfg(target_arch = "ez80")]
pub mod gfx;
#[cfg(target_arch = "ez80")]
pub mod keypad;
#[cfg(target_arch = "ez80")]
pub mod lcd;
#[cfg(target_arch = "ez80")]
pub mod os;
#[cfg(target_arch = "ez80")]
pub mod rt;
pub mod testing;
pub mod fixed;
pub mod fx;
pub mod math;

#[cfg(not(target_arch = "ez80"))]
mod bridge;
#[cfg(not(target_arch = "ez80"))]
pub use bridge::*;

#[cfg(all(target_arch = "ez80", feature = "heap"))]
pub mod memory;

#[cfg(target_arch = "ez80")]
pub mod appvar;

#[cfg(target_arch = "ez80")]
pub mod stack;
#[cfg(target_arch = "ez80")]
pub mod time;
#[cfg(target_arch = "ez80")]
pub mod save;
