//! Whole AppVar reads and writes using the calculator's FileIOC library.
//! Names use a conservative ASCII subset of calculator variable names.
//! No handles or pointers into movable TI-OS memory escape this module.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Name,
    TooLarge,
    Open,
    BufferTooSmall,
    Transfer,
    Close,
}

extern "C" {
    fn ti_Open(name: *const u8, mode: *const u8) -> u8;
    fn ti_Close(handle: u8) -> isize;
    fn ti_GetSize(handle: u8) -> u16;
    fn ti_Read(dst: *mut u8, size: usize, count: usize, handle: u8) -> usize;
    fn ti_Write(src: *const u8, size: usize, count: usize, handle: u8) -> usize;
}

fn with_file<T>(name: &str, mode: &[u8; 2], op: impl FnOnce(u8) -> Result<T, Error>) -> Result<T, Error> {
    let mut key = [0u8; 9];
    if name.is_empty() || name.len() > 8 || !name.as_bytes()[0].is_ascii_uppercase() {
        return Err(Error::Name);
    }
    for (i, b) in name.bytes().enumerate() {
        if !b.is_ascii_uppercase() && !b.is_ascii_digit() {
            return Err(Error::Name);
        }
        key[i] = b;
    }
    let h = unsafe { ti_Open(key.as_ptr(), mode.as_ptr()) };
    if h == 0 { return Err(Error::Open); }
    let result = op(h);
    let closed = unsafe { ti_Close(h) };
    if closed == 0 && result.is_ok() { Err(Error::Close) } else { result }
}

/// Return the stored length without moving an archived variable to RAM.
pub fn len(name: &str) -> Result<usize, Error> {
    with_file(name, b"r\0", |h| Ok(unsafe { ti_GetSize(h) as usize }))
}

/// Read the complete variable. An undersized buffer is left untouched.
pub fn read(name: &str, dst: &mut [u8]) -> Result<usize, Error> {
    with_file(name, b"r\0", |h| {
        let n = unsafe { ti_GetSize(h) as usize };
        if n > dst.len() { return Err(Error::BufferTooSmall); }
        if n != 0 && unsafe { ti_Read(dst.as_mut_ptr(), 1, n, h) } != n {
            return Err(Error::Transfer);
        }
        Ok(n)
    })
}

/// Create or overwrite a RAM AppVar. FileIOC truncates the old variable on
/// open, so a failed write may lose old contents. This is not atomic.
pub fn replace(name: &str, bytes: &[u8]) -> Result<(), Error> {
    if bytes.len() > 65512 { return Err(Error::TooLarge); }
    with_file(name, b"w\0", |h| {
        if !bytes.is_empty() && unsafe { ti_Write(bytes.as_ptr(), 1, bytes.len(), h) } != bytes.len() {
            return Err(Error::Transfer);
        }
        Ok(())
    })
}
