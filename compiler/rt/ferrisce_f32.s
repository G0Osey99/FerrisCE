; FerrisCE IEEE 754 binary32 arithmetic for the eZ80 (ADL mode).
;
; LLVM's -z80-ieee-float mode calls these instead of the TI-OS routines.
; Results are correctly rounded (nearest, ties to even) with subnormals,
; signed zeros, infinities and quiet NaNs. tests/floats and the randomized
; checks in tests/floats compare them bit for bit with the host.
;
; Calling convention (LLVM Z80_LibCall_L, the same as TI-OS _fadd):
;   first operand A:UBC (A = bits 31..24), second operand E:UHL,
;   result A:UBC (or C for ___ferrisce_fcmp32). Every other register,
;   including IX and IY, is preserved. Flags are not.
;
; The arithmetic routines share one stack frame layout (IX = frame base):
;   ix+0..3   first operand, then its 24-bit significand (ix+3 = 0)
;   ix+4..7   second operand, then its significand (ix+7 = 0)
;   ix+8      sign of the result (0 or 0x80)
;   ix+9..11  exponent (8-bit in fadd, 24-bit signed in fmul/fdiv)
;   ix+12..18 product bytes in fmul
;   ix+24..27 scratch for shifts
; A significand in flight is HL (24 bits, implicit bit at bit 23) plus an
; extension byte in C: bit 7 is the half-ulp bit, bit 0 collects sticky bits.

	.assume	ADL = 1

FRAME = 28

; ---------------------------------------------------------------- common
	.section	.text.___ferrisce_f32_common,"ax",@progbits

; Round [HL:C] to nearest even and pack with biased exponent A (1..254; a
; significand without bit 23 at exponent 1 is subnormal) and the sign at
; ix+8. A carry out of the significand bumps the exponent, up to infinity.
; The packed value is ((exponent - 1) << 23) + significand + round, so a
; carry out of the significand or a subnormal's carry into bit 23 bumps the
; exponent field. Clobbers DE.
___ferrisce_f32_pack:
	dec	a
	srl	a
	ld	b, a
	jr	nc, .Lpack_round
	; Even exponent: bit 23 (set) becomes the exponent's low bit, 0.
	ld	de, 0x800000
	add	hl, de
	inc	b
.Lpack_round:
	ld	a, c
	add	a, a
	jr	nc, .Lpack_done
	jr	nz, .Lpack_up
	bit	0, l
	jr	z, .Lpack_done
.Lpack_up:
	ld	de, 1
	add	hl, de
	jr	nc, .Lpack_done
	inc	b
.Lpack_done:
	ld	a, (ix + 8)
	or	a, b
	push	hl
	pop	bc
___ferrisce_f32_ret:
	lea	hl, ix + FRAME
	ld	sp, hl
	pop	de
	pop	hl
	pop	ix
	ret

___ferrisce_f32_inf:
	ld	a, (ix + 8)
	or	a, 0x7f
	ld	bc, 0x800000
	jr	___ferrisce_f32_ret

___ferrisce_f32_zero:
	ld	a, (ix + 8)
	ld	bc, 0
	jr	___ferrisce_f32_ret

___ferrisce_f32_qnan:
	ld	a, 0x7f
	ld	bc, 0xc00000
	jr	___ferrisce_f32_ret

; Return the first (ix+0) or second (ix+4) operand as a quiet NaN.
___ferrisce_f32_nan_x:
	set	6, (ix + 2)
	ld	bc, (ix + 0)
	ld	a, (ix + 3)
	jr	___ferrisce_f32_ret
___ferrisce_f32_nan_y:
	set	6, (ix + 6)
	ld	bc, (ix + 4)
	ld	a, (ix + 7)
	jr	___ferrisce_f32_ret

; Normalize [HL:C] left until bit 23 is set or exponent A reaches 1, then
; round and pack. HL must not be zero unless C is nonzero.
___ferrisce_f32_normpack:
	ld	b, a
