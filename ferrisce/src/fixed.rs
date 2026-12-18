//! Fixed-capacity collections that need no heap.
//!
//! Storage is inline, so each value is as large as its capacity. The TI-OS
//! stack holds only about 4 KB: put large collections in a `static`, inside
//! another struct that lives there, or behind `memory::try_array` with the
//! heap feature. Operations that would exceed the capacity return an error
//! (handing back the rejected element) instead of panicking, and position
//! arguments out of range return `None` or `Err`. No method divides.
use core::fmt;
use core::mem::{ManuallyDrop, MaybeUninit};
use core::ops::{Deref, DerefMut};
use core::ptr;
use core::slice;

/// The collection had no room for the whole input. Nothing was added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CapacityError;

impl fmt::Display for CapacityError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("fixed capacity exceeded")
    }
}

/// A vector with room for at most `N` elements, stored inline.
/// Dereferences to a slice for indexing, iteration and sorting.
pub struct FixedVec<T, const N: usize> {
    len: usize,
    buf: [MaybeUninit<T>; N],
}

impl<T, const N: usize> FixedVec<T, N> {
    pub const fn new() -> Self {
        Self { len: 0, buf: [const { MaybeUninit::uninit() }; N] }
    }

    pub const fn capacity(&self) -> usize { N }
    pub const fn len(&self) -> usize { self.len }
    pub const fn is_empty(&self) -> bool { self.len == 0 }
    pub const fn is_full(&self) -> bool { self.len == N }
    pub const fn remaining(&self) -> usize { N - self.len }

    /// Append `value`, or return it when full.
    #[inline]
    pub fn push(&mut self, value: T) -> Result<(), T> {
        if self.len == N {
            return Err(value);
        }
        self.buf[self.len].write(value);
        self.len += 1;
        Ok(())
    }

    #[inline]
    pub fn pop(&mut self) -> Option<T> {
        if self.len == 0 {
            return None;
        }
        self.len -= 1;
        // SAFETY: the element below the old length was initialized and is
        // now outside the live range, so it is read exactly once.
        Some(unsafe { self.buf[self.len].assume_init_read() })
    }

    /// Insert at `index` (at most `len`), shifting later elements up.
    /// Returns the value when full or when `index` is past the end.
    pub fn insert(&mut self, index: usize, value: T) -> Result<(), T> {
        if self.len == N || index > self.len {
            return Err(value);
        }
        // SAFETY: index <= len < N. The tail moves up one slot inside the
        // buffer, then the gap is written.
        unsafe {
            let p = self.buf.as_mut_ptr().add(index).cast::<T>();
            ptr::copy(p, p.add(1), self.len - index);
            p.write(value);
        }
        self.len += 1;
        Ok(())
    }

    /// Remove and return the element at `index`, preserving order.
    pub fn remove(&mut self, index: usize) -> Option<T> {
        if index >= self.len {
            return None;
        }
        // SAFETY: index < len. The element is read out, then the tail moves
        // down over it and the length shrinks so nothing is read twice.
        unsafe {
            let p = self.buf.as_mut_ptr().add(index).cast::<T>();
            let value = p.read();
            ptr::copy(p.add(1), p, self.len - index - 1);
            self.len -= 1;
            Some(value)
        }
    }

    /// Remove the element at `index` and move the last element into its place.
    pub fn swap_remove(&mut self, index: usize) -> Option<T> {
        if index >= self.len {
            return None;
        }
        self.len -= 1;
        // SAFETY: both slots were initialized. The last slot is now outside
        // the live range, so moving it does not duplicate it.
        unsafe {
            let base = self.buf.as_mut_ptr().cast::<T>();
            let value = base.add(index).read();
            if index != self.len {
                ptr::copy_nonoverlapping(base.add(self.len), base.add(index), 1);
            }
            Some(value)
        }
    }

    /// Drop elements from `len` onward. Larger lengths do nothing.
    pub fn truncate(&mut self, len: usize) {
        if len >= self.len {
            return;
        }
        let tail = self.len - len;
        // Shorten first so a panicking destructor cannot cause a double drop.
        self.len = len;
        // SAFETY: the tail slots were initialized and are no longer live.
        unsafe {
            let p = self.buf.as_mut_ptr().add(len).cast::<T>();
            ptr::drop_in_place(slice::from_raw_parts_mut(p, tail));
        }
    }

