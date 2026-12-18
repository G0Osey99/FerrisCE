#include <ti/screen.h>
#include <ti/ui.h>
#include <ti/getcsc.h>
#include <stdio.h>
#include <stdint.h>

// Match the Rust entry point's observable exit status for CEmu.
__attribute__((noinline)) uint8_t ferrisce_exit(uint8_t status) {
    volatile uint8_t observed = status;
    return observed;
}

#ifdef CRC
__attribute__((noinline)) uint8_t crc_step(uint8_t crc, uint8_t byte) {
    crc ^= byte;
    for (uint8_t i = 0; i < 8; ++i)
        crc = (crc << 1) ^ ((crc & 128) ? 7 : 0);
    return crc;
}
#endif

int main(void) {
    uint8_t status = 0;
#ifdef CRC
    uint8_t crc = 0;
    for (unsigned i = 0; i < 9; ++i)
        crc = crc_step(crc, "123456789"[i]);
    status = crc != 244;
#endif
    os_ClrLCD();
    os_HomeUp();
    os_DrawStatusBar();
#ifdef CRC
    os_PutStrFull(status ? "CRC FAIL" : "CRC PASS");
#else
    os_PutStrFull("Hello from Rust!");
    os_NewLine();
#ifdef FORMAT
    char line[32];
    sprintf(line, "usize is %lu bits", 24UL);
    os_PutStrFull(line);
#else
    os_PutStrFull("usize is 24 bits");
#endif
#endif
    while (!os_GetCSC()) {}
    return ferrisce_exit(status);
}
