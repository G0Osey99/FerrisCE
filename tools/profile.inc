// Injected into a temporary build of the local headless runner by
// tools/profile.py. On the first hit of PROF_ENTRY, break on every address in
// [PROF_LO, PROF_HI) until the function returns. Cycles between two hits are
// charged to the first address, so time spent in TI-OS ROM is charged to the
// program instruction that called it.
if (reason == DBG_BREAKPOINT) {
    static int state;
    static uint32_t back, lo, hi, entry, prev;
    static uint64_t last;
    static uint64_t *cycles;
    static uint32_t *counts;
    if (state == 0) {
        entry = strtoul(getenv("PROF_ENTRY"), 0, 16);
        lo = strtoul(getenv("PROF_LO"), 0, 16);
        hi = strtoul(getenv("PROF_HI"), 0, 16);
        cycles = calloc(hi - lo, sizeof *cycles);
        counts = calloc(hi - lo, sizeof *counts);
        state = 1;
    }
    if (state == 1 && data == entry) {
        uint32_t sp = cpu.registers.SPL;
        back = mem_peek_byte(sp) | mem_peek_byte(sp+1)<<8 | mem_peek_byte(sp+2)<<16;
        for (uint32_t a = lo; a < hi; a++) debug_watch(a, DBG_MASK_EXEC, true);
        debug_watch(back, DBG_MASK_EXEC, true);
        prev = data;
        last = sched_total_cycles();
        state = 2;
        return;
    }
    if (state == 2) {
        uint64_t now = sched_total_cycles();
        if (prev >= lo && prev < hi) {
            cycles[prev - lo] += now - last;
            counts[prev - lo]++;
        }
        prev = data;
        last = now;
        if (data == back) {
            for (uint32_t a = lo; a < hi; a++)
                if (counts[a - lo]) printf("PROF %06X %u %llu\n", a, counts[a - lo], (unsigned long long)cycles[a - lo]);
            for (uint32_t a = lo; a < hi; a++) debug_watch(a, DBG_MASK_EXEC, false);
            debug_watch(back, DBG_MASK_EXEC, false);
            uint32_t exit_pc = strtoul(getenv("PROF_EXIT"), 0, 16);
            if (exit_pc) debug_watch(exit_pc, DBG_MASK_EXEC, true);
            state = 3;
        }
        return;
    }
}