    pub fn clear(&mut self) { self.truncate(0); }

    /// Keep only the elements for which `keep` returns true, in order.
    pub fn retain(&mut self, mut keep: impl FnMut(&T) -> bool) {
        let len = self.len;
        self.len = 0;
        let base = self.buf.as_mut_ptr().cast::<T>();
        let mut kept = 0;
        for i in 0..len {
            // SAFETY: slots kept..i are vacated and i..len still hold live
            // elements. The length is restored only to the compacted prefix.
            // If keep panics the remaining elements leak, which is safe.
            unsafe {
                let p = base.add(i);
                if keep(&*p) {
                    if kept != i {
                        ptr::copy_nonoverlapping(p, base.add(kept), 1);
                    }
                    kept += 1;
                    self.len = kept;
                } else {
                    ptr::drop_in_place(p);
                }
            }
        }
        self.len = kept;
    }

    pub fn as_slice(&self) -> &[T] {
        // SAFETY: the first len slots are initialized.
        unsafe { slice::from_raw_parts(self.buf.as_ptr().cast(), self.len) }
    }

    pub fn as_mut_slice(&mut self) -> &mut [T] {
        // SAFETY: the first len slots are initialized and uniquely borrowed.
        unsafe { slice::from_raw_parts_mut(self.buf.as_mut_ptr().cast(), self.len) }
    }
}

impl<T: Clone, const N: usize> FixedVec<T, N> {
    /// Append clones of every element, or nothing if they do not all fit.
    pub fn extend_from_slice(&mut self, items: &[T]) -> Result<(), CapacityError> {
        if items.len() > N - self.len {
            return Err(CapacityError);
        }
        for item in items {
            self.buf[self.len].write(item.clone());
            self.len += 1;
        }
        Ok(())
    }

    /// A vector holding clones of `items`, or an error if they do not fit.
    pub fn from_slice(items: &[T]) -> Result<Self, CapacityError> {
        let mut v = Self::new();
        v.extend_from_slice(items)?;
        Ok(v)
    }
}

impl<T, const N: usize> Drop for FixedVec<T, N> {
    fn drop(&mut self) { self.clear(); }
}

impl<T, const N: usize> Default for FixedVec<T, N> {
    fn default() -> Self { Self::new() }
}

impl<T, const N: usize> Deref for FixedVec<T, N> {
    type Target = [T];
    fn deref(&self) -> &[T] { self.as_slice() }
}

impl<T, const N: usize> DerefMut for FixedVec<T, N> {
    fn deref_mut(&mut self) -> &mut [T] { self.as_mut_slice() }
}

impl<T: Clone, const N: usize> Clone for FixedVec<T, N> {
    fn clone(&self) -> Self {
        let mut v = Self::new();
        for item in self.iter() {
            v.buf[v.len].write(item.clone());
            v.len += 1;
        }
        v
    }
}

impl<T: fmt::Debug, const N: usize> fmt::Debug for FixedVec<T, N> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { self.as_slice().fmt(f) }
}

impl<T: PartialEq, const N: usize, const M: usize> PartialEq<FixedVec<T, M>> for FixedVec<T, N> {
    fn eq(&self, other: &FixedVec<T, M>) -> bool { self.as_slice() == other.as_slice() }
}

impl<T: PartialEq, const N: usize> PartialEq<[T]> for FixedVec<T, N> {
    fn eq(&self, other: &[T]) -> bool { self.as_slice() == other }
}

impl<T: PartialEq, const N: usize, const M: usize> PartialEq<[T; M]> for FixedVec<T, N> {
    fn eq(&self, other: &[T; M]) -> bool { self.as_slice() == other }
}

impl<T: Eq, const N: usize> Eq for FixedVec<T, N> {}

impl<'a, T, const N: usize> IntoIterator for &'a FixedVec<T, N> {
    type Item = &'a T;
    type IntoIter = slice::Iter<'a, T>;
    fn into_iter(self) -> Self::IntoIter { self.iter() }
}

impl<'a, T, const N: usize> IntoIterator for &'a mut FixedVec<T, N> {
    type Item = &'a mut T;
    type IntoIter = slice::IterMut<'a, T>;
    fn into_iter(self) -> Self::IntoIter { self.iter_mut() }
}

