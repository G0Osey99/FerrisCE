#include <stdint.h>
#include <stddef.h>
#include <ti/screen.h>
#include <ti/getcsc.h>

extern uint8_t core_check(const uint8_t *, size_t, size_t, int, unsigned);
static volatile size_t top = 0xffffff;
static volatile int low = -8388607 - 1;
static volatile unsigned shift = 32;
static const uint8_t input[] = "16777215:Rust\xC3\xA9\xFF";

__attribute__((noinline)) void ce_finish(uint8_t status) {
    os_ClrHome();
    os_PutStrFull(status ? "Core FAIL" : "Core PASS");
}

int main(void) {
    ce_finish(core_check(input, sizeof input - 1, top, low, shift));
    while (!os_GetCSC()) {}
    return 0;
}