.Lnorm_bytes:
	ld	(ix + 24), hl
	ld	a, (ix + 26)
	or	a, a
	jr	nz, .Lnorm_bits
	ld	a, b
	cp	a, 9
	jr	c, .Lnorm_top0
	sub	a, 8
	ld	b, a
	ld	(ix + 25), hl
	ld	(ix + 24), c
	ld	hl, (ix + 24)
	ld	c, 0
	jr	.Lnorm_bytes
.Lnorm_top0:
	xor	a, a
.Lnorm_bits:
	; A tracks the top byte: its bit 7 is bit 23 of HL. (With a zero top
	; byte the exponent runs out before a one could reach bit 23.) B is
	; the exponent.
.Lnorm_bit:
	add	a, a
	jr	c, .Lnorm_done
	dec	b
	jr	z, .Lnorm_min
	sla	c
	adc	hl, hl
	jr	.Lnorm_bit
.Lnorm_min:
	inc	b
.Lnorm_done:
	ld	a, b
	jp	___ferrisce_f32_pack

; Shift [HL:C] right by B (at least 1), ORing lost bits into bit 0 of C.
; Clobbers A and B.
___ferrisce_f32_shr:
	ld	a, b
	cp	a, 26
	jr	nc, .Lshr_collapse
	ld	(ix + 24), hl
	cp	a, 8
	jr	c, .Lshr_bits
	ld	(ix + 27), 0
.Lshr_byte:
	sub	a, 8
	ld	b, a
	ld	a, c
	or	a, a
	ld	a, (ix + 24)
	jr	z, .Lshr_nosticky
	or	a, 1
.Lshr_nosticky:
	ld	c, a
	ld	hl, (ix + 25)
	ld	(ix + 24), hl
	ld	a, b
	cp	a, 8
	jr	nc, .Lshr_byte
.Lshr_bits:
	; A = B = bits left (0..7); the frame copy at ix+24 matches HL.
	or	a, a
	ret	z
	ld	b, a
	ld	a, (ix + 26)
.Lshr_bit:
	srl	a
	rr	h
	rr	l
	rr	c
	jr	nc, .Lshr_next
	set	0, c
.Lshr_next:
	djnz	.Lshr_bit
	ld	(ix + 24), hl
	ld	(ix + 26), a
	ld	hl, (ix + 24)
	ret
.Lshr_collapse:
	; Everything lands below the half-ulp bit: keep only stickiness.
	ld	a, c
	push	de
	ld	de, 0
	or	a, a
	sbc	hl, de
	pop	de
	jr	z, .Lshr_c
	ld	a, 1
.Lshr_c:
	ld	hl, 0
	ld	c, 0
	or	a, a
	ret	z
	inc	c
	ret

; HL = significand (bit 23 set), C = extension, DE = 24-bit signed biased
; exponent. Handles overflow and gradual underflow, then packs.
___ferrisce_f32_finish:
	push	hl
	ld	hl, 254
	or	a, a
	sbc	hl, de
	pop	hl
	jp	m, ___ferrisce_f32_inf
	push	hl
	ld	hl, 0
	or	a, a
	sbc	hl, de
	jp	m, .Lfinish_normal
	ld	a, l
	inc	a
	ld	b, a
	pop	hl
	call	___ferrisce_f32_shr
	ld	a, 1
	jp	___ferrisce_f32_pack
.Lfinish_normal:
	pop	hl
	ld	a, e
	jp	___ferrisce_f32_pack

; HL -> four float bytes in the frame. A = 0 zero, 1 finite nonzero,
; 2 infinity, 3 NaN. Clobbers BC and HL.
___ferrisce_f32_class:
	ld	c, (hl)
	inc	hl
	ld	a, (hl)
	or	a, c
	ld	c, a
	inc	hl
	ld	a, (hl)
	ld	b, a
	and	a, 0x7f
	or	a, c
	ld	c, a
	ld	a, b
	add	a, a
	inc	hl
	ld	a, (hl)
	adc	a, a
	jr	z, .Lclass_exp0
	inc	a
	jr	z, .Lclass_max
	ld	a, 1
	ret
.Lclass_exp0:
	ld	a, c
	or	a, a
	ret	z
	ld	a, 1
	ret
.Lclass_max:
	ld	a, c
	or	a, a
	ld	a, 2
	ret	z
	inc	a
	ret

