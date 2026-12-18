//! str and char handling from core.
use core::hint::black_box as bb;
use ferrisce::check;
use ferrisce::testing::{Test, Value};

pub const TESTS: &[Test] = ferrisce::tests![utf8, split_find, parse_text, chars_case];
pub const VALUES: &[Value] = ferrisce::values![str_digest];

fn utf8() -> Result<(), u32> {
    let input: &[u8] = bb(b"16777215:Rust\xC3\xA9\xFF");
    let err = core::str::from_utf8(input).err();
    check!(err.map(|e| e.valid_up_to()) == Some(15));
    check!(core::str::from_utf8(&input[..15]).is_ok());
    check!(core::str::from_utf8(bb(b"\xE2\x82")).is_err());
    let long = bb("The quick brown fox jumps over the lazy dog, gr\u{fc}\u{df}e! \u{1F980}");
    check!(core::str::from_utf8(long.as_bytes()).is_ok());
    check!(long.chars().count() == 53 && long.len() == 58);
    Ok(())
}

fn split_find() -> Result<(), u32> {
    let text = bb("16777215:Rusté");
    let Some((number, word)) = text.split_once(':') else { return Err(line!()) };
    check!(number == "16777215" && word == "Rusté");
    check!(bb("a,b,,c").split(',').count() == 4);
    check!(bb("key = value").split_once(" = ") == Some(("key", "value")));
    check!(bb("hello world").find('o') == Some(4) && bb("hello world").rfind('o') == Some(7));
    check!(bb("hello world").find("wor") == Some(6) && bb("abc").find('z').is_none());
    check!(bb("a-b_c").split(['-', '_']).nth(2) == Some("c"));
    check!(bb("  pad \t").trim() == "pad" && bb("xxabcxx").trim_matches('x') == "abc");
    check!(bb("one\ntwo\r\nthree").lines().nth(1) == Some("two"));
    check!(bb("prefix-body").strip_prefix("prefix-") == Some("body"));
    check!(bb(b"abcabc").rsplit(|&c| c == b'b').count() == 3);
    check!(bb("aXbXc").rsplitn(2, 'X').next() == Some("c"));
    check!(bb("abcdefghijklmnopqrstuvwxyz0123456789").contains("xyz01"));
    Ok(())
}

fn parse_text() -> Result<(), u32> {
    check!(bb("16777215").parse::<u32>() == Ok(16_777_215));
    check!(bb("-42").parse::<i16>() == Ok(-42) && bb("300").parse::<u8>().is_err());
    check!(bb("ff").parse::<u8>().is_err() && u8::from_str_radix(bb("ff"), 16) == Ok(255));
    check!(bb("true").parse::<bool>() == Ok(true) && bb("x").parse::<char>() == Ok('x'));
    #[cfg(target_arch = "ez80")]
    check!(bb("16777215").parse::<usize>() == Ok(usize::MAX) && bb("16777216").parse::<usize>().is_err());
    Ok(())
}

fn chars_case() -> Result<(), u32> {
    let mut buf = [0u8; 16];
    let s = bb("Mixed Case 42");
    let n = s.len();
    buf[..n].copy_from_slice(s.as_bytes());
    buf[..n].make_ascii_uppercase();
    check!(&buf[..n] == b"MIXED CASE 42");
    check!(bb('7').to_digit(10) == Some(7) && bb('g').to_digit(16).is_none());
    check!(char::from_u32(bb(0x1F980)) == Some('\u{1F980}') && char::from_u32(bb(0xD800)).is_none());
    let mut enc = [0u8; 4];
    check!(bb('é').encode_utf8(&mut enc).len() == 2 && enc[..2] == [0xC3, 0xA9]);
    check!(bb('ß').is_alphabetic() && bb('9').is_numeric() && !bb('!').is_alphanumeric());
    check!(bb("ÀB").char_indices().nth(1) == Some((2, 'B')));
    check!(bb("abc").eq_ignore_ascii_case("ABC") && bb("b") > bb("abc"));
    Ok(())
}

fn str_digest() -> u64 {
    let text = bb("FerrisCE: Rust on the TI-84 Plus CE. ünïcödé, 24-bit pointers, \u{1F980} crabs.");
    let mut h = 0u64;
    for word in text.split_whitespace() {
        h = h.wrapping_mul(131).wrapping_add(word.len() as u64);
        h ^= word.chars().rev().map(|c| c as u64).fold(7u64, |a, c| a.wrapping_mul(31) ^ c);
        h = h.wrapping_add(word.find(|c: char| c.is_ascii_digit()).map_or(99, |i| i as u64));
    }
    h ^ text.chars().filter(|c| !c.is_ascii()).count() as u64
}
