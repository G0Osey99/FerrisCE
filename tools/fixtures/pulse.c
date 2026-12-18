// CEdev reference for examples/pulse. Art and palette come from art.py.
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include <time.h>
#include <sys/timers.h>
#include <fileioc.h>
#include <graphx.h>
#include <keypadc.h>
#include "art.h"

typedef struct {
    uint8_t grid[25], cursor, level, moves, best[8];
    bool won;
} Game;

static uint16_t crc(const uint8_t *r) {
    uint16_t c = 0xffff;
    for (uint8_t i=0; i<14; ++i) {
        c ^= (uint16_t)r[i] << 8;
        for (uint8_t j=0; j<8; ++j) c = (c << 1) ^ (c & 0x8000 ? 0x1021 : 0);
    }
    return c;
}

static const char *const names[] = {"F9PULSEA", "F9PULSEB"};
static bool load(uint8_t *best, uint8_t *slot, uint8_t *seq) {
    bool found = false, damaged = false;
    for (uint8_t i=0; i<2; i++) {
        uint8_t h = ti_Open(names[i], "r");
        if (!h) continue;
        uint8_t r[16];
        uint16_t n = ti_GetSize(h);
        bool ok = n <= 16 && ti_Read(r, 1, n, h) == n;
        if (!ti_Close(h) || !ok || n < 5 || memcmp(r, "F9PL\1", 5)) return false;
        if (n != 16 || crc(r) != (r[14] | r[15] << 8)) {
            damaged = true;
            continue;
        }
        if (!found || (int8_t)(r[5] - *seq) > 0) {
            found = true;
            *slot = 1 - i;
            *seq = r[5];
            memcpy(best, r+6, 8);
        }
    }
    return found || !damaged;
}

static bool save(const uint8_t *best, uint8_t slot, uint8_t seq) {
    uint8_t r[16] = {'F','9','P','L',1,seq}, copy[16];
    memcpy(r+6, best, 8);
    uint16_t c = crc(r);
    r[14] = c;
    r[15] = c >> 8;
    uint8_t h = ti_Open(names[slot], "w");
    if (!h) return false;
    bool ok = ti_Write(r,1,16,h) == 16;
    if (!ti_Close(h) || !ok) return false;
    h = ti_Open(names[slot], "r");
    if (!h) return false;
    ok = ti_GetSize(h) == 16 && ti_Read(copy,1,16,h) == 16 && !memcmp(r,copy,16);
    return ti_Close(h) && ok;
}

static void pulse(Game *g, uint8_t i) {
    g->grid[i] ^= 1;
    if (i >= 5) g->grid[i-5] ^= 1;
    if (i < 20) g->grid[i+5] ^= 1;
    if (i % 5) g->grid[i-1] ^= 1;
    if (i % 5 != 4) g->grid[i+1] ^= 1;
}
static void reset(Game *g) {
    static const uint8_t levels[3][7] = {{6,12,18},{0,4,12,20,24},{1,5,9,12,17,21,23}};
    memset(g->grid, 0, 25);
    g->cursor = 6;
    g->moves = 0;
    g->won = false;
    for (uint8_t i=0; i<3+2*g->level; ++i) pulse(g, levels[g->level][i]);
}
static void update(Game *g, uint8_t key) {
    if (key == 32) reset(g);
    else if (g->won) {
        if (key == 16) { g->level = (g->level+1)%3; reset(g); }
    } else if (key == 16) {
        pulse(g, g->cursor);
        if (g->moves < 255) g->moves++;
        for (uint8_t i=0; i<25; ++i) if (g->grid[i]) return;
        g->won = true;
        if (!g->best[g->level] || g->moves < g->best[g->level]) g->best[g->level] = g->moves;
    } else if (key == 1 && g->cursor < 20) g->cursor += 5;
    else if (key == 2 && g->cursor%5) g->cursor--;
    else if (key == 4 && g->cursor%5 != 4) g->cursor++;
    else if (key == 8 && g->cursor >= 5) g->cursor -= 5;
}

static void counter(int y, const char *label, uint8_t v) {
    gfx_SetTextFGColor(4);
    gfx_PrintStringXY(label,211,y);
    gfx_SetTextFGColor(9);
    gfx_SetTextXY(275,y);
    gfx_PrintChar('0'+v/100);
    gfx_PrintChar('0'+v/10%10);
    gfx_PrintChar('0'+v%10);
}

__attribute__((noinline)) void draw_board(const Game *g) {
    gfx_FillScreen(0);
    for (uint8_t y=0; y<5; ++y)
        for (uint8_t x=0; x<5; ++x)
            gfx_ScaledTransparentSprite_NoClip((const gfx_sprite_t *)(g->grid[y*5+x]?ON:OFF),
                                               12+36*x,30+36*y,3,3);
    if (!g->won) gfx_ScaledTransparentSprite_NoClip((const gfx_sprite_t *)CURSOR,
                        12+36*(g->cursor%5),30+36*(g->cursor/5),3,3);
    gfx_SetTextFGColor(8);
    gfx_SetTextBGColor(0);
    gfx_SetTextTransparentColor(0);
    gfx_SetTextScale(2,2);
    gfx_PrintStringXY("PULSE",211,32);
    gfx_SetTextScale(1,1);
    gfx_PrintStringXY(g->won ? "ALL DARK!" : "LIGHTS OUT",211,56);
    gfx_SetColor(3);
    gfx_FillRectangle(211,74,93,1);
    counter(89,"LEVEL",g->level+1);
    counter(107,"MOVES",g->moves);
    counter(125,"BEST",g->best[g->level]);
    gfx_SetTextFGColor(5);
    gfx_PrintStringXY(g->won ? "2ND  NEXT" : "2ND  FLIP",211,162);
    gfx_SetTextFGColor(9);
    gfx_PrintStringXY("CLR  RESET",211,180);
    gfx_PrintStringXY("ENT  EXIT",211,198);
    gfx_SwapDraw();
}

__attribute__((noinline)) uint8_t ferrisce_exit(uint8_t status) {
    volatile uint8_t observed = status;
    return observed;
}

int main(void) {
    uint8_t initial[8] = {0}, slot = 0, seq = 255;
    bool valid = load(initial, &slot, &seq);
    if (!valid) memset(initial,0,8);
    Game g = {0};
    memcpy(g.best,initial,8);
    reset(&g);
    gfx_Begin();
    gfx_SetPalette(PALETTE,sizeof PALETTE,0);
    gfx_SetTransparentColor(0);
    gfx_SetDrawBuffer();
    clock_t start = clock();
    uint8_t previous = 255;
    bool dirty = true;
    for (;;) {
        if (dirty) { gfx_Wait(); draw_board(&g); dirty = false; }
        clock_t used = clock()-start;
        if (used > 512) start = clock();
        else { if (used < 512) ticksleep(512-used); start += 512; }
        kb_Scan();
        uint8_t now = (kb_Data[7]&15) | ((kb_Data[1]&32)>>1) | ((kb_Data[6]&64)>>1) | ((kb_Data[6]&1)<<6);
        uint8_t pressed = now & ~previous;
        previous = now;
        if (pressed & 64) break;
        if (pressed) { update(&g, pressed); dirty = true; }
    }
    kb_Reset();
    gfx_Wait();
    gfx_End();
    return ferrisce_exit(memcmp(initial,g.best,8) && (!valid || !save(g.best,slot,seq+1)));
}
