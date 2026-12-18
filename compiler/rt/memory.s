	.assume ADL = 1
	.section .text._ferrisce_sp,"ax",@progbits
	.globl _ferrisce_sp
_ferrisce_sp:
	ld hl, 0
	add hl, sp
	ret

	.section .text._ferrisce_stack_top,"ax",@progbits
	.globl _ferrisce_stack_top
_ferrisce_stack_top:
	ld hl, STACK_HIGH
	ret
