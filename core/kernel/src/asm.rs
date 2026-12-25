//! Assembly for the Glacier Kernel (Fusion 1.0.0).
//!
//! Module:
//! Purpose: Multiboot2 header, 32-bit protected-mode entry, bootstrap page
//!          tables (temporary 4 GiB identity map), 32-to-64-bit trampoline,
//!          exception/IRQ stubs and small CPU helpers.
//! Status: IMPLEMENTED; host-side ELF/header validation passes; QEMU boot
//!         validation is PENDING (tooling absent on the development host).
//! Dependencies: none (global_asm, default Intel syntax)
//! Security Invariants: paging tables map only the low 4 GiB as supervisor
//!          writable identity memory for the bootstrap phase; no user pages.

use core::arch::global_asm;

global_asm!(
    r#"
/* ---- Multiboot2 header (spec 3.1): arch 0 = i386 protected mode ---- */
.section .multiboot2, "a"
.align 8
mb2_header_start:
    .long 0xE85250D6
    .long 0
    .long mb2_header_end - mb2_header_start
    .long -(0xE85250D6 + 0 + (mb2_header_end - mb2_header_start))
    /* End tag: type 0, flags 0, size 8 */
    .short 0
    .short 0
    .long 8
mb2_header_end:

/* ---- Temporary boot GDT used for the 32 -> 64 transition ---- */
.section .rodata
.align 8
boot_gdt:
    .quad 0
    .quad 0x00CF9A000000FFFF   /* 0x08: 32-bit flat code */
    .quad 0x00CF92000000FFFF   /* 0x10: 32-bit flat data */
    .quad 0x00AF9A000000FFFF   /* 0x18: 64-bit code */
    .quad 0x00CF92000000FFFF   /* 0x20: 64-bit data */
boot_gdt_end:
boot_gdt_desc:
    .word boot_gdt_end - boot_gdt - 1
    .long boot_gdt

/* ---- 32-bit protected-mode entry ---- */
.section .text.entry32, "ax"
.code32
.global _start32
_start32:
    cli
    cld
    mov esi, eax               /* save Multiboot2 magic */
    /* EBX already holds the boot information physical address. */
    mov edi, offset __bss_start
    mov ecx, offset __bss_end
    sub ecx, edi
    xor eax, eax
    rep stosb                  /* zero .bss before using stacks/tables */

    mov esp, offset boot_stack_top
    lgdt [boot_gdt_desc]
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov fs, ax
    mov gs, ax
    mov ss, ax
    .byte 0xEA
    .long entry32_protected
    .short 0x08

entry32_protected:
    /* PML4[0] -> PDPT (present, writable) */
    mov eax, offset boot_pdpt
    or eax, 3
    mov dword ptr [boot_pml4], eax
    mov dword ptr [boot_pml4 + 4], 0

    /* PDPT[0] -> PD (present, writable) */
    mov eax, offset boot_pd
    or eax, 3
    mov dword ptr [boot_pdpt], eax
    mov dword ptr [boot_pdpt + 4], 0

    /* 2048 PDEs of 2 MiB covering the low 4 GiB identity map. */
    mov edi, offset boot_pd
    mov eax, 0x83              /* present, writable, PS (2 MiB) */
    mov ecx, 2048
fill_pd:
    mov dword ptr [edi], eax
    mov dword ptr [edi + 4], 0
    add eax, 0x200000
    add edi, 8
    dec ecx
    jnz fill_pd

    /* Enable PAE, load PML4, enable EFER.LME, enable paging + PE. */
    mov eax, cr4
    or eax, 0x20
    mov cr4, eax

    mov eax, offset boot_pml4
    mov cr3, eax

    mov ecx, 0xC0000080
    rdmsr
    or eax, 0x100
    wrmsr

    mov eax, cr0
    or eax, 0x80000001
    mov cr0, eax

    .byte 0xEA
    .long entry64
    .short 0x18

/* ---- 64-bit entry ---- */
.section .text.entry64, "ax"
.code64
.global entry64
entry64:
    mov ax, 0x20
    mov ds, ax
    mov es, ax
    mov fs, ax
    mov gs, ax
    mov ss, ax
    lea rsp, [rip + boot_stack_top]

    /* SysV arguments: RDI = magic (from ESI), RSI = boot info (from EBX). */
    mov edi, esi
    mov esi, ebx
    call glacier_kernel_main

2:
    cli
    hlt
    jmp 2b

/* ---- Runtime descriptor-table loaders and small helpers ---- */
.section .text
.code64
.global glacier_load_gdt
glacier_load_gdt:
    lgdt [rdi]
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov fs, ax
    mov gs, ax
    mov ss, ax
    push 0x08
    lea rax, [rip + 1f]
    push rax
    retfq
1:
    ret

.global glacier_load_idt
glacier_load_idt:
    lidt [rdi]
    ret

.global glacier_load_tr
glacier_load_tr:
    mov ax, di
    ltr ax
    ret

.global glacier_read_cr2
glacier_read_cr2:
    mov rax, cr2
    ret

.global glacier_halt_forever
glacier_halt_forever:
    cli
3:
    hlt
    jmp 3b

/* ---- Exception and IRQ stubs ---- */
.macro ISR_NOERR num
.global isr\num\()
isr\num\():
    push 0
    push \num
    jmp isr_common
.endm

.macro ISR_ERR num
.global isr\num\()
isr\num\():
    push \num
    jmp isr_common
.endm

ISR_NOERR 0
ISR_NOERR 1
ISR_NOERR 2
ISR_NOERR 3
ISR_NOERR 4
ISR_NOERR 5
ISR_NOERR 6
ISR_NOERR 7
ISR_ERR 8
ISR_NOERR 9
ISR_ERR 10
ISR_ERR 11
ISR_ERR 12
ISR_ERR 13
ISR_ERR 14
ISR_NOERR 15
ISR_NOERR 16
ISR_ERR 17
ISR_NOERR 18
ISR_NOERR 19
ISR_NOERR 20
ISR_ERR 21
ISR_NOERR 22
ISR_NOERR 23
ISR_NOERR 24
ISR_NOERR 25
ISR_NOERR 26
ISR_NOERR 27
ISR_NOERR 28
ISR_ERR 29
ISR_ERR 30
ISR_NOERR 31
ISR_NOERR 32
ISR_NOERR 33
ISR_NOERR 34
ISR_NOERR 35
ISR_NOERR 36
ISR_NOERR 37
ISR_NOERR 38
ISR_NOERR 39
ISR_NOERR 40
ISR_NOERR 41
ISR_NOERR 42
ISR_NOERR 43
ISR_NOERR 44
ISR_NOERR 45
ISR_NOERR 46
ISR_NOERR 47

isr_common:
    push rax
    push rcx
    push rdx
    push rbx
    push rbp
    push rsi
    push rdi
    push r8
    push r9
    push r10
    push r11
    push r12
    push r13
    push r14
    push r15
    mov rdi, rsp
    mov rbp, rsp
    and rsp, -16
    call glacier_interrupt_dispatch
    mov rsp, rbp
    pop r15
    pop r14
    pop r13
    pop r12
    pop r11
    pop r10
    pop r9
    pop r8
    pop rdi
    pop rsi
    pop rbp
    pop rbx
    pop rdx
    pop rcx
    pop rax
    add rsp, 16
    iretq

/* ---- Context switch (Fusion 6.0.0) ----
 * Saves callee-saved registers of current thread, switches stack pointer,
 * restores registers of next thread.
 * Called from scheduler_dispatch. RDI = old TCB ptr, RSI = new TCB ptr.
 * Both TCBs must be valid pointers.
 * SwitchFrame layout (offset from TCB start):
 *   rsp at offset 0x68 (SwitchFrame.rsp)
*/
.section .text.context_switch, "ax"
.code64
.global context_switch
context_switch:
    /* Save current thread's callee-saved registers */
    push rax
    push rcx
    push rdx
    push rsi
    push rdi
    push rbp
    push r8
    push r9
    push r10
    push r11
    push r12
    push r13
    push r14
    push r15

    /* Save current stack pointer into current TCB's SwitchFrame.rsp (offset 0x68) */
    mov [rdi + 0x68], rsp

    /* Switch stack pointer to new thread's SwitchFrame.rsp */
    mov rsp, [rsi + 0x68]

    /* Restore callee-saved registers of new thread */
    pop r15
    pop r14
    pop r13
    pop r12
    pop r11
    pop r10
    pop r9
    pop r8
    pop rbp
    pop rdi
    pop rsi
    pop rdx
    pop rcx
    pop rax

    /* Return to new thread's RIP */
    ret

/* ---- Stub address table consumed by the IDT setup ---- */
.section .rodata
.align 8
.global isr_stub_table
isr_stub_table:
    .quad isr0, isr1, isr2, isr3, isr4, isr5, isr6, isr7
    .quad isr8, isr9, isr10, isr11, isr12, isr13, isr14, isr15
    .quad isr16, isr17, isr18, isr19, isr20, isr21, isr22, isr23
    .quad isr24, isr25, isr26, isr27, isr28, isr29, isr30, isr31
    .quad isr32, isr33, isr34, isr35, isr36, isr37, isr38, isr39
    .quad isr40, isr41, isr42, isr43, isr44, isr45, isr46, isr47

/* ---- Bootstrap page tables and stacks in .bss ---- */
.section .bss
.align 4096
boot_pml4:
    .skip 4096
boot_pdpt:
    .skip 4096
boot_pd:
    .skip 16384

.align 16
boot_stack_bottom:
    .skip 32768
boot_stack_top:

.align 16
double_fault_stack_bottom:
    .skip 8192
double_fault_stack_top:
"#
);