; HL -> a finite nonzero float in the frame. Replaces it with its
; significand normalized to bit 23 (byte 3 = 0) and returns the matching
; 24-bit signed biased exponent in DE. Clobbers A and HL.
___ferrisce_f32_unpack:
	inc	hl
	inc	hl
	ld	a, (hl)
	add	a, a
	inc	hl
	ld	a, (hl)
	adc	a, a
	ld	(hl), 0
	dec	hl
	ld	de, 0
	ld	e, a
	or	a, a
	jr	z, .Lunpack_sub
	set	7, (hl)
	ret
.Lunpack_sub:
	inc	de
.Lunpack_loop:
	bit	7, (hl)
	ret	nz
	dec	hl
	dec	hl
	sla	(hl)
	inc	hl
	rl	(hl)
	inc	hl
	rl	(hl)
	dec	de
	jr	.Lunpack_loop

; Prologue shared by the arithmetic entry points: saves IX, HL and DE,
; reserves the frame and stores both operands.
.macro F32_ENTER
	push	ix
	push	hl
	push	de
	ld	ix, -FRAME
	add	ix, sp
	ld	sp, ix
	ld	(ix + 0), bc
	ld	(ix + 3), a
	ld	(ix + 4), hl
	ld	(ix + 7), e
.endm

; ---------------------------------------------------------------- fadd
	.section	.text.___ferrisce_fadd,"ax",@progbits
	.globl	___ferrisce_fadd
	.globl	___ferrisce_fsub
___ferrisce_fsub:
	F32_ENTER
	ld	a, e
	xor	a, 0x80
	ld	e, a
	ld	(ix + 7), a
	ld	a, (ix + 3)
	jr	.Ladd
___ferrisce_fadd:
	F32_ENTER
.Ladd:
	; A = X top, BC = X low, E = Y top, HL = Y low, as in the frame. The
	; fast path takes two normal numbers; anything else goes the general way.
	ld	d, a
	xor	a, e
	and	a, 0x80
	ld	(ix + 10), a		; nonzero: the magnitudes subtract
	ld	a, e
	and	a, 0x7f
	ld	e, a			; |Y| top
	ld	a, d
	and	a, 0x7f			; |X| top
	cp	a, e
	jr	c, .Ladd_ybig
	jr	nz, .Ladd_xbig
	or	a, a
	sbc	hl, bc
	add	hl, bc			; carry: Y low < X low
	jr	c, .Ladd_xbig
.Ladd_ybig:
	ld	d, a			; |X| top
	ld	a, (ix + 7)
	and	a, 0x80
	ld	(ix + 8), a
	ld	a, (ix + 6)
	add	a, a
	ld	a, e
	adc	a, a			; exponent of Y, the larger
	inc	a
	jp	z, .Ladd_general
	dec	a
	ld	(ix + 9), a
	ld	b, a
	ld	a, (ix + 2)
	add	a, a
	ld	a, d
	adc	a, a			; exponent of X
	jp	z, .Ladd_general
	ld	c, a
	ld	a, b
	sub	a, c
	ld	b, a
	set	7, (ix + 6)
	set	7, (ix + 2)
	ld	de, (ix + 4)
	ld	hl, (ix + 0)
	jr	.Ladd_align
.Ladd_xbig:
	ld	a, d
	and	a, 0x80
	ld	(ix + 8), a
	ld	a, (ix + 2)
	add	a, a
	ld	a, d
	adc	a, a			; exponent of X, the larger
	inc	a
	jp	z, .Ladd_general
	dec	a
	ld	(ix + 9), a
	ld	b, a
	ld	a, (ix + 6)
	add	a, a
	ld	a, e
	adc	a, a			; exponent of Y
	jp	z, .Ladd_general
	ld	c, a
	ld	a, b
	sub	a, c
	ld	b, a
	set	7, (ix + 2)
	set	7, (ix + 6)
	ld	de, (ix + 0)
	ld	hl, (ix + 4)
.Ladd_align:
	; DE = larger significand, HL = smaller, B = exponent difference (flags).
	ld	c, 0
	call	nz, ___ferrisce_f32_shr
	ex	de, hl
