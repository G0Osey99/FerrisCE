/* C half of the eZ80 C ABI tests in src/abi.rs. */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct { uint8_t a; } S1;
typedef struct { uint8_t a; uint16_t b; } S3;
typedef struct { uint32_t a; uint8_t b; uint16_t c; } S7;
typedef struct { uint8_t bytes[12]; } S12;

uint8_t c_u8(uint8_t a, uint8_t b) { return a * 3 + b + 100; }
int8_t c_i8(int8_t a) { return -a; }
uint16_t c_u16(uint16_t a, uint16_t b) { return a ^ b; }
int16_t c_i16(int16_t a) { return a / 4; }
unsigned int c_u24(unsigned int a) { return a + 0x10001; }
int c_i24(int a) { return a / 3; }
uint32_t c_u32(uint32_t a, uint8_t b) { return (a << 3) | b; }
int32_t c_i32(int32_t a) { return a / -7; }
uint64_t c_u64(uint64_t a, uint64_t b) { return a * b + 1; }
int64_t c_i64(int64_t a) { return a / 1000; }
bool c_bool(bool a) { return !a; }
float c_f32(float a, float b) { return a * b + 0.5f; }
S1 c_s1(S1 x) { x.a += 1; return x; }
S3 c_s3(S3 x, uint8_t k) { x.a ^= k; x.b += k; return x; }
S7 c_s7(S7 x) { S7 r = { x.c, x.a + 3, x.b / 2 }; return r; }
S12 c_s12(S12 x) {
    S12 r;
    for (int i = 0; i < 12; i++) r.bytes[i] = x.bytes[11 - i];
    return r;
}
uint16_t c_t16(uint16_t x) { return (uint16_t)(x << 8 | x >> 8); }
const uint8_t *c_ptr(const uint8_t *p, size_t n) { return p + n; }
uint32_t c_many(uint8_t a, uint16_t b, unsigned int c, uint32_t d, uint8_t e, S3 s, uint16_t f) {
    return a + b + c + d + e + s.a + s.b + f;
}

extern uint16_t rust_cb(uint8_t a, uint16_t b, S3 s);
extern S7 rust_ret_s7(uint8_t k);
uint32_t c_calls_rust(void) {
    S3 s = { 1, 2 };
    uint16_t r = rust_cb(10, 1000, s);
    S7 t = rust_ret_s7(5);
    return r + t.a + t.b + t.c;
}
size_t c_sizeof(int which) {
    switch (which) {
    case 1: return sizeof(S1);
    case 3: return sizeof(S3);
    case 7: return sizeof(S7);
    default: return sizeof(S12);
    }
}
uint16_t c_fnptr(uint16_t (*f)(uint16_t), uint16_t x) { return f(x); }
