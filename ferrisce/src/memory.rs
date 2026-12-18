//! Single-threaded CEdev heap. Do not allocate in interrupt handlers.
//! Use try_reserve for fallible growth. The default GlobalAlloc realloc
//! keeps the old block alive until a replacement allocation succeeds.
use core::alloc::{GlobalAlloc, Layout};
use core::mem::size_of;
use core::ptr::{addr_of, null_mut};

extern "C" {
    fn malloc(bytes: usize) -> *mut u8;
    fn free(p: *mut u8);
    static __heap_low: u8;
    static __heap_high: u8;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    /// Total heap region after BSS, including C allocations and metadata.
    pub capacity: usize,
    /// Requested bytes currently live through the Rust allocator.
    pub live: usize,
    pub peak: usize,
    pub failures: usize,
    /// Sample at the point of interest. Includes the sampling call itself.
    pub stack_used: usize,
    /// Bytes between the stack top and the hardware stack limit.
    pub stack_capacity: usize,
    /// Deepest use since `stack::paint`, if it was called.
    pub stack_peak: Option<usize>,
    /// Capacity minus the peak if painted, otherwise minus the current use.
    pub stack_budget_remaining: usize,
}

static mut LIVE: usize = 0;
static mut PEAK: usize = 0;
static mut FAILURES: usize = 0;

fn bounds() -> (usize, usize) {
    (addr_of!(__heap_low) as usize, addr_of!(__heap_high) as usize)
}

pub fn stats() -> Stats {
    let (low, high) = bounds();
    let stack_used = crate::stack::used();
    let stack_capacity = crate::stack::capacity();
    let stack_peak = crate::stack::high_water();
    unsafe {
        Stats {
            capacity: high - low,
            live: LIVE,
            peak: PEAK,
            failures: FAILURES,
            stack_used,
            stack_capacity,
            stack_peak,
            stack_budget_remaining: stack_capacity.saturating_sub(stack_peak.unwrap_or(stack_used)),
        }
    }
}

struct CeHeap;
#[global_allocator]
static HEAP: CeHeap = CeHeap;

// SAFETY: CEdev is single-threaded. No callbacks or allocating diagnostics
// run while manipulating these counters. Pointer metadata for over-aligned
// requests is inside the malloc block and is read before freeing it.
unsafe impl GlobalAlloc for CeHeap {
    #[inline(always)]
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let (low, high) = bounds();
        let align = layout.align();
        let header = size_of::<*mut u8>();
        let extra = if align == 1 { 0 } else { header + align - 1 };
        let request = layout.size().saturating_add(extra);
        let base = if request > high - low { null_mut() } else { malloc(request) };
        if base.is_null() {
            FAILURES = FAILURES.saturating_add(1);
            return base;
        }
        LIVE += layout.size();
        PEAK = PEAK.max(LIVE);
        if align == 1 {
            return base;
        }
        let start = base.add(header);
        let padding = (start as usize).wrapping_neg() & (align - 1);
        let aligned = start.add(padding);
        aligned.sub(header).cast::<*mut u8>().write_unaligned(base);
        aligned
    }

    #[inline(always)]
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        let base = if layout.align() == 1 {
            p
        } else {
            p.sub(size_of::<*mut u8>()).cast::<*mut u8>().read_unaligned()
        };
        LIVE -= layout.size();
        free(base);
    }
}

extern crate alloc;
use alloc::boxed::Box;

/// Allocate and initialize a fixed-size array directly on the heap.
/// No temporary [T; N] is placed on the calculator stack. Returns None on
/// allocation failure. Use small Copy elements such as pixels or indices.
#[inline]
pub fn try_array<T: Copy, const N: usize>(value: T) -> Option<Box<[T; N]>> {
    let layout = Layout::new::<[T; N]>();
    // SAFETY: a zero-sized Box needs a non-null aligned pointer but no storage.
    // Otherwise allocate with the same global allocator and layout as Box.
    // Every element is initialized before constructing the owning Box.
    unsafe {
        if layout.size() == 0 {
            return Some(Box::from_raw(core::ptr::NonNull::<[T; N]>::dangling().as_ptr()));
        }
        let base = alloc::alloc::alloc(layout).cast::<T>();
        if base.is_null() { return None; }
        for i in 0..N {
            base.add(i).write(value);
        }
        Some(Box::from_raw(base.cast::<[T; N]>()))
    }
}

mod sealed {
    pub trait Integer {}
    impl Integer for u8 {}
    impl Integer for u16 {}
    impl Integer for usize {}
    impl Integer for u32 {}
}

/// Allocate an integer buffer initialized with a single bulk zero-fill.
/// Only integer types whose all-zero representation is valid are accepted.
#[inline]
pub fn try_zeroed_array<T: sealed::Integer, const N: usize>() -> Option<Box<[T; N]>> {
    let layout = Layout::new::<[T; N]>();
    // SAFETY: the sealed implementations are plain integers. Empty arrays
    // have no storage and require only an aligned non-null pointer.
    unsafe {
        let p = if layout.size() == 0 {
            core::ptr::NonNull::<[T; N]>::dangling()
        } else {
            core::ptr::NonNull::new(HEAP.alloc_zeroed(layout).cast::<[T; N]>())?
        };
        Some(Box::from_raw(p.as_ptr()))
    }
}
