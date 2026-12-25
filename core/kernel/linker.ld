/* Glacier Kernel linker script (Fusion 1.0.0).
 *
 * Entry point set via rustflags */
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