.Ladd_sum:
	ld	a, (ix + 10)
	or	a, a
	jr	nz, .Ladd_sub
	add	hl, de
	jr	nc, .Ladd_pack
	ld	(ix + 24), hl
	rr	(ix + 26)
	rr	(ix + 25)
	rr	(ix + 24)
	rr	c
	jr	nc, .Ladd_carry_nosticky
	set	0, c
.Ladd_carry_nosticky:
	ld	hl, (ix + 24)
	ld	a, (ix + 9)
	inc	a
	ld	(ix + 9), a
	inc	a
	jp	z, ___ferrisce_f32_inf
.Ladd_pack:
	ld	a, (ix + 9)
	jp	___ferrisce_f32_pack
.Ladd_sub:
	xor	a, a
	sub	a, c
	ld	c, a
	sbc	hl, de
	jr	nz, .Ladd_nonzero
	or	a, a
	jr	nz, .Ladd_nonzero
	; Exact cancellation is +0 when rounding to nearest.
	xor	a, a
	ld	bc, 0
	jp	___ferrisce_f32_ret
.Ladd_nonzero:
	ld	a, (ix + 9)
	jp	___ferrisce_f32_normpack
.Ladd_special:
	ld	a, (ix + 2)
	and	a, 0x7f
	or	a, (ix + 1)
	or	a, (ix + 0)
	jp	nz, ___ferrisce_f32_nan_x
	; X is infinite. Y can only be as large if it is the same infinity.
	ld	a, e
	cp	a, 0x7f
	jr	nz, .Ladd_ret_x
	ld	a, (ix + 6)
	cp	a, 0x80
	jr	nz, .Ladd_ret_x
	ld	a, (ix + 5)
	or	a, (ix + 4)
	jr	nz, .Ladd_ret_x
	ld	a, (ix + 10)
	or	a, a
	jp	nz, ___ferrisce_f32_qnan
.Ladd_ret_x:
	ld	bc, (ix + 0)
	ld	a, (ix + 3)
	jp	___ferrisce_f32_ret

; Operands that are not both normal: the original general path.
.Ladd_general:
	; Order the operands so that |X| >= |Y| (X at ix+0, Y at ix+4).
	ld	a, (ix + 3)
	and	a, 0x7f
	ld	d, a
	ld	a, (ix + 7)
	and	a, 0x7f
	ld	e, a
	cp	a, d
	jr	c, .Ladd_ordered
	jr	nz, .Ladd_swap
	ld	hl, (ix + 4)
	ld	bc, (ix + 0)
	or	a, a
	sbc	hl, bc
	jr	c, .Ladd_ordered
	jr	z, .Ladd_ordered
.Ladd_swap:
	ld	hl, (ix + 0)
	ld	bc, (ix + 4)
	ld	(ix + 0), bc
	ld	(ix + 4), hl
	ld	a, (ix + 3)
	ld	c, (ix + 7)
	ld	(ix + 3), c
	ld	(ix + 7), a
	ld	a, d
	ld	d, e
	ld	e, a
.Ladd_ordered:
	ld	a, (ix + 3)
	and	a, 0x80
	ld	(ix + 8), a
	ld	a, (ix + 3)
	xor	a, (ix + 7)
	and	a, 0x80
	ld	(ix + 10), a
	; Exponent of X; 255 means X (and anything as large) is not finite.
	ld	a, (ix + 2)
	add	a, a
	ld	a, d
	adc	a, a
	inc	a
	jp	z, .Ladd_special
	dec	a
	jr	nz, .Ladd_xnormal
	inc	a
	jr	.Ladd_xdone
.Ladd_xnormal:
	set	7, (ix + 2)
.Ladd_xdone:
	ld	(ix + 9), a
	ld	(ix + 3), 0
	ld	a, (ix + 6)
	add	a, a
	ld	a, e
	adc	a, a
	jr	nz, .Ladd_ynormal
	inc	a
	jr	.Ladd_ydone
.Ladd_ynormal:
	set	7, (ix + 6)
