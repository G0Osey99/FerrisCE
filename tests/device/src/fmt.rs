//! core::fmt into a fixed buffer. Exact strings are checked on both
//! targets, and a digest of a larger formatting run is compared.
use core::fmt::{self, Write};
use core::hint::black_box as bb;
use ferrisce::check;
use ferrisce::testing::{Test, Value};

pub const TESTS: &[Test] = ferrisce::tests![fmt_ints, fmt_padding, fmt_debug, fmt_errors];
pub const VALUES: &[Value] = ferrisce::values![fmt_digest];

pub struct Buf {
    data: [u8; 96],
    len: usize,
}

impl Buf {
    pub fn new() -> Self {
        Buf { data: [0; 96], len: 0 }
    }
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.data[..self.len]).unwrap_or("<utf8>")
    }
}

impl Write for Buf {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let end = self.len.checked_add(s.len()).ok_or(fmt::Error)?;
        self.data.get_mut(self.len..end).ok_or(fmt::Error)?.copy_from_slice(s.as_bytes());
        self.len = end;
        Ok(())
    }
}

macro_rules! fmt_eq {
    ($expect:expr, $($arg:tt)*) => {{
        let mut b = Buf::new();
        check!(write!(b, $($arg)*).is_ok());
        check!(b.as_str() == $expect);
    }};
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Mode {
    Idle,
    Run(u8),
}

#[derive(Debug)]
#[allow(dead_code)]
struct Point {
    x: i16,
    y: i16,
    mode: Mode,
}

fn fmt_ints() -> Result<(), u32> {
    fmt_eq!("0 255 -128 65535", "{} {} {} {}", bb(0u8), bb(255u8), bb(-128i8), bb(65535u16));
    fmt_eq!("4294967295 -2147483648", "{} {}", bb(u32::MAX), bb(i32::MIN));
    fmt_eq!("18446744073709551615", "{}", bb(u64::MAX));
    fmt_eq!("-9223372036854775808", "{}", bb(i64::MIN));
    fmt_eq!("ff 0xBEEF 0o17 0b101", "{:x} {:#X} {:#o} {:#b}", bb(255u8), bb(0xbeefu16), bb(15u8), bb(5u8));
    #[cfg(target_arch = "ez80")]
    fmt_eq!("16777215:-8388608", "{}:{}", bb(usize::MAX), bb(isize::MIN));
    Ok(())
}

fn fmt_padding() -> Result<(), u32> {
    fmt_eq!("[   42][42   ][ 42  ][00042]", "[{:5}][{:<5}][{:^5}][{:05}]", bb(42u8), bb(42u8), bb(42u8), bb(42u8));
    fmt_eq!("[  abc][abc**][+7][-0007]", "[{:>5}][{:*<5}][{:+}][{:05}]", bb("abc"), bb("abc"), bb(7i8), bb(-7i16));
    fmt_eq!("[0x002a]", "[{:#06x}]", bb(42u32));
    Ok(())
}

fn fmt_debug() -> Result<(), u32> {
    let p = Point { x: -3, y: 400, mode: Mode::Run(9) };
    fmt_eq!("Point { x: -3, y: 400, mode: Run(9) }", "{:?}", bb(&p));
    fmt_eq!("Some(Idle) None [1, 2, 3] \"q\\\"\" 'x'", "{:?} {:?} {:?} {:?} {:?}", bb(Some(Mode::Idle)), bb(None::<u8>), bb([1u8, 2, 3]), bb("q\""), bb('x'));
    fmt_eq!("(1, true, \"é\")", "{:?}", bb((1u8, true, "é")));
    Ok(())
}

fn fmt_errors() -> Result<(), u32> {
    let mut b = Buf::new();
    // 100 digits do not fit in 96 bytes.
    let r = write!(b, "{:0100}", bb(1u8));
    check!(r.is_err());
    Ok(())
}

fn fmt_digest() -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for i in 0..48u32 {
        let mut b = Buf::new();
        let v = bb(i.wrapping_mul(2_654_435_761));
        let _ = write!(b, "{v}|{v:x}|{:>9}|{:?}|{}", v as i32, (v as u8, v as i16), v as u64 * 1_000_003);
        for &c in &b.data[..b.len] {
            h = (h ^ c as u64).wrapping_mul(0x100_0000_01b3);
        }
    }
    h
}
