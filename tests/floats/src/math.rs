//! ferrisce::math on CEdev's libc. Host libm may differ in the last bits,
//! so these compare with tolerances instead of differential values.
use core::hint::black_box as bb;
use ferrisce::check;
use ferrisce::math::Float;
use ferrisce::testing::Test;

pub const TESTS: &[Test] = ferrisce::tests![math_f32, math_f64, math_identities, math_ieee32, math_ieee64, math_reduction, math_rounding];

fn near32(a: f32, b: f32, rel: f32) -> bool {
    let d = a - b;
    let scale = 1.0 + if b < 0.0 { -b } else { b };
    (if d < 0.0 { -d } else { d }) <= rel * scale
}

fn near64(a: f64, b: f64, rel: f64) -> bool {
    let d = a - b;
    let scale = 1.0 + if b < 0.0 { -b } else { b };
    (if d < 0.0 { -d } else { d }) <= rel * scale
}

fn math_f32() -> Result<(), u32> {
    let x = bb(0.75f32);
    check!(near32(Float::sqrt(bb(2.0f32)), 1.414_213_6, 2e-7));
    check!(near32(Float::sin(x), 0.681_638_8, 2e-6));
    check!(near32(Float::cos(x), 0.731_688_9, 2e-6));
    check!(near32(Float::tan(x), 0.931_596_5, 4e-6));
    check!(near32(Float::asin(bb(0.5f32)), 0.523_598_8, 2e-6));
    check!(near32(Float::acos(bb(0.5f32)), 1.047_197_6, 2e-6));
    check!(near32(Float::atan2(bb(-1.0f32), bb(-1.0)), -2.356_194_5, 2e-6));
    check!(near32(Float::exp(x), 2.117_000_1, 2e-6));
    check!(near32(Float::ln(bb(10.0f32)), 2.302_585_1, 2e-6));
    check!(near32(Float::log10(bb(2.0f32)), 0.301_03, 2e-6));
    check!(near32(Float::powf(bb(2.0f32), bb(10.5)), 1448.154_7, 4e-6));
    check!(near32(Float::hypot(bb(3.0f32), bb(4.0)), 5.0, 1e-7));
    check!(Float::floor(bb(-1.5f32)) == -2.0 && Float::ceil(bb(-1.5f32)) == -1.0);
    check!(Float::round(bb(2.5f32)) == 3.0 && Float::trunc(bb(-2.7f32)) == -2.0);
    check!(Float::fmod(bb(7.5f32), bb(2.0)) == 1.5 && Float::abs(bb(-3.0f32)) == 3.0);
    check!(Float::sqrt(bb(-1.0f32)).is_nan());
    Ok(())
}

fn math_f64() -> Result<(), u32> {
    let x = bb(0.75f64);
    check!(near64(Float::sqrt(bb(2.0f64)), 1.414_213_562_373_095, 1e-15));
    check!(near64(Float::sin(x), 0.681_638_760_023_334_2, 1e-14));
    check!(near64(Float::cos(x), 0.731_688_868_873_820_9, 1e-14));
    check!(near64(Float::atan2(bb(1.0f64), bb(-1.0)), 2.356_194_490_192_345, 1e-14));
    check!(near64(Float::exp(x), 2.117_000_016_612_675, 1e-14));
    check!(near64(Float::ln(bb(10.0f64)), 2.302_585_092_994_046, 1e-14));
    check!(near64(Float::powf(bb(2.0f64), bb(0.5)), 1.414_213_562_373_095, 1e-14));
    check!(Float::floor(bb(-0.5f64)) == -1.0 && Float::round(bb(-0.5f64)) == -1.0);
    check!(Float::powi(bb(1.5f64), 3) == 3.375 && Float::powi(bb(2.0f64), -2) == 0.25);
    Ok(())
}

fn math_identities() -> Result<(), u32> {
    let mut angle = bb(-3.0f32);
    while angle < 3.0 {
        let (s, c) = Float::sin_cos(angle);
        check!(near32(s * s + c * c, 1.0, 1e-6));
        check!(near32(Float::atan2(s, c), angle, 2e-6));
        angle += 0.37;
    }
    let mut v = bb(0.125f32);
    while v < 50.0 {
        check!(near32(Float::exp(Float::ln(v)), v, 4e-6));
        check!(near32(Float::sqrt(v) * Float::sqrt(v), v, 4e-7));
        v *= 1.9;
    }
    Ok(())
}

