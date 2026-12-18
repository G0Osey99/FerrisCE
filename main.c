#include <stdint.h>
#include <ti/screen.h>
#include <ti/getcsc.h>

extern uint8_t ce_main(void);
extern void ce_wait(void);

void ce_clear(void) { os_ClrHome(); }
void ce_put(uint8_t byte) {
    char text[2] = {byte >= 32 && byte <= 126 ? byte : '?', 0};
    os_PutStrFull(text);
}
uint8_t ce_key(void) { return os_GetCSC(); }

__attribute__((noinline)) void ce_finish(uint8_t result) {
    os_PutStrFull(result == 0 ? " PASS" : " FAIL");
}

int main(void) {
    ce_finish(ce_main());
    ce_wait();
    return 0;
}

static uint8_t scratch[4096];
uint32_t ce_base(void) { return (uintptr_t)scratch; }
uint16_t ce_read(uint32_t address) {
    uint32_t i = address - ce_base();
    return i < sizeof scratch ? scratch[i] : 256;
}
uint8_t ce_write(uint32_t address, uint8_t byte) {
    uint32_t i = address - ce_base();
    if (i >= sizeof scratch) return 0;
    scratch[i] = byte;
    return 1;
}

#include <sys/lcd.h>
#include <keypadc.h>
#include <string.h>

uint8_t ce_fill(uint16_t offset, uint16_t len, uint8_t byte) {
    if ((uint24_t)offset + len > sizeof scratch) return 0;
    memset(scratch + offset, byte, len);
    return 1;
}
uint8_t ce_move(uint16_t dst, uint16_t src, uint16_t len) {
    if ((uint24_t)src + len > sizeof scratch || (uint24_t)dst + len > sizeof scratch) return 0;
    memmove(scratch + dst, scratch + src, len);
    return 1;
}

// Complete one hardware scan, then restore the previous idle/continuous mode.
uint8_t ce_keys(uint8_t row) {
    if (!row || row > 7) return 0;
    uint8_t old = kb_GetMode();
    if (old == MODE_3_CONTINUOUS) return kb_Data[row];
    kb_SetMode(MODE_2_SINGLE);
    while (kb_GetMode() == MODE_2_SINGLE) {}
    uint8_t state = kb_Data[row];
    if (old == MODE_1_INDISCRIMINATE) kb_SetMode(old);
    return state;
}

static volatile uint16_t *const screen = lcd_Ram;
uint32_t ce_sample(uint16_t x, uint16_t y) {
    if (x >= LCD_WIDTH || y >= LCD_HEIGHT) return 65536UL;
    return screen[(uint24_t)y * LCD_WIDTH + x];
}
void ce_rect(uint16_t x, uint16_t y, uint16_t w, uint16_t h, uint16_t color) {
    if (x >= LCD_WIDTH || y >= LCD_HEIGHT) return;
    if (w > LCD_WIDTH - x) w = LCD_WIDTH - x;
    if (h > LCD_HEIGHT - y) h = LCD_HEIGHT - y;
    while (h--) {
        volatile uint16_t *p = screen + (uint24_t)y++ * LCD_WIDTH + x;
        for (uint16_t i = 0; i < w; ++i) *p++ = color;
    }
}
void ce_mask(uint16_t x, uint16_t y, uint16_t offset, uint8_t scale, uint16_t color) {
    if (offset > sizeof scratch - 8 || x >= LCD_WIDTH || y >= LCD_HEIGHT || !scale) return;
    for (uint8_t row = 0; row < 8; ++row)
        for (uint8_t col = 0; col < 8; ++col)
            if (scratch[offset + row] & (128 >> col))
                ce_rect(x + col * scale, y + row * scale, scale, scale, color);
}

// The largest possible sum is 4096 * 255. UINT32_MAX marks an invalid range.
__attribute__((noinline)) uint32_t ce_sum(uint16_t start, uint16_t len) {
    if ((uint24_t)start + len > sizeof scratch) return UINT32_MAX;
    uint32_t sum = 0;
    for (uint16_t i = 0; i < len; ++i) sum += scratch[start + i];
    return sum;
}

// A validated view already has a scratch-relative index. Avoid rebuilding a
// 32-bit address and subtracting the native scratch base on every byte.
uint16_t ce_index(uint16_t offset) {
    return offset < sizeof scratch ? scratch[offset] : 256;
}
uint8_t ce_store(uint16_t offset, uint8_t value) {
    if (offset >= sizeof scratch) return 0;
    scratch[offset] = value;
    return 1;
}
