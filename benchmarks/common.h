// Shared by every C benchmark. Matches benchmarks/common.rs.
#include <stdint.h>
#include <stddef.h>
#include <string.h>
#include <ti/getcsc.h>
#include <ti/screen.h>

static uint32_t lcg(uint32_t *seed) {
    *seed = *seed * 1103515245u + 12345u;
    return *seed >> 16;
}

__attribute__((noinline)) uint8_t ferrisce_exit(uint8_t status) {
    volatile uint8_t observed = status;
    return observed;
}

static uint8_t report(uint32_t sum, uint32_t expected) {
    char digits[11];
    size_t i = 10;
    digits[10] = 0;
    uint32_t v = sum;
    do {
        digits[--i] = (char)('0' + v % 10);
        v /= 10;
    } while (v);
    os_ClrHome();
    os_PutStrFull("CHECK ");
    os_PutStrFull(digits + i);
    os_NewLine();
    os_PutStrFull(sum == expected ? "OK" : "BAD");
    while (!os_GetCSC());
    return sum != expected;
}

uint32_t workload(void);

int main(void) {
    return ferrisce_exit(report(workload(), EXPECTED));
}