impl<T, const N: usize> IntoIterator for FixedVec<T, N> {
    type Item = T;
    type IntoIter = IntoIter<T, N>;
    fn into_iter(self) -> IntoIter<T, N> {
        let v = ManuallyDrop::new(self);
        // SAFETY: the vector is never dropped, so ownership of its live
        // elements moves into the iterator exactly once.
        IntoIter { start: 0, end: v.len, buf: unsafe { ptr::read(&v.buf) } }
    }
}

/// Owning iterator over a [FixedVec].
pub struct IntoIter<T, const N: usize> {
    start: usize,
    end: usize,
    buf: [MaybeUninit<T>; N],
}

impl<T, const N: usize> Iterator for IntoIter<T, N> {
    type Item = T;
    fn next(&mut self) -> Option<T> {
        if self.start == self.end {
            return None;
        }
        self.start += 1;
        // SAFETY: start..end are the elements not yet yielded.
        Some(unsafe { self.buf[self.start - 1].assume_init_read() })
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.end - self.start, Some(self.end - self.start))
    }
}

impl<T, const N: usize> DoubleEndedIterator for IntoIter<T, N> {
    fn next_back(&mut self) -> Option<T> {
        if self.start == self.end {
            return None;
        }
        self.end -= 1;
        // SAFETY: as in next.
        Some(unsafe { self.buf[self.end].assume_init_read() })
    }
}

impl<T, const N: usize> ExactSizeIterator for IntoIter<T, N> {}

impl<T, const N: usize> Drop for IntoIter<T, N> {
    fn drop(&mut self) {
        let rest = self.end - self.start;
        let start = self.start;
        self.start = self.end;
        // SAFETY: the unyielded elements are still live; drop them once.
        unsafe {
            let p = self.buf.as_mut_ptr().add(start).cast::<T>();
            ptr::drop_in_place(slice::from_raw_parts_mut(p, rest));
        }
    }
}

/// A double-ended ring buffer with room for `N` elements, stored inline.
/// Suited to breadth-first search queues, input buffers and undo history.
pub struct FixedDeque<T, const N: usize> {
    head: usize,
    len: usize,
    buf: [MaybeUninit<T>; N],
}

impl<T, const N: usize> FixedDeque<T, N> {
    pub const fn new() -> Self {
        Self { head: 0, len: 0, buf: [const { MaybeUninit::uninit() }; N] }
    }

    pub const fn capacity(&self) -> usize { N }
    pub const fn len(&self) -> usize { self.len }
    pub const fn is_empty(&self) -> bool { self.len == 0 }
    pub const fn is_full(&self) -> bool { self.len == N }

    /// Buffer slot of logical position `i` (at most `N`). Wraps by
    /// subtraction because division is a slow library call on the eZ80.
    #[inline(always)]
    fn slot(&self, i: usize) -> usize {
        let p = self.head + i;
        if p >= N { p - N } else { p }
    }

    #[inline]
    pub fn push_back(&mut self, value: T) -> Result<(), T> {
        if self.len == N {
            return Err(value);
        }
        let s = self.slot(self.len);
        self.buf[s].write(value);
        self.len += 1;
        Ok(())
    }

    #[inline]
    pub fn push_front(&mut self, value: T) -> Result<(), T> {
        if self.len == N {
            return Err(value);
        }
        self.head = if self.head == 0 { N - 1 } else { self.head - 1 };
        self.buf[self.head].write(value);
        self.len += 1;
        Ok(())
    }

    #[inline]
    pub fn pop_front(&mut self) -> Option<T> {
        if self.len == 0 {
            return None;
        }
        let h = self.head;
        self.head = self.slot(1);
        self.len -= 1;
        // SAFETY: the old head was live and has left the live range.
        Some(unsafe { self.buf[h].assume_init_read() })
    }

    #[inline]
    pub fn pop_back(&mut self) -> Option<T> {
        if self.len == 0 {
            return None;
        }
        self.len -= 1;
        let s = self.slot(self.len);
        // SAFETY: the old back was live and has left the live range.
        Some(unsafe { self.buf[s].assume_init_read() })
    }