.Ladd_ydone:
	ld	(ix + 7), 0
	ld	b, a
	ld	a, (ix + 9)
	sub	a, b
	ld	b, a
	ld	hl, (ix + 4)
	ld	c, 0
	jr	z, .Ladd_aligned
	call	___ferrisce_f32_shr
.Ladd_aligned:
	ex	de, hl
	ld	hl, (ix + 0)
	jp	.Ladd_sum

; ---------------------------------------------------------------- fmul
	.section	.text.___ferrisce_fmul,"ax",@progbits
	.globl	___ferrisce_fmul
___ferrisce_fmul:
	F32_ENTER
	; A = X top, E = Y top (also in the frame).
	ld	d, a
	xor	a, e
	and	a, 0x80
	ld	(ix + 8), a
	; Fast path: both exponents in 1..254.
	ld	a, (ix + 2)
	add	a, a
	ld	a, d
	adc	a, a
	ld	d, a
	dec	a
	cp	a, 0xfe
	jp	nc, .Lmul_slow
	ld	a, (ix + 6)
	add	a, a
	ld	a, e
	adc	a, a
	ld	e, a
	dec	a
	cp	a, 0xfe
	jp	nc, .Lmul_slow
	; Only bytes 0..2 of each significand are read below.
	set	7, (ix + 2)
	set	7, (ix + 6)
	; Exponent d + e - 127, in 8 bits when it lands in 0..255.
	ld	a, d
	add	a, e
	jr	c, .Lmul_ehigh
	sub	a, 127
	jr	nc, .Lmul_estore
	jr	.Lmul_ewide
.Lmul_ehigh:
	cp	a, 127
	jr	nc, .Lmul_ewide
	add	a, 129
.Lmul_estore:
	ld	hl, 0
	ld	l, a
	ld	(ix + 9), hl
	jr	.Lmul_core
.Lmul_ewide:
	ld	hl, 0
	ld	l, d
	ld	bc, 0
	ld	c, e
	add	hl, bc
	ld	de, -127
	add	hl, de
	ld	(ix + 9), hl
.Lmul_core:
	; Column sums of the byte products go to ix+12..18. X's bytes stay
	; in D, E and A.
	ld	hl, 0
	ld	(ix + 16), hl
	ld	d, (ix + 0)
	ld	e, (ix + 1)
	ld	a, (ix + 2)
	ld	b, d
	ld	c, (ix + 4)
	mlt	bc
	ld	(ix + 12), c
	ld	l, b
	ld	b, e
	ld	c, (ix + 4)
	mlt	bc
	add	hl, bc
	ld	b, d
	ld	c, (ix + 5)
	mlt	bc
	add	hl, bc
	ld	(ix + 13), hl
	ld	hl, (ix + 14)
	ld	b, a
	ld	c, (ix + 4)
	mlt	bc
	add	hl, bc
	ld	b, e
	ld	c, (ix + 5)
	mlt	bc
	add	hl, bc
	ld	b, d
	ld	c, (ix + 6)
	mlt	bc
	add	hl, bc
	ld	(ix + 14), hl
	ld	hl, (ix + 15)
	ld	b, a
	ld	c, (ix + 5)
	mlt	bc
	add	hl, bc
	ld	b, e
	ld	c, (ix + 6)
	mlt	bc
	add	hl, bc
	ld	(ix + 15), hl
	ld	hl, (ix + 16)
	ld	b, a
	ld	c, (ix + 6)
	mlt	bc
	add	hl, bc
	ld	(ix + 16), hl
	; Significand = product bits 47..24 (or 46..23), extension below.
	ld	hl, (ix + 15)
	ld	a, (ix + 12)
	or	a, (ix + 13)
	ld	a, (ix + 14)
	jr	z, .Lmul_nosticky
	or	a, 1
.Lmul_nosticky:
	ld	c, a
	; Exponents 1..254 (the usual case) pack directly.
	ld	a, (ix + 10)
	or	a, a
	jr	nz, .Lmul_finish
	ld	a, (ix + 9)
	bit	7, (ix + 17)
	jr	nz, .Lmul_top8
	or	a, a
	jr	z, .Lmul_finish
	cp	a, 255
	jr	z, .Lmul_finish
	sla	c
	adc	hl, hl
	jp	___ferrisce_f32_pack
