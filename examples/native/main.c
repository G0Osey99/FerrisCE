#include <stdint.h>
#include <stddef.h>
#include <ti/screen.h>
#include <ti/getcsc.h>

extern uint32_t native_sum(const uint8_t *, size_t);
extern uint8_t native_check(uint8_t);
static uint8_t bytes[32];

__attribute__((noinline)) void ce_finish(uint8_t status) {
    os_ClrHome();
    os_PutStrFull(status ? "FerrisCE 24 FAIL" : "FerrisCE 24 PASS");
}
__attribute__((noinline)) uint32_t c_sum(const uint8_t *p, size_t len) {
    uint32_t result = 0;
    for (size_t i = 0; i < len; ++i) result += p[i];
    return result;
}

static volatile size_t count = sizeof bytes;
int main(void) {
    for (unsigned i = 0; i < 31; i++) bytes[i] = 129;
    bytes[31] = 255;
    size_t len = count;
    uint32_t sum = native_sum(bytes, len);
    uint32_t reference = c_sum(bytes, len);
    ce_finish(sum != 4254 || reference != sum || native_check(bytes[0]) != 0);
    while (!os_GetCSC()) {}
    return 0;
}
