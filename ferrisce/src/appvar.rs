//! Whole AppVar reads and writes using the calculator's FileIOC library.
//! Names use a conservative ASCII subset of calculator variable names.
//! No handles or pointers into movable TI-OS memory escape this module.
//!
//! [replace] is crash-safe: it writes a shadow copy, then swaps it in. The
//! shadow of `NAME` is `nAME` (first letter in lowercase), which no valid
//! name here can collide with. If power fails or the program dies between
//! the delete and the rename, the next [read], [len] or [replace] finishes
//! the swap, so readers see either the old or the new contents, never a
//! truncated mix. Both copies exist briefly, so replacing needs free RAM for
//! the new data.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Name,
    TooLarge,
    Open,
    BufferTooSmall,
    Transfer,
    Close,
    /// Archiving or unarchiving failed, for example with a full archive.
    Archive,
    /// Deleting or renaming failed while swapping in a new copy.
    Commit,
}

extern "C" {
    fn ti_Open(name: *const u8, mode: *const u8) -> u8;
    fn ti_Close(handle: u8) -> isize;
    fn ti_GetSize(handle: u8) -> u16;
    fn ti_Read(dst: *mut u8, size: usize, count: usize, handle: u8) -> usize;
    fn ti_Write(src: *const u8, size: usize, count: usize, handle: u8) -> usize;
    fn ti_Delete(name: *const u8) -> isize;
    fn ti_Rename(old: *const u8, new: *const u8) -> u8;
    fn ti_SetArchiveStatus(archive: u8, handle: u8) -> isize;
    fn ti_IsArchived(handle: u8) -> isize;
}

/// A validated, NUL-terminated name and its shadow.
struct Key {
    name: [u8; 9],
    shadow: [u8; 9],
}

fn key(name: &str) -> Result<Key, Error> {
    let bytes = name.as_bytes();
    if bytes.is_empty() || bytes.len() > 8 || !bytes[0].is_ascii_uppercase() {
        return Err(Error::Name);
    }
    let mut k = Key { name: [0; 9], shadow: [0; 9] };
    for (i, &b) in bytes.iter().enumerate() {
        if !b.is_ascii_uppercase() && !b.is_ascii_digit() {
            return Err(Error::Name);
        }
        k.name[i] = b;
        k.shadow[i] = b;
    }
    k.shadow[0] = bytes[0].to_ascii_lowercase();
    Ok(k)
}

fn exists(name: &[u8; 9]) -> bool {
    let h = unsafe { ti_Open(name.as_ptr(), b"r\0".as_ptr()) };
    if h != 0 {
        unsafe { ti_Close(h) };
    }
    h != 0
}

/// Finish a swap that was interrupted after the old copy was deleted.
/// A shadow next to a live variable is an unfinished write and is dropped.
fn recover(k: &Key) -> Result<(), Error> {
    if !exists(&k.shadow) {
        return Ok(());
    }
    if exists(&k.name) {
        unsafe { ti_Delete(k.shadow.as_ptr()) };
        return Ok(());
    }
    if unsafe { ti_Rename(k.shadow.as_ptr(), k.name.as_ptr()) } != 0 {
        return Err(Error::Commit);
    }
    Ok(())
}

fn with_file<T>(name: &[u8; 9], mode: &[u8; 2], op: impl FnOnce(u8) -> Result<T, Error>) -> Result<T, Error> {
    let h = unsafe { ti_Open(name.as_ptr(), mode.as_ptr()) };
    if h == 0 { return Err(Error::Open); }
    let result = op(h);
    let closed = unsafe { ti_Close(h) };
    if closed == 0 && result.is_ok() { Err(Error::Close) } else { result }
}

/// Return the stored length without moving an archived variable to RAM.
pub fn len(name: &str) -> Result<usize, Error> {
    let k = key(name)?;
    recover(&k)?;
    with_file(&k.name, b"r\0", |h| Ok(unsafe { ti_GetSize(h) as usize }))
}

/// Read the complete variable. An undersized buffer is left untouched.
/// Archived variables are read in place.
pub fn read(name: &str, dst: &mut [u8]) -> Result<usize, Error> {
    let k = key(name)?;
    recover(&k)?;
    with_file(&k.name, b"r\0", |h| {
        let n = unsafe { ti_GetSize(h) as usize };
        if n > dst.len() { return Err(Error::BufferTooSmall); }
        if n != 0 && unsafe { ti_Read(dst.as_mut_ptr(), 1, n, h) } != n {
            return Err(Error::Transfer);
        }
        Ok(n)
    })
}

/// Create or replace a RAM AppVar without exposing partial contents. The
/// new copy is written and checked under the shadow name, then the old
/// variable (in RAM or archive) is deleted and the shadow renamed. The new
/// variable is in RAM: call [set_archived] to move it to the archive.
pub fn replace(name: &str, bytes: &[u8]) -> Result<(), Error> {
    if bytes.len() > 65512 { return Err(Error::TooLarge); }
    let k = key(name)?;
    recover(&k)?;
    with_file(&k.shadow, b"w\0", |h| {
        if !bytes.is_empty() && unsafe { ti_Write(bytes.as_ptr(), 1, bytes.len(), h) } != bytes.len() {
            return Err(Error::Transfer);
        }
        if unsafe { ti_GetSize(h) } as usize != bytes.len() {
            return Err(Error::Transfer);
        }
        Ok(())
    })
    .inspect_err(|_| unsafe {
        ti_Delete(k.shadow.as_ptr());
    })?;
    if exists(&k.name) && unsafe { ti_Delete(k.name.as_ptr()) } == 0 {
        unsafe { ti_Delete(k.shadow.as_ptr()) };
        return Err(Error::Commit);
    }
    // From here a crash leaves only the shadow, which recover() promotes.
    if unsafe { ti_Rename(k.shadow.as_ptr(), k.name.as_ptr()) } != 0 {
        return Err(Error::Commit);
    }
    Ok(())
}

/// Delete a variable and any unfinished shadow. Missing variables are fine.
pub fn delete(name: &str) -> Result<(), Error> {
    let k = key(name)?;
    unsafe { ti_Delete(k.shadow.as_ptr()) };
    if exists(&k.name) && unsafe { ti_Delete(k.name.as_ptr()) } == 0 {
        return Err(Error::Commit);
    }
    Ok(())
}

/// Whether the variable is stored in the archive (flash).
pub fn is_archived(name: &str) -> Result<bool, Error> {
    let k = key(name)?;
    recover(&k)?;
    with_file(&k.name, b"r\0", |h| Ok(unsafe { ti_IsArchived(h) } != 0))
}

/// Move a variable to the archive, where it survives a RAM clear, or back
/// to RAM. Archiving can start a garbage collection, which TI-OS may
/// announce on screen and which takes several seconds on hardware.
pub fn set_archived(name: &str, archived: bool) -> Result<(), Error> {
    let k = key(name)?;
    recover(&k)?;
    with_file(&k.name, b"r\0", |h| {
        if unsafe { ti_SetArchiveStatus(archived as u8, h) } == 0 { Err(Error::Archive) } else { Ok(()) }
    })
}
