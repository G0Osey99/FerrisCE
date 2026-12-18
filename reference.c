unsigned char crc_step(unsigned char crc, unsigned char byte) {
    crc ^= byte;
    for (unsigned char i = 0; i < 8; ++i)
        crc = (crc << 1) ^ ((crc & 128) ? 7 : 0);
    return crc;
}

unsigned short mix16(unsigned short x, unsigned short y) {
    return (unsigned short)(x + y) ^ (x >> 3);
}

unsigned long mix32(unsigned long x, unsigned long y) {
    return (x + y) ^ (x >> 7);
}