fn math_ieee32() -> Result<(), u32> {
    let (nan, inf) = (bb(f32::NAN), bb(f32::INFINITY));
    check!(Float::sqrt(bb(-1.0f32)).is_nan() && Float::sqrt(inf) == inf);
    check!(Float::sqrt(bb(-0.0f32)).to_bits() == (-0.0f32).to_bits());
    check!(Float::ln(bb(0.0f32)) == -inf && Float::ln(bb(-1.0f32)).is_nan() && Float::ln(inf) == inf);
    check!(Float::exp(bb(100.0f32)) == inf && Float::exp(-inf) == 0.0 && Float::exp(bb(-200.0f32)) == 0.0);
    check!(Float::sin(nan).is_nan() && Float::cos(inf).is_nan() && Float::tan(-inf).is_nan());
    check!(Float::asin(bb(2.0f32)).is_nan() && Float::acos(bb(-1.5f32)).is_nan());
    check!(near32(Float::atan(inf), core::f32::consts::FRAC_PI_2, 1e-7));
    check!(Float::atan2(bb(0.0f32), bb(-0.0)) == core::f32::consts::PI);
    check!(Float::atan2(bb(-0.0f32), bb(1.0)).to_bits() == (-0.0f32).to_bits());
    check!(near32(Float::atan2(-inf, -inf), -3.0 * core::f32::consts::FRAC_PI_4, 1e-7));
    check!(Float::powf(nan, bb(0.0f32)) == 1.0 && Float::powf(bb(1.0f32), nan) == 1.0);
    check!(Float::powf(bb(-8.0f32), bb(1.0 / 3.0)).is_nan() && Float::powf(bb(-2.0f32), bb(3.0)) == -8.0);
    check!(Float::powf(bb(0.0f32), bb(-1.0)) == inf && Float::powf(bb(-0.0f32), bb(-3.0)) == -inf);
    check!(Float::powf(bb(10.0f32), bb(40.0)) == inf && Float::powf(bb(0.5f32), inf) == 0.0);
    check!(Float::fmod(bb(1.0f32), bb(0.0)).is_nan() && Float::fmod(bb(3.0f32), inf) == 3.0);
    check!(Float::hypot(bb(3.0e38f32), bb(3.0e38)) == inf && near32(Float::hypot(bb(3.0e37f32), bb(4.0e37)), 5.0e37, 1e-6));
    check!(Float::hypot(nan, inf) == inf);
    // CEdev flushes subnormals; the wrappers rescale them.
    let tiny = bb(1.0e-40f32);
    check!(near32(Float::sqrt(tiny), 9.999_973e-21, 2e-6));
    check!(near32(Float::ln(tiny), -92.103_409, 2e-6));
    check!(near32(Float::log10(tiny), -40.0, 2e-6));
    check!(near32(Float::exp(bb(-100.0f32)), 3.720_076e-44, 0.05));
    check!(near32(Float::exp(bb(88.0f32)), 1.651_636_3e38, 4e-5));
    Ok(())
}

fn math_ieee64() -> Result<(), u32> {
    let inf = bb(f64::INFINITY);
    check!(Float::ln(bb(-1.0f64)).is_nan() && Float::asin(bb(2.0f64)).is_nan());
    check!(Float::exp(bb(1000.0f64)) == inf && Float::sqrt(bb(-4.0f64)).is_nan());
    check!(Float::powf(bb(-2.0f64), bb(0.5)).is_nan() && Float::powf(bb(-2.0f64), bb(-3.0)) == -0.125);
    check!(near64(Float::sqrt(bb(1.0e-310f64)), 1.0e-155, 1e-12));
    check!(near64(Float::ln(bb(1.0e-310f64)), -713.801_378_828_154_2, 1e-12));
    Ok(())
}

fn math_reduction() -> Result<(), u32> {
    // Reference values from the host in f64.
    let cases: [(f32, f64, f64); 5] = [
        (3.141_592_7, -8.742_278e-8, -0.999_999_999_999_996_2),
        (-9.4, -0.024_775_806_805_987_71, -0.999_693_032_584_059),
        (1000.0, 0.826_879_540_532_002_6, 0.562_379_076_290_703_2),
        (9751.5, -0.003_596_734_963_305_3, 0.999_993_531_727_882_6),
        (1.0e6, -0.349_993_502_171_292_94, 0.936_752_127_533_144_7),
    ];
    for (x, s, c) in cases {
        let x = bb(x);
        check!((Float::sin(x) as f64 - s).abs() < 2e-7 && (Float::cos(x) as f64 - c).abs() < 2e-7);
    }
    let x = bb(1.0e6f64);
    check!(near64(Float::sin(x), -0.349_993_502_171_292_94, 1e-13));
    check!(near32(Float::tan(bb(4.0f32)), 1.157_821_3, 4e-6));
    Ok(())
}

fn math_rounding() -> Result<(), u32> {
    let cases: [(f32, f32, f32, f32, f32); 7] = [
        // x, floor, ceil, round, trunc
        (-2.5, -3.0, -2.0, -3.0, -2.0),
        (2.5, 2.0, 3.0, 3.0, 2.0),
        (0.499_999_97, 0.0, 1.0, 0.0, 0.0),
        (-0.3, -1.0, -0.0, -0.0, -0.0),
        (8_388_607.5, 8_388_607.0, 8_388_608.0, 8_388_608.0, 8_388_607.0),
        (1.0e10, 1.0e10, 1.0e10, 1.0e10, 1.0e10),
        (-1.0e-30, -1.0, -0.0, -0.0, -0.0),
    ];
    for (x, f, c, r, t) in cases {
        let x = bb(x);
        check!(Float::floor(x).to_bits() == f.to_bits() && Float::ceil(x).to_bits() == c.to_bits());
        check!(Float::round(x).to_bits() == r.to_bits() && Float::trunc(x).to_bits() == t.to_bits());
    }
    check!(Float::floor(bb(f32::NEG_INFINITY)) == f32::NEG_INFINITY && Float::round(bb(f32::NAN)).is_nan());
    check!(Float::floor(bb(-2.000_000_000_1f64)) == -3.0 && Float::trunc(bb(4.5e15f64)) == 4.5e15);
    Ok(())
}
