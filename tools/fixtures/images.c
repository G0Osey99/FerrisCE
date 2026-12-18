// Matched CEdev versions of examples/route and examples/contrast.
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <ti/getcsc.h>
#include <ti/screen.h>
#include <ti/ui.h>
#include <sys/lcd.h>

#ifdef ROUTE
enum { W = 48, H = 32, N = W * H, SCALE = 6 };
#else
enum { W = 96, H = 64, N = W * H, SCALE = 3 };
#endif

__attribute__((noinline)) uint16_t workload(uint8_t *image) {
#ifdef ROUTE
    memset(image, 255, W);
    memset(image + N - W, 255, W);
    for (size_t y = 1; y < H-1; ++y) {
        uint8_t *row = image + y*W;
        row[0] = row[W-1] = 255;
        size_t gap = 28;
        for (size_t x = 6; x < W-1; x += 6) {
            if (y != gap) row[x] = 255;
            gap = 31 - gap;
        }
    }
    size_t *queue = calloc(N, sizeof *queue);
    if (!queue) return 0;
    size_t head = 0, tail = 0;
    queue[tail++] = W + 1;
    image[W + 1] = 1;
    while (head < tail) {
        size_t i = queue[head++];
        static const uint8_t offsets[] = {0, W-1, W+1, 2*W};
        uint8_t next = image[i] + 1;
        for (size_t k = 0; k < 4; ++k) {
            size_t j = i - W + offsets[k];
            if (!image[j]) {
                image[j] = next;
                queue[tail++] = j;
            }
        }
    }
    free(queue);
#else
    uint16_t *hist = calloc(256, sizeof *hist);
    if (!hist) return 0;
    for (size_t y = 0; y < H; ++y) {
        uint8_t value = y * 13, step = y + 7;
        for (size_t x = 0; x < W; ++x) {
            uint8_t v = 48 + (value & 63);
            value += step;
            image[y * W + x] = v;
            ++hist[v];
        }
    }
    size_t total = 0;
    for (size_t i = 0; i < 256; ++i) {
        total += hist[i];
        hist[i] = total * 255 / N;
    }
    for (size_t i = 0; i < N; ++i) image[i] = hist[image[i]];
    free(hist);
#endif
    uint16_t hash = 0;
    for (size_t i = 0; i < N; ++i) hash = hash * 33 + image[i];
    return hash;
}

__attribute__((noinline)) uint8_t ferrisce_exit(uint8_t status) {
    volatile uint8_t observed = status;
    return observed;
}

int main(void) {
    uint8_t *image = calloc(N, 1);
    if (!image) return ferrisce_exit(2);
    uint16_t digest = workload(image);
    os_ClrLCD();
    os_HomeUp();
    os_DrawStatusBar();
    uint16_t *fb = lcd_Ram;
    for (size_t y = 0; y < H; ++y) {
        for (size_t x = 0; x < W; ++x) {
            uint8_t v = image[y * W + x];
            uint16_t color = (v >> 3) << 11 | (v >> 2) << 5 | (v >> 3);
            for (size_t dy = 0; dy < SCALE; ++dy)
                for (size_t dx = 0; dx < SCALE; ++dx)
                    fb[(32 + y*SCALE + dy) * 320 + 16 + x*SCALE + dx] = color;
        }
    }
    while (!os_GetCSC()) {}
#ifdef ROUTE
    uint8_t bad = digest != 64416 || image[N-W-2] != 225;
#else
    uint8_t bad = digest != 17248;
#endif
    free(image);
    return ferrisce_exit(bad);
}
