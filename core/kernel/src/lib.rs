//! # Glacier Kernel — freestanding core crate (Fusion 1.0.0)
//!
//! Module:
//! Purpose: library anchor for the freestanding (`x86_64-unknown-none`) build
//!          of the Glacier Kernel. The real bootable binary target is
//!          `src/main.rs` (`glacier-kernel`), which uses the assembly entry in
//!          `src/asm.rs` and the modules `arch`, `serial` and `main`.
//! Version: Fusion 1.0.0 (workspace version 1.0.0)
//! Status: IMPLEMENTED + BUILT; host-side ELF/Multiboot2 validation passes;
//!         QEMU/GRUB runtime boot validation is PENDING (tooling absent).
//! Owner: Glacier Kernel maintainer
//! Public API: [`KERNEL_VERSION`]
//! Internal API: binary target modules (`asm`, `arch`, `serial`, `main`)
//! Dependencies: `core`, `glacier-boot` (binary target); no `alloc`, no `std`,
//!               no external crates
//! Initialization Order: serial -> boot info parse -> CPUID/policy ->
//!          GDT/TSS -> IDT -> PIC -> PIT -> enable interrupts -> idle
//! Execution Context: single-core ring 0
//! Concurrency Model: interrupts disabled until final idle phase; timer IRQ
//!          only increments an atomic tick counter
//! Memory Ownership: temporary bootstrap page tables only; no PMM/VMM/heap
//! Error Model: fatal boot errors print a `GLACIER_*` marker and halt
//! Logging: COM1 115200 8N1 and QEMU debugcon port 0xE9
//! Security Invariants: boot info pointer/size validated before reads; all
//!          execution remains in ring 0
//! Tests: host unit tests in `lib/glacier-boot`; kernel image validation via
//!        `tools/glacier-imagecheck`; runtime QEMU tests pending tooling
//! Known Limitations: no allocator/PMM/VMM/heap/DMA, no scheduler/SMP, no
//!          user mode/syscalls/drivers/storage, no UEFI path; bootstrap
//!          identity map covers only the low 4 GiB

#![no_std]

/// Kernel semantic version, taken from the workspace package version.
pub const KERNEL_VERSION: &str = env!("CARGO_PKG_VERSION");
