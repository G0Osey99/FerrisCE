//! Fixed-point arithmetic, compared bit for bit with the host.
use core::hint::black_box as bb;
use ferrisce::check;
use ferrisce::fx::{Fx16, Fx8};
use ferrisce::testing::{Test, Value};

pub const TESTS: &[Test] = ferrisce::tests![fx_arithmetic, fx_trig];
pub const VALUES: &[Value] = ferrisce::values![fx_digest];

fn fx_arithmetic() -> Result<(), u32> {
    let a = Fx16::from_ratio(bb(3), 2);
    let b = Fx16::from_int(bb(-2));
    check!(a * b == Fx16::from_int(-3) && (b / a).to_bits() == -87381);
    check!(Fx16::from_int(bb(2)).sqrt().to_bits() == 92681);
    check!(Fx16::from_int(bb(30000)).sqrt().floor() == 173);
    check!(Fx16::from_bits(bb(-16384)).floor() == -1 && Fx16::from_bits(-16384).ceil() == 0);
    check!(Fx8::from_int(bb(9)).sqrt() == Fx8::from_int(3));
    check!(Fx8::MAX + Fx8::EPSILON == Fx8::MIN);
    check!(Fx16::ONE.checked_div(Fx16::ZERO).is_none());
    let mut s = ferrisce::fixed::FixedString::<16>::new();
    check!(core::fmt::Write::write_fmt(&mut s, format_args!("{}", a + b)).is_ok() && s == "-0.5000");
    Ok(())
}

fn fx_trig() -> Result<(), u32> {
    check!(Fx16::sin(bb(0x4000)) == Fx16::ONE && Fx16::cos(bb(0x8000)) == -Fx16::ONE);
    let mut t = bb(0u16);
    loop {
        let (s, c) = (Fx16::sin(t), Fx16::cos(t));
        let one = s * s + c * c;
        check!((one - Fx16::ONE).abs() < Fx16::from_bits(40));
        t = t.wrapping_add(1001);
        if t < 1001 { break; }
    }
    Ok(())
}

fn fx_digest() -> u64 {
    // A damped spring in Q16.16 and Q8.8, plus trig and roots.
    let (mut x, mut v) = (Fx16::from_int(10), Fx16::ZERO);
    let (k, damping, dt) = (Fx16::from_ratio(3, 2), Fx16::from_ratio(1, 20), Fx16::from_ratio(1, 30));
    let mut h = 0u64;
    for _ in 0..400 {
        let force = -(x * k) - v * damping;
        v += force * dt;
        x += v * dt;
        h = h.wrapping_mul(1_000_003) ^ x.to_bits() as u32 as u64;
    }
    let mut y = Fx8::from_ratio(-7, 3);
    for i in 0..200u16 {
        y = y * Fx8::from_ratio(31, 32) + Fx8::sin(i.wrapping_mul(977)) / Fx8::from_int(4);
        h = h.wrapping_mul(31) ^ (y.to_bits() as u16 as u64) ^ (Fx16::from_bits(i as i32 * 977).sqrt().to_bits() as u64) << 20;
    }
    h
}