    pub fn get(&self, i: usize) -> Option<&T> {
        if i >= self.len {
            return None;
        }
        // SAFETY: logical positions below len are initialized.
        Some(unsafe { self.buf[self.slot(i)].assume_init_ref() })
    }

    pub fn get_mut(&mut self, i: usize) -> Option<&mut T> {
        if i >= self.len {
            return None;
        }
        let s = self.slot(i);
        // SAFETY: as in get, borrowed uniquely.
        Some(unsafe { self.buf[s].assume_init_mut() })
    }

    pub fn front(&self) -> Option<&T> { self.get(0) }
    pub fn back(&self) -> Option<&T> { self.len.checked_sub(1).and_then(|i| self.get(i)) }

    /// The live elements in order, as the part up to the end of the buffer
    /// and the part that wrapped to its start.
    pub fn as_slices(&self) -> (&[T], &[T]) {
        let first = if self.len > N - self.head { N - self.head } else { self.len };
        // SAFETY: head..head+first and 0..len-first are the live slots.
        unsafe {
            let base = self.buf.as_ptr().cast::<T>();
            (
                slice::from_raw_parts(base.add(self.head), first),
                slice::from_raw_parts(base, self.len - first),
            )
        }
    }

    pub fn as_mut_slices(&mut self) -> (&mut [T], &mut [T]) {
        let first = if self.len > N - self.head { N - self.head } else { self.len };
        // SAFETY: as in as_slices. The two ranges do not overlap.
        unsafe {
            let base = self.buf.as_mut_ptr().cast::<T>();
            (
                slice::from_raw_parts_mut(base.add(self.head), first),
                slice::from_raw_parts_mut(base, self.len - first),
            )
        }
    }

    pub fn iter(&self) -> core::iter::Chain<slice::Iter<'_, T>, slice::Iter<'_, T>> {
        let (a, b) = self.as_slices();
        a.iter().chain(b.iter())
    }

    pub fn iter_mut(&mut self) -> core::iter::Chain<slice::IterMut<'_, T>, slice::IterMut<'_, T>> {
        let (a, b) = self.as_mut_slices();
        a.iter_mut().chain(b.iter_mut())
    }

    pub fn clear(&mut self) {
        let (a, b) = self.as_mut_slices();
        let (a, b) = (a as *mut [T], b as *mut [T]);
        self.head = 0;
        self.len = 0;
        // SAFETY: both ranges held live elements and are no longer tracked.
        unsafe {
            ptr::drop_in_place(a);
            ptr::drop_in_place(b);
        }
    }
}

impl<T, const N: usize> Drop for FixedDeque<T, N> {
    fn drop(&mut self) { self.clear(); }
}

impl<T, const N: usize> Default for FixedDeque<T, N> {
    fn default() -> Self { Self::new() }
}

impl<T: Clone, const N: usize> Clone for FixedDeque<T, N> {
    fn clone(&self) -> Self {
        let mut d = Self::new();
        for item in self.iter() {
            d.buf[d.len].write(item.clone());
            d.len += 1;
        }
        d
    }
}

impl<T: fmt::Debug, const N: usize> fmt::Debug for FixedDeque<T, N> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.debug_list().entries(self.iter()).finish() }
}

impl<'a, T, const N: usize> IntoIterator for &'a FixedDeque<T, N> {
    type Item = &'a T;
    type IntoIter = core::iter::Chain<slice::Iter<'a, T>, slice::Iter<'a, T>>;
    fn into_iter(self) -> Self::IntoIter { self.iter() }
}

/// UTF-8 text with room for `N` bytes, stored inline. Implements
/// `fmt::Write`, so `write!` formats into it without the heap.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct FixedString<const N: usize> {
    bytes: FixedVec<u8, N>,
}

impl<const N: usize> FixedString<N> {
    pub const fn new() -> Self { Self { bytes: FixedVec::new() } }
    pub const fn capacity(&self) -> usize { N }
    pub const fn len(&self) -> usize { self.bytes.len() }
    pub const fn is_empty(&self) -> bool { self.bytes.is_empty() }

    pub fn as_str(&self) -> &str {
        // SAFETY: only whole UTF-8 strings are ever appended, and truncate
        // and pop cut at character boundaries.
        unsafe { core::str::from_utf8_unchecked(self.bytes.as_slice()) }
    }