.Lmul_top8:
	inc	a
	jr	z, .Lmul_finish
	cp	a, 255
	jp	z, ___ferrisce_f32_inf
	jp	___ferrisce_f32_pack
.Lmul_finish:
	ld	de, (ix + 9)
	bit	7, (ix + 17)
	jr	nz, .Lmul_top
	sla	c
	adc	hl, hl
	jp	___ferrisce_f32_finish
.Lmul_top:
	inc	de
	jp	___ferrisce_f32_finish
.Lmul_slow:
	lea	hl, ix + 0
	call	___ferrisce_f32_class
	ld	d, a
	lea	hl, ix + 4
	call	___ferrisce_f32_class
	ld	e, a
	ld	a, d
	cp	a, 3
	jp	z, ___ferrisce_f32_nan_x
	ld	a, e
	cp	a, 3
	jp	z, ___ferrisce_f32_nan_y
	ld	a, d
	cp	a, 2
	jr	nz, .Lmul_xfinite
	ld	a, e
	or	a, a
	jp	z, ___ferrisce_f32_qnan
	jp	___ferrisce_f32_inf
.Lmul_xfinite:
	ld	a, e
	cp	a, 2
	jr	nz, .Lmul_finite
	ld	a, d
	or	a, a
	jp	z, ___ferrisce_f32_qnan
	jp	___ferrisce_f32_inf
.Lmul_finite:
	ld	a, d
	and	a, e
	jp	z, ___ferrisce_f32_zero
	lea	hl, ix + 0
	call	___ferrisce_f32_unpack
	push	de
	lea	hl, ix + 4
	call	___ferrisce_f32_unpack
	pop	hl
	add	hl, de
	ld	de, -127
	add	hl, de
	ld	(ix + 9), hl
	jp	.Lmul_core

; ---------------------------------------------------------------- fdiv
	.section	.text.___ferrisce_fdiv,"ax",@progbits
	.globl	___ferrisce_fdiv
___ferrisce_fdiv:
	F32_ENTER
	ld	a, (ix + 3)
	xor	a, (ix + 7)
	and	a, 0x80
	ld	(ix + 8), a
	ld	a, (ix + 2)
	add	a, a
	ld	a, (ix + 3)
	adc	a, a
	ld	d, a
	dec	a
	cp	a, 0xfe
	jp	nc, .Ldiv_slow
	ld	a, (ix + 6)
	add	a, a
	ld	a, (ix + 7)
	adc	a, a
	ld	e, a
	dec	a
	cp	a, 0xfe
	jp	nc, .Ldiv_slow
	set	7, (ix + 2)
	ld	(ix + 3), 0
	set	7, (ix + 6)
	ld	(ix + 7), 0
	ld	hl, 127
	ld	bc, 0
	ld	c, d
	add	hl, bc
	ld	c, e
	or	a, a
	sbc	hl, bc
	ld	(ix + 9), hl
.Ldiv_core:
	ld	hl, (ix + 0)
	ld	de, (ix + 4)
	or	a, a
	sbc	hl, de
	jr	nc, .Ldiv_ge
	; Dividend significand smaller: use twice it, exponent one lower.
	add	hl, de
	add	hl, hl
	or	a, a
	sbc	hl, de
	push	hl
	ld	hl, (ix + 9)
	dec	hl
	ld	(ix + 9), hl
	pop	hl
.Ldiv_ge:
	; The leading quotient bit is 1. 23 more bits go into IY.
	push	iy
	ld	iy, 1
	ld	b, 23
.Ldiv_loop:
	add	hl, hl
	jr	c, .Ldiv_force
	sbc	hl, de
	jr	nc, .Ldiv_one
	add	hl, de
	add	iy, iy
	djnz	.Ldiv_loop
	jr	.Ldiv_guard
.Ldiv_force:
	or	a, a
	sbc	hl, de
.Ldiv_one:
	add	iy, iy
	inc	iy
	djnz	.Ldiv_loop
