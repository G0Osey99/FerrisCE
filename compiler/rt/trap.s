	.assume ADL = 1
; Rust traps (failed bounds checks, unwrap of None, arithmetic overflow,
; unreachable code) are lowered by llc (-z80-trap-call, set by
; compiler/ferrisce-ld) to "call _ferrisce_trap" instead of rst 0, which
; reboots the calculator. Report the trapping instruction's address to
; _ferrisce_trap_report, which ferrisce::entry! defines and which never
; returns. Programs without entry! leave the weak reference undefined, so it
; resolves to address 0 and the trap resets the calculator as rst 0 did.
	.section .text._ferrisce_trap,"ax",@progbits
	.globl _ferrisce_trap
	.weak _ferrisce_trap_report
_ferrisce_trap:
	pop hl
	ld de, -4
	add hl, de
	push hl
	call _ferrisce_trap_report
