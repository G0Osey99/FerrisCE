// Q8.8 Mandelbrot (32 by 24, 16 iterations) and table-based rotation of 64 points by 32 angles.
// Matched C version of src/main.rs. EXPECTED comes from the build.
#define EXPECTED 415154034u
#include "../common.h"

// Matches ferrisce::fx::Fx8: Q8.8 in int16_t, products in int32_t.
typedef int16_t fx8;
static fx8 mul(fx8 a, fx8 b) { return (fx8)(((int32_t)a * b) >> 8); }

static const uint16_t quarter_sine[65] = {
    0, 804, 1608, 2411, 3212, 4011, 4808, 5602, 6393, 7180, 7962, 8740, 9512,
    10279, 11039, 11793, 12540, 13279, 14010, 14733, 15447, 16151, 16846, 17531, 18205, 18868,
    19520, 20160, 20788, 21403, 22006, 22595, 23170, 23732, 24279, 24812, 25330, 25833, 26320,
    26791, 27246, 27684, 28106, 28511, 28899, 29269, 29622, 29957, 30274, 30572, 30853, 31114,
    31357, 31581, 31786, 31972, 32138, 32286, 32413, 32522, 32610, 32679, 32729, 32758, 32768,
};

static int32_t sine_q16(uint16_t turns) {
    uint16_t quadrant = turns >> 14;
    uint16_t within = turns & 0x3fff;
    if (quadrant & 1) within = 0x4000 - within;
    size_t i = within >> 8;
    int32_t step = within & 0xff;
    int32_t a = quarter_sine[i];
    int32_t value = i == 64 ? a : a + (((quarter_sine[i + 1] - a) * step) >> 8);
    int32_t q16 = value << 1;
    return quadrant & 2 ? -q16 : q16;
}

static fx8 fx_sin(uint16_t t) { return (fx8)(sine_q16(t) >> 8); }
static fx8 fx_cos(uint16_t t) { return fx_sin((uint16_t)(t + 0x4000)); }

__attribute__((noinline)) uint32_t workload(void) {
    uint32_t sum = 0;
    for (int16_t py = 0; py < 24; ++py) {
        fx8 cy = (fx8)(-256 + py * 22);
        for (int16_t px = 0; px < 32; ++px) {
            fx8 cx = (fx8)(-512 + px * 24);
            fx8 zx = 0, zy = 0;
            uint32_t n = 0;
            while (n < 16) {
                fx8 x2 = mul(zx, zx), y2 = mul(zy, zy);
                if ((fx8)(x2 + y2) > 4 * 256) break;
                zy = (fx8)(mul(zx, zy) * 2 + cy);
                zx = (fx8)(x2 - y2 + cx);
                ++n;
            }
            sum = sum * 7 + n;
        }
    }
    uint32_t seed = 9;
    static fx8 xs[64], ys[64];
    for (size_t i = 0; i < 64; ++i) {
        xs[i] = (fx8)((int16_t)(lcg(&seed) & 2047) - 1024);
        ys[i] = (fx8)((int16_t)(lcg(&seed) & 2047) - 1024);
    }
    for (uint16_t k = 0; k < 32; ++k) {
        fx8 s = fx_sin((uint16_t)(k * 2048 + 77)), c = fx_cos((uint16_t)(k * 2048 + 77));
        fx8 ax = 0, ay = 0;
        for (size_t i = 0; i < 64; ++i) {
            ax = (fx8)(ax + (fx8)(mul(xs[i], c) - mul(ys[i], s)));
            ay = (fx8)(ay + (fx8)(mul(xs[i], s) + mul(ys[i], c)));
        }
        sum = (sum * 31) ^ ((uint32_t)(uint16_t)ax << 8) ^ (uint16_t)ay;
    }
    return sum;
}
