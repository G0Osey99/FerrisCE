//! Direct keypad scanning through CEdev's keypadc library.
extern "C" {
    fn kb_Scan();
    fn kb_Reset();
}

const DATA: *const u16 = 0xF5_0010 as *const u16;

/// One key in the 7x8 matrix: its group (row) and bit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Key {
    pub group: u8,
    pub mask: u8,
}

impl Key {
    pub const fn new(group: u8, mask: u8) -> Self {
        Key { group, mask }
    }
}

pub const SECOND: Key = Key::new(1, 1 << 5);
pub const MODE: Key = Key::new(1, 1 << 6);
pub const DEL: Key = Key::new(1, 1 << 7);
pub const ALPHA: Key = Key::new(2, 1 << 7);
pub const ENTER: Key = Key::new(6, 1 << 0);
pub const ADD: Key = Key::new(6, 1 << 1);
pub const SUB: Key = Key::new(6, 1 << 2);
pub const CLEAR: Key = Key::new(6, 1 << 6);
pub const DOWN: Key = Key::new(7, 1 << 0);
pub const LEFT: Key = Key::new(7, 1 << 1);
pub const RIGHT: Key = Key::new(7, 1 << 2);
pub const UP: Key = Key::new(7, 1 << 3);

/// A snapshot of every key group.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct State([u8; 8]);

impl State {
    pub fn is_down(&self, key: Key) -> bool {
        self.0[key.group as usize & 7] & key.mask != 0
    }
    pub fn any(&self) -> bool {
        self.0[1..].iter().any(|&g| g != 0)
    }
    pub fn group(&self, group: u8) -> u8 {
        self.0[group as usize & 7]
    }
}

/// Scan the whole matrix once and return the held keys.
pub fn scan() -> State {
    let mut state = State::default();
    crate::rt::on_fatal(crate::rt::KEYPAD, Some(kb_Reset));
    unsafe {
        kb_Scan();
        for g in 1..8 {
            state.0[g] = DATA.add(g).read_volatile() as u8;
        }
    }
    state
}

/// Restore the keypad mode TI-OS expects. Call before returning to the OS
/// if the program changed the scan mode.
pub fn reset() {
    unsafe { kb_Reset() }
}
