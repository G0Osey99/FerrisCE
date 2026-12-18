#include <graphx.h>
#include <keypadc.h>
#include <stdint.h>
extern void draw_frame(uint8_t frame);

void frame_rect(uint16_t x, uint8_t y, uint16_t w, uint8_t h, uint8_t color) {
    gfx_SetColor(color);
    gfx_FillRectangle(x, y, w, h);
}
void frame_text(uint16_t x, uint8_t y, uint8_t scale, uint8_t color,
                const uint8_t *bytes, size_t len) {
    gfx_SetTextFGColor(color);
    gfx_SetTextScale(scale, scale);
    gfx_SetTextXY(x,y);
    while (len--) gfx_PrintChar(*bytes++);
}

int main(void) {
    static const uint16_t palette[] = {
        0x0864,0x192b,0x390f,0x79d1,0xeb0d,0xfc8b,0xff2e,0xf7bd,0x26fd,0x18c8
    };
    gfx_Begin();
    gfx_SetPalette(palette, sizeof palette, 0);
    gfx_SetTextBGColor(0);
    gfx_SetTextTransparentColor(0);
    gfx_SetDrawBuffer();
    uint8_t frame = 0, armed = 0;
    for (;;) {
        gfx_Wait();
        gfx_FillScreen(0);
        draw_frame(frame++);
        gfx_SwapDraw();
        kb_SetMode(MODE_2_SINGLE);
        while (kb_GetMode() == MODE_2_SINGLE) {}
        if (!(kb_Data[6] & kb_Enter)) armed = 1;
        else if (armed) break;
    }
    gfx_Wait();
    gfx_End();
    return 0;
}
