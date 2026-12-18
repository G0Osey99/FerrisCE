// Software rasterizer on a 160 by 120 8 bpp buffer: Bresenham lines, filled circles and triangles.
// Matched C version of src/main.rs. EXPECTED comes from the build.
#define EXPECTED 4076279790u
#include "../common.h"

#define W 160
#define H 120
static uint8_t frame[W * H];

static int32_t iabs(int32_t v) { return v < 0 ? -v : v; }

static void span(uint8_t *f, int32_t y, int32_t x0, int32_t x1, uint8_t c) {
    if (y < 0 || y >= H) return;
    int32_t a = x0 < 0 ? 0 : x0, b = x1 > W - 1 ? W - 1 : x1;
    if (a > b) return;
    memset(f + y * W + a, c, (size_t)(b - a + 1));
}

static void line(uint8_t *f, int32_t x0, int32_t y0, int32_t x1, int32_t y1, uint8_t c) {
    int32_t dx = iabs(x1 - x0), dy = -iabs(y1 - y0);
    int32_t sx = x0 < x1 ? 1 : -1, sy = y0 < y1 ? 1 : -1;
    int32_t err = dx + dy;
    for (;;) {
        if (x0 >= 0 && x0 < W && y0 >= 0 && y0 < H) f[y0 * W + x0] = c;
        if (x0 == x1 && y0 == y1) break;
        int32_t e2 = 2 * err;
        if (e2 >= dy) { err += dy; x0 += sx; }
        if (e2 <= dx) { err += dx; y0 += sy; }
    }
}

static void circle(uint8_t *f, int32_t cx, int32_t cy, int32_t r, uint8_t c) {
    int32_t x = r, y = 0, d = 1 - r;
    while (x >= y) {
        span(f, cy + y, cx - x, cx + x, c);
        span(f, cy - y, cx - x, cx + x, c);
        span(f, cy + x, cx - y, cx + y, c);
        span(f, cy - x, cx - y, cx + y, c);
        ++y;
        if (d < 0) d += 2 * y + 1; else { --x; d += 2 * (y - x) + 1; }
    }
}

static void triangle(uint8_t *f, int32_t p[3][2], uint8_t c) {
    // Stable insertion sort by y, as sort_unstable_by_key on three items.
    for (int i = 1; i < 3; ++i)
        for (int j = i; j > 0 && p[j - 1][1] > p[j][1]; --j) {
            int32_t tx = p[j][0], ty = p[j][1];
            p[j][0] = p[j - 1][0]; p[j][1] = p[j - 1][1];
            p[j - 1][0] = tx; p[j - 1][1] = ty;
        }
    int32_t x0 = p[0][0], y0 = p[0][1], x1 = p[1][0], y1 = p[1][1], x2 = p[2][0], y2 = p[2][1];
    if (y2 == y0) return;
    for (int32_t y = y0; y <= y2; ++y) {
        int32_t xa = x0 + (x2 - x0) * (y - y0) / (y2 - y0);
        int32_t xb = y < y1 ? x0 + (x1 - x0) * (y - y0) / (y1 - y0)
                   : y2 == y1 ? x1 : x1 + (x2 - x1) * (y - y1) / (y2 - y1);
        span(f, y, xa < xb ? xa : xb, xa > xb ? xa : xb, c);
    }
}

static uint32_t seed = 5;
static int32_t coord(uint32_t range) { return (int32_t)(lcg(&seed) % range) - 10; }

__attribute__((noinline)) uint32_t workload(void) {
    memset(frame, 0, sizeof frame);
    seed = 5;
    for (int i = 0; i < 48; ++i) {
        int32_t a = coord(180), b = coord(140), c = coord(180), d = coord(140);
        line(frame, a, b, c, d, (uint8_t)((i & 15) + 1));
    }
    for (int i = 0; i < 16; ++i) {
        int32_t x = coord(180), y = coord(140), r = coord(20) + 13;
        circle(frame, x, y, r, (uint8_t)((i & 7) + 20));
    }
    for (int i = 0; i < 12; ++i) {
        int32_t p[3][2];
        for (int k = 0; k < 3; ++k) { p[k][0] = coord(180); p[k][1] = coord(140); }
        triangle(frame, p, (uint8_t)(i + 40));
    }
    uint32_t h = 0;
    for (size_t i = 0; i < W * H; ++i) h = h * 31 + frame[i];
    return h;
}
