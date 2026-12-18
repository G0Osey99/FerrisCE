//! PULSE. Switch off every light. A pulse flips its cell and orthogonal neighbors.
#![no_std]
#![no_main]
mod art;
use art::*;
use ferrisce::{gfx::{Gfx, Sprite}, keypad as k, save::Journal, time::FrameClock};

ferrisce::entry!(run);
const SAVE: Journal = Journal { names: ["F9PULSEA", "F9PULSEB"], tag: *b"PL", version: 1 };
const LEVELS: [&[u8]; 3] = [&[6, 12, 18], &[0, 4, 12, 20, 24], &[1, 5, 9, 12, 17, 21, 23]];

struct Game {
    grid: [u8; 25],
    cursor: u8,
    level: u8,
    moves: u8,
    best: [u8; 8],
    won: bool,
}

impl Game {
    fn pulse(&mut self, cell: u8) {
        let i = cell as usize;
        self.grid[i] ^= 1;
        if cell >= 5 { self.grid[i-5] ^= 1; }
        if cell < 20 { self.grid[i+5] ^= 1; }
        if cell % 5 != 0 { self.grid[i-1] ^= 1; }
        if cell % 5 != 4 { self.grid[i+1] ^= 1; }
    }

    fn reset(&mut self) {
        self.grid = [0; 25];
        self.cursor = 6;
        self.moves = 0;
        self.won = false;
        for &i in LEVELS[self.level as usize] { self.pulse(i); }
    }

    fn update(&mut self, key: u8) {
        match key {
            32 => self.reset(),
            16 if self.won => {
                self.level = (self.level + 1) % 3;
                self.reset();
            }
            _ if self.won => (),
            16 => {
                self.pulse(self.cursor);
                self.moves = self.moves.saturating_add(1);
                self.won = self.grid.iter().all(|&b| b == 0);
                if self.won {
                    let best = &mut self.best[self.level as usize];
                    if *best == 0 || self.moves < *best { *best = self.moves; }
                }
            }
            1 if self.cursor < 20 => self.cursor += 5,
            2 if self.cursor % 5 != 0 => self.cursor -= 1,
            4 if self.cursor % 5 != 4 => self.cursor += 1,
            8 if self.cursor >= 5 => self.cursor -= 5,
            _ => (),
        }
    }
}

fn counter(g: &mut Gfx, y: isize, label: &core::ffi::CStr, v: u8) {
    g.set_text_colors(4, 0, 0);
    g.label(211, y, label);
    g.set_text_colors(9, 0, 0);
    g.text(275, y as i32, &[48+v/100, 48+v/10%10, 48+v%10]);
}

#[inline(never)]
#[no_mangle]
fn draw_board(g: &mut Gfx, game: &Game) {
    g.fill_screen(0);
    let atlas = [Sprite::new(&OFF).unwrap(), Sprite::new(&ON).unwrap()];
    g.tiles(&atlas, &game.grid, 5, 12, 30, 3);
    if !game.won {
        let pos = game.cursor as usize;
        g.scaled(Sprite::new(&CURSOR).unwrap(), 12+36*(pos%5), 30+36*(pos/5), 3);
    }
    g.set_text_colors(8, 0, 0);
    g.set_text_scale(2, 2);
    g.label(211, 32, c"PULSE");
    g.set_text_scale(1, 1);
    g.label(211, 56, if game.won { c"ALL DARK!" } else { c"LIGHTS OUT" });
    g.set_color(3);
    g.fill_rect(211, 74, 93, 1);
    counter(g, 89, c"LEVEL", game.level + 1);
    counter(g, 107, c"MOVES", game.moves);
    counter(g, 125, c"BEST", game.best[game.level as usize]);
    g.set_text_colors(5, 0, 0);
    g.label(211, 162, if game.won { c"2ND  NEXT" } else { c"2ND  FLIP" });
    g.set_text_colors(9, 0, 0);
    g.label(211, 180, c"CLR  RESET");
    g.label(211, 198, c"ENT  EXIT");
    g.swap();
}

fn run() -> u8 {
    let saved = SAVE.load();
    let initial = saved.as_ref().ok().and_then(|s| *s).unwrap_or_default();
    let mut game = Game { grid: [0;25], cursor: 6, level: 0, moves: 0, best: initial, won: false };
    game.reset();
    let mut g = Gfx::begin();
    g.set_palette(&PALETTE, 0);
    g.transparent_color(0);
    g.draw_to_buffer();
    let mut timer = FrameClock::new(64).unwrap();
    let mut previous = 255;
    let mut dirty = true;
    loop {
        if dirty {
            g.wait();
            draw_board(&mut g, &game);
            dirty = false;
        }
        timer.wait();
        let keys = k::scan();
        let now = (keys.group(7) & 15) | ((keys.group(1) & 32) >> 1)
            | ((keys.group(6) & 64) >> 1) | ((keys.group(6) & 1) << 6);
        let pressed = now & !previous;
        previous = now;
        if pressed & 64 != 0 { break; }
        if pressed != 0 {
            game.update(pressed);
            dirty = true;
        }
    }
    k::reset();
    drop(g);
    if game.best != initial && (saved.is_err() || SAVE.store(game.best).is_err()) { return 1; }
    0
}
