#![no_std]
#![no_main]
extern crate alloc;
use alloc::{boxed::Box, string::String, vec::Vec, collections::{BTreeMap, VecDeque}};
use ferrisce::{memory, check, testing::Test};
use core::hint::black_box as bb;

ferrisce::entry!(run);
const TESTS: &[Test] = ferrisce::tests![collections, exhaustion, alignment, pressure, storage, crash_safety, journal, frames, stack_depth];

fn collections() -> Result<(), u32> {
    let start = memory::stats();
    {
        let mut v = Vec::new();
        for i in 0..257u16 { v.push(bb(i)); }
        check!(v[256] == 256 && v[17] == 17);
        let mut s = String::from("Ferris");
        s.push_str("CE");
        let b = Box::new(bb(12345u32));
        check!(s == "FerrisCE" && *b == 12345);
        let mut q = VecDeque::from(v);
        q.push_front(42);
        check!(q.pop_front() == Some(42) && q.pop_back() == Some(256));
        let mut map = BTreeMap::new();
        for i in 0..64u16 { map.insert(i, i * 2); }
        check!(map.remove(&37) == Some(74) && map.len() == 63);
        check!(memory::stats().live > start.live);
    }
    check!(memory::stats().live == start.live);
    Ok(())
}

fn exhaustion() -> Result<(), u32> {
    let mut v = alloc::vec![bb(77u8); 32];
    let s = memory::stats();
    check!(v.try_reserve_exact(s.capacity).is_err());
    check!(v.len() == 32 && v[31] == 77);
    check!(memory::stats().failures > s.failures);
    check!(v.try_reserve(usize::MAX).is_err());
    Ok(())
}

fn alignment() -> Result<(), u32> {
    use alloc::alloc::{alloc_zeroed, dealloc, Layout};
    for a in [1, 2, 4, 8, 32, 256] {
        let layout = Layout::from_size_align(37, bb(a)).unwrap();
        unsafe {
            let p = alloc_zeroed(layout);
            check!(!p.is_null() && (p as usize) % a == 0);
            check!(p.read() == 0 && p.add(36).read() == 0);
            p.add(36).write(42);
            dealloc(p, layout);
        }
    }
    Ok(())
}

fn pressure() -> Result<(), u32> {
    let before = memory::stats();
    check!(memory::try_array::<u8, 0>(1).unwrap().is_empty());
    check!(memory::try_array::<(), 9>(()).unwrap().len() == 9);
    {
        let block = memory::try_array::<u16, 4096>(0xabcd).ok_or(line!())?;
        check!(block[0] == 0xabcd && block[4095] == 0xabcd);
    }
    check!(before.live == 0 && before.capacity > 32768);
    check!(before.stack_budget_remaining > 1024 && before.stack_budget_remaining < 4096 && before.stack_used > 0);
    let mut blocks: [Vec<u8>; 20] = core::array::from_fn(|_| Vec::new());
    let mut count = 0;
    for block in &mut blocks {
        if block.try_reserve_exact(4096).is_err() { break; }
        block.resize(4096, count);
        count += 1;
    }
    check!(count >= 8 && count < 20);
    for i in 0..count as usize {
        check!(blocks[i][4095] == i as u8);
    }
    let full = memory::stats();
    check!(full.failures > before.failures && full.live == count as usize * 4096);
    drop(blocks);
    check!(memory::stats().live == 0);
    let mut reused = Vec::<u8>::new();
    reused.try_reserve_exact(8192).map_err(|_| line!())?;
    check!(memory::stats().peak >= full.live);
    Ok(())
}

fn storage() -> Result<(), u32> {
    use ferrisce::appvar::{self, Error};
    check!(appvar::len("9BAD") == Err(Error::Name));
    check!(appvar::len("TOOLONG99") == Err(Error::Name));
    let name = "FCE8DATA";
    // The test runner uses a disposable ROM. Never overwrite an existing save.
    check!(appvar::len(name) == Err(Error::Open));
    let data: Vec<u8> = (0..513u16).map(|i| i as u8).collect();
    check!(appvar::replace(name, &data).is_ok());
    check!(appvar::len(name) == Ok(513));
    let mut tiny = [55; 8];
    check!(appvar::read(name, &mut tiny) == Err(Error::BufferTooSmall));
    check!(tiny == [55; 8]);
    let mut copy = alloc::vec![0; 513];
    check!(appvar::read(name, &mut copy) == Ok(513) && copy == data);
    check!(appvar::replace(name, b"save").is_ok());
    check!(appvar::read(name, &mut copy) == Ok(4) && &copy[..4] == b"save");
    Ok(())
}

fn run() -> u8 {
    let s = memory::stats();
    ferrisce::println!("heap {} stack {} of {} limit {:x}", s.capacity, s.stack_used, s.stack_capacity, ferrisce::stack::limit());
    let result = ferrisce::testing::run(TESTS, &[]);
    let end = memory::stats();
    ferrisce::println!("live {} peak {} failures {}", end.live, end.peak, end.failures);
    result | (end.live != 0) as u8
}