    pub fn as_bytes(&self) -> &[u8] { self.bytes.as_slice() }

    /// Append all of `s`, or nothing if it does not fit.
    pub fn push_str(&mut self, s: &str) -> Result<(), CapacityError> {
        self.bytes.extend_from_slice(s.as_bytes())
    }

    pub fn push(&mut self, c: char) -> Result<(), CapacityError> {
        self.push_str(c.encode_utf8(&mut [0; 4]))
    }

    pub fn pop(&mut self) -> Option<char> {
        let c = self.as_str().chars().next_back()?;
        self.bytes.truncate(self.len() - c.len_utf8());
        Some(c)
    }

    /// Shorten to `len` bytes. Returns false, changing nothing, when `len`
    /// is not on a character boundary.
    pub fn truncate(&mut self, len: usize) -> bool {
        if !self.as_str().is_char_boundary(len) {
            return false;
        }
        self.bytes.truncate(len);
        true
    }

    pub fn clear(&mut self) { self.bytes.clear(); }
}

impl<const N: usize> TryFrom<&str> for FixedString<N> {
    type Error = CapacityError;
    fn try_from(s: &str) -> Result<Self, CapacityError> {
        let mut out = Self::new();
        out.push_str(s)?;
        Ok(out)
    }
}

impl<const N: usize> Deref for FixedString<N> {
    type Target = str;
    fn deref(&self) -> &str { self.as_str() }
}

impl<const N: usize> fmt::Write for FixedString<N> {
    /// Each piece is appended whole or not at all; on overflow `write!`
    /// returns an error and keeps the pieces written before it.
    fn write_str(&mut self, s: &str) -> fmt::Result { self.push_str(s).map_err(|_| fmt::Error) }
}

impl<const N: usize> fmt::Display for FixedString<N> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str(self.as_str()) }
}

impl<const N: usize> fmt::Debug for FixedString<N> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { fmt::Debug::fmt(self.as_str(), f) }
}

impl<const N: usize> PartialEq<str> for FixedString<N> {
    fn eq(&self, other: &str) -> bool { self.as_str() == other }
}

impl<const N: usize> PartialEq<&str> for FixedString<N> {
    fn eq(&self, other: &&str) -> bool { self.as_str() == *other }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use core::cell::Cell;
    use core::fmt::Write;