.Ldiv_guard:
	ld	c, 0x80
	add	hl, hl
	jr	c, .Ldiv_gforce
	sbc	hl, de
	jr	nc, .Ldiv_sticky
	add	hl, de
	ld	c, 0
	jr	.Ldiv_sticky
.Ldiv_gforce:
	or	a, a
	sbc	hl, de
.Ldiv_sticky:
	ld	de, 0
	or	a, a
	sbc	hl, de
	jr	z, .Ldiv_exact
	inc	c
.Ldiv_exact:
	push	iy
	pop	hl
	pop	iy
	ld	de, (ix + 9)
	jp	___ferrisce_f32_finish
.Ldiv_slow:
	lea	hl, ix + 0
	call	___ferrisce_f32_class
	ld	d, a
	lea	hl, ix + 4
	call	___ferrisce_f32_class
	ld	e, a
	ld	a, d
	cp	a, 3
	jp	z, ___ferrisce_f32_nan_x
	ld	a, e
	cp	a, 3
	jp	z, ___ferrisce_f32_nan_y
	ld	a, d
	cp	a, 2
	jr	nz, .Ldiv_xfinite
	ld	a, e
	cp	a, 2
	jp	z, ___ferrisce_f32_qnan
	jp	___ferrisce_f32_inf
.Ldiv_xfinite:
	ld	a, e
	cp	a, 2
	jp	z, ___ferrisce_f32_zero
	ld	a, d
	or	a, a
	jr	nz, .Ldiv_xnonzero
	ld	a, e
	or	a, a
	jp	z, ___ferrisce_f32_qnan
	jp	___ferrisce_f32_zero
.Ldiv_xnonzero:
	ld	a, e
	or	a, a
	jp	z, ___ferrisce_f32_inf
	lea	hl, ix + 4
	call	___ferrisce_f32_unpack
	push	de
	lea	hl, ix + 0
	call	___ferrisce_f32_unpack
	pop	bc
	ld	hl, 127
	add	hl, de
	or	a, a
	sbc	hl, bc
	ld	(ix + 9), hl
	jp	.Ldiv_core

; ---------------------------------------------------------------- int -> f32
	.section	.text.___ferrisce_ltof,"ax",@progbits
	.globl	___ferrisce_ltof
	.globl	___ferrisce_ultof
___ferrisce_ltof:
	F32_ENTER
	ld	(ix + 8), 0
	bit	7, a
	jr	z, .Lu_common
	ld	(ix + 8), 0x80
	ld	hl, 0
	or	a, a
	sbc	hl, bc
	ld	d, a
	ld	a, 0
	sbc	a, d
	push	hl
	pop	bc
	jr	.Lu_common
___ferrisce_ultof:
	F32_ENTER
	ld	(ix + 8), 0
.Lu_common:
	or	a, a
	jr	nz, .Lu_big
	push	bc
	pop	hl
	ld	de, 0
	or	a, a
	sbc	hl, de
	jp	z, ___ferrisce_f32_ret
	ld	c, 0
	ld	a, 150
	jp	___ferrisce_f32_normpack
.Lu_big:
	ld	(ix + 0), bc
	ld	(ix + 3), a
	ld	hl, (ix + 1)
	ld	c, (ix + 0)
	ld	a, 158
	jp	___ferrisce_f32_normpack

; ---------------------------------------------------------------- f32 -> int
	.section	.text.___ferrisce_ftoul,"ax",@progbits
	.globl	___ferrisce_ftoul
	.globl	___ferrisce_ftol
; Both truncate toward zero. rustc clamps first, so the input is not NaN
; and is within the destination's range (TI-OS _ftol gets -2^31 wrong).
___ferrisce_ftol:
	F32_ENTER
	ld	(ix + 8), a
	jr	.Lfto_common
___ferrisce_ftoul:
	F32_ENTER
	bit	7, a
	jr	nz, .Lfto_zero
	ld	(ix + 8), 0
