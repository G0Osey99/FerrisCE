// Generate 600 words of text, count words in a hash table, parse numbers, uppercase and hash.
// Matched C version of src/main.rs. EXPECTED comes from the build.
#define EXPECTED 4252779399u
#include "../common.h"

static const char *const words[16] = {
    "alpha", "bravo", "charlie", "delta", "echo", "foxtrot", "golf", "hotel",
    "india", "juliet", "kilo", "lima", "mike", "november", "oscar", "papa",
};
#define SLOTS 32
#define CAP 4096
struct slot { uint16_t start; uint8_t len; uint16_t count; };
static char text[CAP];

static uint32_t fnv(const char *w, size_t n) {
    uint32_t h = 2166136261u;
    for (size_t i = 0; i < n; ++i) h = (h ^ (uint8_t)w[i]) * 16777619u;
    return h;
}

__attribute__((noinline)) uint32_t workload(void) {
    size_t len = 0;
    uint32_t seed = 77;
    for (uint16_t i = 0; i < 600; ++i) {
        uint32_t r = lcg(&seed);
        if (i % 7 == 6) {
            uint32_t n = r % 1000;
            char digits[3];
            size_t k = 3;
            do { digits[--k] = (char)('0' + n % 10); n /= 10; } while (n);
            if (len + 3 - k > CAP) return 0;
            memcpy(text + len, digits + k, 3 - k);
            len += 3 - k;
        } else {
            const char *w = words[r & 15];
            size_t n = strlen(w);
            if (len + n > CAP) return 0;
            memcpy(text + len, w, n);
            len += n;
        }
        if (len == CAP) return 0;
        text[len++] = ' ';
    }
    struct slot table[SLOTS];
    memset(table, 0, sizeof table);
    uint32_t numbers = 0;
    size_t start = 0;
    while (start <= len) {
        size_t end = start;
        while (end < len && text[end] != ' ') ++end;
        size_t n = end - start;
        const char *word = text + start;
        if (n) {
            size_t d = 0;
            while (d < n && word[d] >= '0' && word[d] <= '9') ++d;
            if (d == n) {
                uint32_t v = 0;
                for (size_t k = 0; k < n; ++k) v = v * 10 + (uint32_t)(word[k] - '0');
                numbers += v;
            } else {
                size_t s = fnv(word, n) & (SLOTS - 1);
                for (;;) {
                    struct slot *slot = &table[s];
                    if (!slot->count) {
                        slot->start = (uint16_t)start; slot->len = (uint8_t)n; slot->count = 1;
                        break;
                    }
                    if (slot->len == n && !memcmp(text + slot->start, word, n)) {
                        ++slot->count;
                        break;
                    }
                    s = (s + 1) & (SLOTS - 1);
                }
            }
        }
        start = end + 1;
    }
    uint32_t sum = numbers;
    for (size_t w = 0; w < 16; ++w) {
        size_t n = strlen(words[w]);
        size_t s = fnv(words[w], n) & (SLOTS - 1);
        while (table[s].count) {
            if (table[s].len == n && !memcmp(text + table[s].start, words[w], n)) break;
            s = (s + 1) & (SLOTS - 1);
        }
        sum = sum * 131 + table[s].count;
    }
    for (size_t i = 0; i < len; ++i) {
        char c = text[i];
        if (c >= 'a' && c <= 'z') text[i] = (char)(c - 32);
    }
    for (size_t i = 0; i < len; ++i) sum = (sum * 33) ^ (uint8_t)text[i];
    return sum;
}
