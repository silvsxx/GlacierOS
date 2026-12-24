/* Glacier Kernel linker script (Fusion 1.0.0).
 *
 * Loads the kernel at the conventional 1 MiB physical address. The
 * Multiboot2 header is kept in the first loadable segment so GRUB can find it
 * within the first 32768 bytes of the ELF file. Section placement keeps the
 * entry code in dedicated sections so the 32-bit to 64-bit trampoline can be
 * inspected independently.
 */

ENTRY(_start32)

SECTIONS {
    . = 1M;

    .text : ALIGN(8) {
        KEEP(*(.multiboot2))
        *(.text.entry32)
        *(.text.entry64)
        *(.text .text.*)
    }

    .rodata : ALIGN(16) {
        *(.rodata .rodata.*)
    }

    .data : ALIGN(16) {
        *(.data .data.*)
    }

    .bss : ALIGN(16) {
        __bss_start = .;
        *(.bss .bss.*)
        *(COMMON)
        /* Bootstrap stack: 32 KiB */
        . = . + 32768;
        boot_stack_top = .;
        /* Double-fault stack: 8 KiB */
        . = . + 8192;
        double_fault_stack_top = .;
        . = ALIGN(16);
        __bss_end = .;
    }

    /DISCARD/ : {
        *(.comment)
        *(.eh_frame)
        *(.eh_frame_hdr)
        *(.note .note.*)
        *(.gcc_except_table .gcc_except_table.*)
    }
}
