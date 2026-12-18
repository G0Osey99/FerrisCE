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

; The trap report for ferrisce::rt::fatal, written here because the Rust
; version cost every program about 230 bytes more. Traps are the only path
; core takes (it is built with panic_immediate_abort).
;
; void __ferrisce_trap_console(usize pc): format pc as six hex digits and
; write the FERRISCE-PANIC and FERRISCE-DONE lines to the CEmu console.
	.section .text.___ferrisce_trap_console,"ax",@progbits
	.globl ___ferrisce_trap_console
	.globl ___ferrisce_trap_at
___ferrisce_trap_console:
	ld hl, 3
	add hl, sp
	ld de, ___ferrisce_trap_hex + 5
	ld b, 3
.Ltrap_byte:
	ld a, (hl)
	call .Ltrap_digit
	ld a, (hl)
	rrca
	rrca
	rrca
	rrca
	call .Ltrap_digit
	inc hl
	djnz .Ltrap_byte
	ld hl, .Ltrap_head
	call .Ltrap_write
	ld hl, ___ferrisce_trap_hex
	call .Ltrap_write
	ld hl, .Ltrap_tail
	call .Ltrap_write
	xor a, a
	ld (0xFB0000), a
	ret
.Ltrap_write:
	ld a, (hl)
	or a, a
	ret z
	ld (0xFB0000), a
	inc hl
	jr .Ltrap_write
; Low nibble of A as an uppercase hex digit, stored at (de--).
.Ltrap_digit:
	and a, 15
	add a, 0x90
	daa
	adc a, 0x40
	daa
	ld (de), a
	dec de
	ret
.Ltrap_head:
	.ascii "FERRISCE-PANIC "
___ferrisce_trap_at:
	.asciz "trap at "
.Ltrap_tail:
	.asciz "\nFERRISCE-DONE panic\n"

; void __ferrisce_trap_screen(void): the home-screen report after
; __ferrisce_trap_console, then wait for a key. panic = "exit" leaves it out.
	.section .text.___ferrisce_trap_screen,"ax",@progbits
	.globl ___ferrisce_trap_screen
___ferrisce_trap_screen:
	ld iy, 0xD00080
	call _os_ClrLCDFull
	call _os_ClrLCD
	call _os_HomeUp
	call _os_DrawStatusBar
	ld hl, .Lscreen_title
	call .Lscreen_line
	ld hl, ___ferrisce_trap_at
	call .Lscreen_puts
	ld hl, ___ferrisce_trap_hex
	call .Lscreen_line
	ld hl, .Lscreen_where
	call .Lscreen_puts
	ld hl, ___ferrisce_trap_hex
	call .Lscreen_line
	call .Lscreen_newline
	ld hl, .Lscreen_key
	call .Lscreen_puts
.Lscreen_wait:
	call _os_GetCSC
	or a, a
	jr z, .Lscreen_wait
	ret
.Lscreen_line:
	call .Lscreen_puts
.Lscreen_newline:
	ld iy, 0xD00080
	jp _os_NewLine
.Lscreen_puts:
	push hl
	call _os_PutStrFull
	pop hl
	ret
.Lscreen_title:
	.asciz "Rust panic"
.Lscreen_where:
	.asciz "cargo ce where "
.Lscreen_key:
	.asciz "Press any key"

	.section .bss.___ferrisce_trap_hex,"aw",@nobits
___ferrisce_trap_hex:
	.skip 7
