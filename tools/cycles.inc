// Injected into a temporary build of the local headless runner.
// The measured kernels are non-recursive. Watch the ADL return PC once.
if (reason == DBG_BREAKPOINT) {
    static uint32_t entry, back;
    static uint64_t start;
    if (!back) {
        entry = data;
        uint32_t sp = cpu.registers.SPL;
        back = mem_peek_byte(sp) | mem_peek_byte(sp+1)<<8 | mem_peek_byte(sp+2)<<16;
        debug_watch(back, DBG_MASK_EXEC, true);
        start = sched_total_cycles();
    } else if (data == back) {
        printf("CYCLES %06X %llu\n", entry, (unsigned long long)(sched_total_cycles()-start));
        debug_watch(back, DBG_MASK_EXEC, false);
        back = 0;
    } else {
        fprintf(stderr, "Unexpected nested breakpoint\n");
        exit(2);
    }
}
