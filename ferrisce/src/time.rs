//! CEdev's 32,768 Hz system clock. No hardware timer is reconfigured.
pub const HZ: u32 = 32768;

extern "C" {
    fn clock() -> u32;
    fn ticksleep(ticks: u32);
}

pub fn ticks() -> u32 { unsafe { clock() } }

pub fn elapsed(start: u32) -> u32 { ticks().wrapping_sub(start) }

/// Pace a loop from its previous deadline. A missed frame resets the
/// deadline instead of trying to replay all missed updates.
pub struct FrameClock {
    start: u32,
    period: u32,
    remainder: u16,
    carry: u16,
    fps: u16,
}

impl FrameClock {
    pub fn new(fps: u16) -> Option<Self> {
        if fps == 0 || fps as u32 > HZ { return None; }
        Some(Self {
            start: ticks(),
            period: HZ / fps as u32,
            remainder: (HZ % fps as u32) as u16,
            carry: 0,
            fps,
        })
    }

    /// Wait for the next frame and return whether the deadline was missed.
    pub fn wait(&mut self) -> bool {
        let mut delta = self.period;
        self.carry += self.remainder;
        if self.carry >= self.fps {
            self.carry -= self.fps;
            delta += 1;
        }
        let used = elapsed(self.start);
        if used > delta {
            self.start = ticks();
            return true;
        }
        if used < delta { unsafe { ticksleep(delta - used) }; }
        self.start = self.start.wrapping_add(delta);
        false
    }
}
