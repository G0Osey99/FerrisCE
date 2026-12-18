//! Generate 600 words of text, count words in a hash table, parse numbers, uppercase and hash.
#![cfg_attr(target_arch = "ez80", no_std, no_main)]
#[path = "../../common.rs"]
mod common;
#[allow(unused_imports)]
use common::lcg;

const EXPECTED: u32 = 4252779399;

use ferrisce::fixed::FixedVec;

const WORDS: [&[u8]; 16] = [
    b"alpha", b"bravo", b"charlie", b"delta", b"echo", b"foxtrot", b"golf", b"hotel",
    b"india", b"juliet", b"kilo", b"lima", b"mike", b"november", b"oscar", b"papa",
];
const SLOTS: usize = 32;

#[derive(Clone, Copy)]
struct Slot { start: u16, len: u8, count: u16 }

static mut TEXT: FixedVec<u8, 4096> = FixedVec::new();

fn fnv(word: &[u8]) -> u32 {
    word.iter().fold(2_166_136_261u32, |h, &b| (h ^ b as u32).wrapping_mul(16_777_619))
}

#[no_mangle]
#[inline(never)]
fn workload() -> u32 {
    // SAFETY: single-threaded; only this function touches TEXT.
    let text = unsafe { &mut *core::ptr::addr_of_mut!(TEXT) };
    text.clear();
    let mut seed = 77;
    for i in 0..600u16 {
        let r = lcg(&mut seed);
        if i % 7 == 6 {
            let mut n = r % 1000;
            let mut digits = [0u8; 3];
            let mut k = 3;
            loop {
                k -= 1;
                digits[k] = b'0' + (n % 10) as u8;
                n /= 10;
                if n == 0 { break; }
            }
            if text.extend_from_slice(&digits[k..]).is_err() { return 0; }
        } else if text.extend_from_slice(WORDS[(r & 15) as usize]).is_err() {
            return 0;
        }
        if text.push(b' ').is_err() { return 0; }
    }
    let mut table = [Slot { start: 0, len: 0, count: 0 }; SLOTS];
    let mut numbers = 0u32;
    let mut start = 0usize;
    for word in text.split(|&b| b == b' ') {
        if !word.is_empty() {
            if word.iter().all(u8::is_ascii_digit) {
                numbers += word.iter().fold(0u32, |n, &d| n * 10 + (d - b'0') as u32);
            } else {
                let mut s = fnv(word) as usize & (SLOTS - 1);
                loop {
                    let slot = &mut table[s];
                    if slot.count == 0 {
                        *slot = Slot { start: start as u16, len: word.len() as u8, count: 1 };
                        break;
                    }
                    let at = slot.start as usize;
                    if &text[at..at + slot.len as usize] == word {
                        slot.count += 1;
                        break;
                    }
                    s = (s + 1) & (SLOTS - 1);
                }
            }
        }
        start += word.len() + 1;
    }
    let mut sum = numbers;
    for w in WORDS.iter() {
        let mut s = fnv(w) as usize & (SLOTS - 1);
        while table[s].count != 0 {
            let at = table[s].start as usize;
            if &text[at..at + table[s].len as usize] == *w { break; }
            s = (s + 1) & (SLOTS - 1);
        }
        sum = sum.wrapping_mul(131).wrapping_add(table[s].count as u32);
    }
    text.make_ascii_uppercase();
    text.iter().fold(sum, |h, &b| h.wrapping_mul(33) ^ b as u32)
}

#[cfg(target_arch = "ez80")]
ferrisce::entry!(run);

fn run() -> u8 {
    common::report(workload(), EXPECTED)
}

#[cfg(not(target_arch = "ez80"))]
fn main() {
    std::process::exit(run() as i32);
}
