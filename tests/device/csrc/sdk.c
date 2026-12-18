#include <stddef.h>
#include <stdint.h>

/* Reference for native_sum in src/sdk.rs. */
__attribute__((noinline)) uint32_t c_sum(const uint8_t *p, size_t len) {
    uint32_t result = 0;
    for (size_t i = 0; i < len; ++i) result += p[i];
    return result;
}