fn journal() -> Result<(), u32> {
    use ferrisce::{appvar, save::{Journal, SaveError}};
    let save = Journal { names: ["FCE9TSTA", "FCE9TSTB"], tag: *b"TS", version: 1 };
    check!(save.load() == Ok(None));
    check!(save.store(*b"abcdefgh").is_ok());
    check!(save.store(*b"ijklmnop").is_ok());
    check!(save.load() == Ok(Some(*b"ijklmnop")));
    let mut bad = [0u8; 16];
    check!(appvar::read("FCE9TSTB", &mut bad) == Ok(16));
    bad[9] ^= 1;
    check!(appvar::replace("FCE9TSTB", &bad).is_ok());
    check!(save.load() == Ok(Some(*b"abcdefgh")));
    check!(save.store(*b"repaired").is_ok());
    check!(save.load() == Ok(Some(*b"repaired")));
    let other = Journal { version: 2, ..save };
    check!(other.store([0; 8]) == Err(SaveError::Foreign));
    check!(save.load() == Ok(Some(*b"repaired")));
    Ok(())
}

fn frames() -> Result<(), u32> {
    use ferrisce::{gfx::{Sprite, Gfx}, time};
    check!(time::FrameClock::new(0).is_none());
    let start = time::ticks();
    let mut clock = time::FrameClock::new(60).unwrap();
    for _ in 0..6 { clock.wait(); }
    let delta = time::elapsed(start);
    check!(delta >= 3276 && delta < 5000);
    let mut g = Gfx::begin();
    check!(Sprite::new(&[2,2,1]).is_none());
    let s = Sprite::new(&[2,2,1,2,3,4]).unwrap();
    check!(!g.scaled(s,319,239,2));
    check!(!g.tiles(&[s], &[0,1], 2, 0,0,1));
    check!(!g.tiles(&[s], &[0,0], 2, 318,0,1));
    check!(g.tiles(&[s], &[0,0], 2, 316,238,1));
    g.sprite(s,-1,-1,false);
    g.sprite(s,319,239,true);
    static FONT: [u8; 2048] = [0x55; 2048];
    g.font_text(&FONT,10,10,b"A");
    g.text(20,10,b"B");
    Ok(())
}

fn crash_safety() -> Result<(), u32> {
    use ferrisce::appvar::{self, Error};
    extern "C" {
        fn ti_Open(name: *const u8, mode: *const u8) -> u8;
        fn ti_Write(src: *const u8, size: usize, count: usize, handle: u8) -> usize;
        fn ti_Close(handle: u8) -> isize;
        fn ti_Delete(name: *const u8) -> isize;
    }
    // Write a raw variable, as an interrupted replace would leave it.
    fn raw(name: &[u8], data: &[u8]) -> bool {
        unsafe {
            let h = ti_Open(name.as_ptr(), b"w\0".as_ptr());
            h != 0 && ti_Write(data.as_ptr(), 1, data.len(), h) == data.len() && ti_Close(h) != 0
        }
    }
    let mut buf = [0u8; 8];
    check!(appvar::replace("FCE9SAFE", b"old").is_ok());
    // Died after writing the shadow, before deleting the old copy: the old
    // contents stay current and the stale shadow is discarded.
    check!(raw(b"fCE9SAFE\0", b"partial"));
    check!(appvar::read("FCE9SAFE", &mut buf) == Ok(3) && &buf[..3] == b"old");
    check!(appvar::len("fCE9SAFE") == Err(Error::Name));
    check!(unsafe { ti_Open(b"fCE9SAFE\0".as_ptr(), b"r\0".as_ptr()) } == 0);
    // Died after deleting the old copy, before the rename: the complete
    // shadow becomes the variable on the next access.
    check!(raw(b"fCE9SAFE\0", b"new"));
    check!(unsafe { ti_Delete(b"FCE9SAFE\0".as_ptr()) } != 0);
    check!(appvar::len("FCE9SAFE") == Ok(3));
    check!(appvar::read("FCE9SAFE", &mut buf) == Ok(3) && &buf[..3] == b"new");
    // Archive round trip. Replacing an archived variable leaves the new
    // contents in RAM.
    check!(appvar::is_archived("FCE9SAFE") == Ok(false));
    check!(appvar::set_archived("FCE9SAFE", true).is_ok() && appvar::is_archived("FCE9SAFE") == Ok(true));
    check!(appvar::read("FCE9SAFE", &mut buf) == Ok(3) && &buf[..3] == b"new");
    check!(appvar::replace("FCE9SAFE", b"newer").is_ok() && appvar::is_archived("FCE9SAFE") == Ok(false));
    check!(appvar::read("FCE9SAFE", &mut buf) == Ok(5) && &buf[..5] == b"newer");
    check!(appvar::set_archived("FCE9SAFE", true).is_ok() && appvar::set_archived("FCE9SAFE", false).is_ok());
    check!(appvar::delete("FCE9SAFE").is_ok() && appvar::len("FCE9SAFE") == Err(Error::Open));
    check!(appvar::delete("FCE9SAFE").is_ok() && appvar::set_archived("FCE9SAFE", true) == Err(Error::Open));
    Ok(())
}

#[inline(never)]
fn deep(n: usize) -> u8 {
    let mut frame = [0u8; 1200];
    frame[n] = bb(n as u8);
    bb(&mut frame)[1199 - n]
}

fn stack_depth() -> Result<(), u32> {
    use ferrisce::stack;
    let cap = stack::capacity();
    check!(cap > 3000 && cap < 8192 && stack::limit() < stack::top());
    let before = stack::high_water();
    check!(before.is_some());
    let _ = deep(bb(3));
    let after = stack::high_water().unwrap_or(0);
    check!(after >= stack::used() + 1200 && after >= before.unwrap_or(0));
    let s = memory::stats();
    check!(s.stack_peak == Some(after) && s.stack_budget_remaining == cap - after);
    Ok(())
}
