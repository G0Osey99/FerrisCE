	.assume ADL = 1
; void __ferrisce_print_str(const u8 *bytes, usize len): ferrisce::os::print
; and print_bytes. Prints byte by byte through a two-byte string on the
; stack, skipping zero bytes; os_PutStrFull wraps at the screen edge.
; compiler/ce-opt.cpp turns calls with short literals into one os_PutStrFull.
	.section .text.___ferrisce_print_str,"ax",@progbits
	.globl ___ferrisce_print_str
___ferrisce_print_str:
	ld hl, 3
	add hl, sp
	ld de, (hl)
	inc hl
	inc hl
	inc hl
	ld hl, (hl)
	ld bc, 0
	push bc
.Lprint_next:
	ld bc, 0
	or a, a
	sbc hl, bc
	jr z, .Lprint_done
	dec hl
	ld a, (de)
	inc de
	or a, a
	jr z, .Lprint_next
	push hl
	push de
	ld hl, 6
	add hl, sp
	ld (hl), a
	push hl
	call _os_PutStrFull
	pop hl
	pop de
	pop hl
	jr .Lprint_next
.Lprint_done:
	pop bc
	ret
