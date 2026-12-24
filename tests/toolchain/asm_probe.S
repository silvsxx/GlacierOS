/*
 * Freestanding x86_64 assembly toolchain probe for the Glacier Kernel.
 *
 * Purpose: prove that the configured assembler can emit a SysV x86_64 ELF
 *          object for the bare-metal target with the project's flags.
 * This is NOT a kernel component and is never linked into a kernel image.
 *
 * ABI:     System V AMD64 (AT&T syntax)
 * Inputs:  %rdi = a, %rsi = b
 * Output:  %rax = a + b
 * Clobbers: %rax, flags
 * Stack:   unchanged (leaf function, no red-zone use)
 * Mode:    64-bit long mode
 * Interrupts: must be called with the caller's normal context
 */

    .text
    .globl glacier_asm_probe
    .type glacier_asm_probe, @function
glacier_asm_probe:
    movq %rdi, %rax
    addq %rsi, %rax
    ret
    .size glacier_asm_probe, . - glacier_asm_probe

    .section .note.GNU-stack,"",@progbits
