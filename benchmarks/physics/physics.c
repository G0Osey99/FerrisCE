// f32 particles: 24 bodies, gravity, wall bounces and pairwise collisions over 12 steps.
// Matched C version of src/main.rs. EXPECTED comes from the build.
#define EXPECTED 70903253u
#include "../common.h"

#include <math.h>
#define N 24
#define R 4.0f

struct body { float x, y, vx, vy; };

static float unit(uint32_t *seed) {
    return (float)(lcg(seed) & 1023) / 1024.0f;
}

__attribute__((noinline)) uint32_t workload(void) {
    uint32_t seed = 31;
    struct body b[N];
    for (size_t i = 0; i < N; ++i) {
        b[i].x = 10.0f + unit(&seed) * 140.0f;
        b[i].y = 10.0f + unit(&seed) * 100.0f;
        b[i].vx = unit(&seed) * 4.0f - 2.0f;
        b[i].vy = unit(&seed) * 4.0f - 2.0f;
    }
    for (int step = 0; step < 12; ++step) {
        for (size_t i = 0; i < N; ++i) {
            struct body *p = &b[i];
            p->vy = p->vy + 0.15f;
            p->x = p->x + p->vx;
            p->y = p->y + p->vy;
            if (p->x < R) { p->x = R; p->vx = -p->vx * 0.8f; }
            if (p->x > 160.0f - R) { p->x = 160.0f - R; p->vx = -p->vx * 0.8f; }
            if (p->y < R) { p->y = R; p->vy = -p->vy * 0.8f; }
            if (p->y > 120.0f - R) { p->y = 120.0f - R; p->vy = -p->vy * 0.8f; }
        }
        for (size_t i = 0; i < N; ++i) {
            for (size_t j = i + 1; j < N; ++j) {
                float dx = b[j].x - b[i].x;
                float dy = b[j].y - b[i].y;
                float d2 = dx * dx + dy * dy;
                if (d2 < 4.0f * R * R && d2 > 0.0001f) {
                    float d = sqrtf(d2);
                    float overlap = (2.0f * R - d) * 0.5f;
                    float nx = dx / d;
                    float ny = dy / d;
                    b[i].x = b[i].x - nx * overlap;
                    b[i].y = b[i].y - ny * overlap;
                    b[j].x = b[j].x + nx * overlap;
                    b[j].y = b[j].y + ny * overlap;
                    float p = (b[j].vx - b[i].vx) * nx + (b[j].vy - b[i].vy) * ny;
                    if (p < 0.0f) {
                        b[i].vx = b[i].vx + p * nx;
                        b[i].vy = b[i].vy + p * ny;
                        b[j].vx = b[j].vx - p * nx;
                        b[j].vy = b[j].vy - p * ny;
                    }
                }
            }
        }
    }
    uint32_t h = 0;
    for (size_t i = 0; i < N; ++i)
        h = (h * 31) ^ (uint32_t)(int32_t)(b[i].x * 64.0f) ^ ((uint32_t)(int32_t)(b[i].y * 64.0f) << 12);
    return h;
}