    /// Counts its drops so leaks and double drops show up.
    struct Tracked<'a>(u8, &'a Cell<u32>);
    impl Drop for Tracked<'_> {
        fn drop(&mut self) { self.1.set(self.1.get() + 1); }
    }
    impl Clone for Tracked<'_> {
        fn clone(&self) -> Self { Tracked(self.0, self.1) }
    }

    #[test]
    fn vec_edits() {
        let mut v = FixedVec::<u8, 4>::new();
        assert!(v.is_empty() && v.capacity() == 4);
        for x in [1, 2, 3, 4] { v.push(x).unwrap(); }
        assert_eq!(v.push(5), Err(5));
        assert!(v.is_full() && v == [1, 2, 3, 4]);
        assert_eq!(v.insert(0, 9), Err(9));
        assert_eq!(v.remove(1), Some(2));
        assert_eq!(v.remove(3), None);
        assert_eq!(v.insert(4, 7), Err(7));
        v.insert(3, 7).unwrap();
        assert_eq!(v, [1, 3, 4, 7]);
        assert_eq!(v.swap_remove(0), Some(1));
        assert_eq!(v, [7, 3, 4]);
        assert_eq!(v.swap_remove(2), Some(4));
        v.sort_unstable();
        assert_eq!(v.as_slice(), &[3, 7]);
        assert_eq!(v.extend_from_slice(&[1, 2, 3]), Err(CapacityError));
        assert_eq!(v.len(), 2);
        v.extend_from_slice(&[1, 2]).unwrap();
        v.retain(|&x| x != 7 && x != 2);
        assert_eq!(v, [3, 1]);
        assert_eq!(v.pop(), Some(1));
        assert_eq!(v.pop(), Some(3));
        assert_eq!(v.pop(), None);
        assert_eq!(FixedVec::<u8, 2>::from_slice(&[1, 2, 3]), Err(CapacityError));
    }

    #[test]
    fn zero_capacity() {
        let mut v = FixedVec::<u32, 0>::new();
        assert_eq!(v.push(1), Err(1));
        assert!(v.is_full() && v.pop().is_none() && v.into_iter().next().is_none());
        let mut d = FixedDeque::<u32, 0>::new();
        assert_eq!(d.push_front(1), Err(1));
        assert_eq!(d.push_back(2), Err(2));
        assert!(d.pop_back().is_none() && d.iter().next().is_none());
    }

    #[test]
    fn vec_drops_each_element_once() {
        let drops = Cell::new(0);
        {
            let mut v = FixedVec::<Tracked, 6>::new();
            for i in 0..6 { assert!(v.push(Tracked(i, &drops)).is_ok()); }
            let rejected = v.push(Tracked(9, &drops));
            assert!(rejected.is_err());
            drop(rejected);
            assert_eq!(drops.get(), 1);
            v.retain(|t| t.0 % 2 == 0);
            assert_eq!(drops.get(), 4);
            assert_eq!(v.iter().map(|t| t.0).collect::<std::vec::Vec<_>>(), [0, 2, 4]);
            let w = v.clone();
            drop(w);
            assert_eq!(drops.get(), 7);
            v.truncate(1);
            assert_eq!(drops.get(), 9);
        }
        assert_eq!(drops.get(), 10);
        let mut v = FixedVec::<Tracked, 4>::new();
        for i in 0..4 { assert!(v.push(Tracked(i, &drops)).is_ok()); }
        let mut it = v.into_iter();
        assert_eq!(it.next().map(|t| t.0), Some(0));
        assert_eq!(it.next_back().map(|t| t.0), Some(3));
        assert_eq!(it.len(), 2);
        drop(it);
        assert_eq!(drops.get(), 14);
    }

    #[test]
    fn deque_wraps() {
        let mut d = FixedDeque::<u16, 4>::new();
        for x in 0..4 { d.push_back(x).unwrap(); }
        assert_eq!(d.push_back(4), Err(4));
        // Rotate the head around the buffer several times.
        for x in 4..30 {
            assert_eq!(d.pop_front(), Some(x - 4));
            d.push_back(x).unwrap();
            assert!(d.iter().copied().eq(x - 3..=x));
            let (a, b) = d.as_slices();
            assert_eq!(a.len() + b.len(), 4);
        }
        assert_eq!(d.pop_back(), Some(29));
        d.push_front(99).unwrap();
        assert_eq!((d.front(), d.back(), d.get(4)), (Some(&99), Some(&28), None));
        *d.get_mut(1).unwrap() += 1;
        assert!(d.iter().copied().eq([99, 27, 27, 28]));
        for x in d.iter_mut() { *x *= 2; }
        assert_eq!(std::format!("{d:?}"), "[198, 54, 54, 56]");
    }

    #[test]
    fn deque_drops_each_element_once() {
        let drops = Cell::new(0);
        {
            let mut d = FixedDeque::<Tracked, 3>::new();
            for i in 0..3 { assert!(d.push_back(Tracked(i, &drops)).is_ok()); }
            drop(d.pop_front());
            drop(d.pop_front());
            for i in 3..5 { assert!(d.push_back(Tracked(i, &drops)).is_ok()); }
            assert_eq!(drops.get(), 2);
            let c = d.clone();
            drop(c);
            assert_eq!(drops.get(), 5);
        }
        assert_eq!(drops.get(), 8);
    }

    #[test]
    fn strings() {
        let mut s = FixedString::<8>::new();
        write!(s, "{}-{}", 12, "ab").unwrap();
        assert_eq!(s, "12-ab");
        assert!(write!(s, "{}", "long").is_err());
        assert_eq!(s.as_str(), "12-ab");
        s.push('é').unwrap();
        assert_eq!(s.len(), 7);
        assert_eq!(s.push('é'), Err(CapacityError));
        assert!(!s.truncate(6));
        assert_eq!(s.pop(), Some('é'));
        assert!(s.truncate(2));
        assert_eq!(std::format!("{s}/{s:?}"), "12/\"12\"");
        assert_eq!(FixedString::<2>::try_from("abc"), Err(CapacityError));
        assert_eq!(&*FixedString::<3>::try_from("abc").unwrap(), "abc");
    }
}
