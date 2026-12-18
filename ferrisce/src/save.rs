//! Two alternating RAM AppVars for small, versioned records. Use unique
//! names and tag per game. No untrusted data is transmuted to Rust types.
use crate::appvar::{self, Error};

pub struct Journal<'a> {
    pub names: [&'a str; 2],
    pub tag: [u8; 2],
    pub version: u8,
}

#[derive(Debug, PartialEq, Eq)]
pub enum SaveError {
    Io(Error),
    Foreign,
    Corrupt,
    Verify,
}

// CRC-16/CCITT-FALSE over magic, tag, version, sequence and payload.
fn crc(bytes: &[u8]) -> u16 {
    let mut c = 0xffffu16;
    for &v in bytes {
        c ^= (v as u16) << 8;
        for _ in 0..8 {
            c = (c << 1) ^ if c & 0x8000 != 0 { 0x1021 } else { 0 };
        }
    }
    c
}

impl Journal<'_> {
    fn newest(&self) -> Result<Option<(usize, [u8; 16])>, SaveError> {
        if self.names[0] == self.names[1] { return Err(SaveError::Io(Error::Name)); }
        let mut latest: Option<(usize, [u8; 16])> = None;
        let mut damaged = false;
        for index in 0..2 {
            let mut r = [0; 16];
            match appvar::read(self.names[index], &mut r) {
                Err(Error::Open) => continue,
                Err(e) => return Err(SaveError::Io(e)),
                Ok(n) => {
                    if n < 5 || r[..5] != [b'F', b'9', self.tag[0], self.tag[1], self.version] {
                        return Err(SaveError::Foreign);
                    }
                    if n != 16 || crc(&r[..14]).to_le_bytes() != r[14..] {
                        damaged = true;
                        continue;
                    }
                }
            }
            if latest.as_ref().is_none_or(|(_, old)| (r[5].wrapping_sub(old[5]) as i8) > 0) {
                latest = Some((index, r));
            }
        }
        if damaged && latest.is_none() { return Err(SaveError::Corrupt); }
        Ok(latest)
    }

    /// Decode the latest verified payload. Encode fields with to_le_bytes.
    pub fn load(&self) -> Result<Option<[u8; 8]>, SaveError> {
        Ok(self.newest()?.map(|(_, r)| r[6..14].try_into().unwrap()))
    }

    /// Replace the inactive slot, then verify its contents. The last good
    /// slot remains untouched, and appvar::replace never leaves the written
    /// slot half-updated.
    pub fn store(&self, payload: [u8; 8]) -> Result<(), SaveError> {
        let (index, seq) = match self.newest()? {
            None => (0, 0),
            Some((i, old)) => (1 - i, old[5].wrapping_add(1)),
        };
        let mut r = [0; 16];
        r[..6].copy_from_slice(&[b'F', b'9', self.tag[0], self.tag[1], self.version, seq]);
        r[6..14].copy_from_slice(&payload);
        let check = crc(&r[..14]);
        r[14..].copy_from_slice(&check.to_le_bytes());
        appvar::replace(self.names[index], &r).map_err(SaveError::Io)?;
        let mut copy = [0; 16];
        if appvar::read(self.names[index], &mut copy) != Ok(16) || copy != r {
            return Err(SaveError::Verify);
        }
        Ok(())
    }
}
