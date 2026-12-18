// Shellsort 1,024 pseudo-random u16 values (Ciura gaps), then checksum.
// Matched C version of src/main.rs. EXPECTED comes from the build.
#define EXPECTED 1040757754u
#include "../common.h"

#define N 1024
static uint16_t data[N];

static void shellsort(uint16_t *a, size_t n) {
    static const size_t gaps[] = {701, 301, 132, 57, 23, 10, 4, 1};
    for (size_t g = 0; g < 8; ++g) {
        size_t gap = gaps[g];
        for (size_t i = gap; i < n; ++i) {
            uint16_t v = a[i];
            size_t j = i;
            while (j >= gap && a[j - gap] > v) {
                a[j] = a[j - gap];
                j -= gap;
            }
            a[j] = v;
        }
    }
}

__attribute__((noinline)) uint32_t workload(void) {
    uint32_t seed = 2026;
    for (size_t i = 0; i < N; ++i) data[i] = (uint16_t)lcg(&seed);
    shellsort(data, N);
    for (size_t i = 1; i < N; ++i)
        if (data[i - 1] > data[i]) return 0;
    uint32_t sum = 0;
    for (size_t i = 0; i < N; ++i) sum = sum * 31 + data[i];
    return sum;
}
