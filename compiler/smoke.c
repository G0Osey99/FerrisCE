#include <stdint.h>
#include <ti/screen.h>
#include <ti/getcsc.h>
extern uint8_t ferris_load(const uint8_t *);
extern uintptr_t address(const uint8_t *);
static uint8_t sentinel = 0xa5;
__attribute__((noinline)) void ce_finish(uint8_t status) {
    os_ClrHome();
    os_PutStrFull(status ? "FerrisCE 24 FAIL" : "FerrisCE 24 PASS");
}
int main(void) {
    ce_finish(address(&sentinel) != (uintptr_t)&sentinel || ferris_load(&sentinel) != 0xa5);
    while (!os_GetCSC()) {}
    return 0;
}