.Lfto_common:
	ld	a, (ix + 2)
	add	a, a
	ld	a, (ix + 3)
	adc	a, a
	sub	a, 127
	jr	c, .Lfto_zero
	set	7, (ix + 2)
	ld	(ix + 3), 0
	ld	hl, (ix + 0)
	cp	a, 23
	jr	nc, .Lfto_left
	ld	b, a
	ld	a, 23
	sub	a, b
	ld	b, a
	ld	c, 0
	call	___ferrisce_f32_shr
	xor	a, a
	jr	.Lfto_sign
.Lfto_left:
	sub	a, 23
	ld	b, a
	xor	a, a
	inc	b
	jr	.Lfto_next
.Lfto_shift:
	add	hl, hl
	rla
.Lfto_next:
	djnz	.Lfto_shift
.Lfto_sign:
	bit	7, (ix + 8)
	jr	z, .Lfto_ret
	ld	b, a
	ex	de, hl
	ld	hl, 0
	or	a, a
	sbc	hl, de
	ld	a, 0
	sbc	a, b
.Lfto_ret:
	push	hl
	pop	bc
	jp	___ferrisce_f32_ret
.Lfto_zero:
	xor	a, a
	ld	bc, 0
	jp	___ferrisce_f32_ret

; ---------------------------------------------------------------- fneg
	.section	.text.___ferrisce_fneg,"ax",@progbits
	.globl	___ferrisce_fneg
___ferrisce_fneg:
	xor	a, 0x80
	ret

; ---------------------------------------------------------------- fcmp
	.section	.text.___ferrisce_fcmp32,"ax",@progbits
	.globl	___ferrisce_fcmp32
; Returns in C: 0 equal, 1 greater, 2 less, 3 unordered (see
; Z80LegalizerInfo.cpp). Preserves everything else, including A and B.
___ferrisce_fcmp32:
	push	hl
	push	de
	push	af
	push	bc
	ld	d, a
	; A NaN has all exponent bits set and a nonzero fraction: |top| = 0x7f
	; and low 24 bits above 0x800000.
	and	a, 0x7f
	cp	a, 0x7f
	jr	z, .Lcmp_a_top
.Lcmp_a_ok:
	ld	a, e
	and	a, 0x7f
	cp	a, 0x7f
	jr	z, .Lcmp_b_top
.Lcmp_b_ok:
	ld	a, d
	xor	a, e
	jp	m, .Lcmp_signs
	; Same sign: compare the bit patterns.
	ld	a, d
	cp	a, e
	jr	nz, .Lcmp_ordered
	or	a, a
	sbc	hl, bc
	jr	z, .Lcmp_eq
	ccf
.Lcmp_ordered:
	; Carry: the bit pattern of a is below b's.
	ld	a, 1
	jr	nc, .Lcmp_sign
	inc	a
.Lcmp_sign:
	bit	7, d
	jr	z, .Lcmp_done
	xor	a, 3
	jr	.Lcmp_done
.Lcmp_signs:
	; Opposite signs: equal only for +0 and -0.
	ld	a, d
	or	a, e
	add	a, a
	jr	nz, .Lcmp_ne
	ld	de, 0
	or	a, a
	sbc	hl, de
	jr	nz, .Lcmp_ne
	sbc	hl, bc
	jr	z, .Lcmp_eq
.Lcmp_ne:
	; Reload a's top byte (pushed A, above the saved BC): D was reused.
	ld	hl, 4
	add	hl, sp
	ld	a, (hl)
	rla
	ld	a, 1
	jr	nc, .Lcmp_done
	inc	a
	jr	.Lcmp_done
.Lcmp_a_top:
	push	hl
	ld	hl, 0x800000
	or	a, a
	sbc	hl, bc
	pop	hl
	jr	c, .Lcmp_unord
	jr	.Lcmp_a_ok
.Lcmp_b_top:
	push	de
	ld	de, 0x800001
	or	a, a
	sbc	hl, de
	add	hl, de
	pop	de
	jr	nc, .Lcmp_unord
	jr	.Lcmp_b_ok
.Lcmp_eq:
	xor	a, a
	jr	.Lcmp_done
.Lcmp_unord:
	ld	a, 3
.Lcmp_done:
	pop	bc
	ld	c, a
	pop	af
	pop	de
	pop	hl
	ret
