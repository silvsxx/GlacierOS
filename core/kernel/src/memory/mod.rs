//! Memory subsystem for Glacier Kernel Fusion 2.0.0.
//!
//! Modules:
//!   pmm   — Physical Memory Manager (bitmap frame allocator)
//!   vmm   — Virtual Memory Manager (4-level page tables, map/unmap, permissions)
//!   heap  — Kernel heap (page-backed linked-list allocator + `alloc` integration)
//!
//! Memory terminology follows `docs/architecture/MEMORY_MODEL.md`:
//! physical address (bus, paging-off), virtual address (paging context),
//! frame (4 KiB physical unit), page (4 KiB virtual unit), mapping
//! (virtual→physical with permissions).
//!
//! Layering (mandatory order):
//!   boot memory (Multiboot2 map capture) → PMM → VMM → kernel heap → alloc.
//!
//! Execution context: single-core ring 0 in Fusion 2.0.0; no locking.
//! Safety: every `unsafe` block is documented; all arithmetic is bounds- and
//! overflow-checked; OOM is a defined `None`/error, never a silent failure or
//! fake success.
//!
//! Owner: Glacier Kernel maintainer
//! Dependencies: `core`, `glacier-boot` (`MemoryRegion`, `MemoryRegionKind`),
//! `crate::arch` (invlpg/CR3 helpers), `crate::asm` (page-table helpers if any)
//! Tests: host unit tests (pure logic) + QEMU/OVMF runtime tests
//! (alloc/free/OOM/map/unmap/permissions).

#![allow(dead_code)] // Fusion 2.0.0 bring-up; modules are wired incrementally.

mod heap;
mod pmm;
pub mod vmm;

pub use heap::{HeapError, init_heap};
pub use pmm::{PhysAddr, PhysFrame, PmmError, pmm_alloc_frame, pmm_dealloc_frame, pmm_init};
pub use vmm::{VmmError, vmm_init, vmm_map_page, vmm_unmap_page};

use glacier_boot::multiboot2::MemoryRegion;

/// Combined memory-subsystem error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryError {
    Pmm(PmmError),
    Vmm(VmmError),
    HeapNotInitialized,
}

impl From<PmmError> for MemoryError {
    fn from(e: PmmError) -> Self {
        Self::Pmm(e)
    }
}

impl From<VmmError> for MemoryError {
    fn from(e: VmmError) -> Self {
        Self::Vmm(e)
    }
}

impl From<HeapError> for MemoryError {
    fn from(e: HeapError) -> Self {
        match e {
            HeapError::NotInitialized => Self::HeapNotInitialized,
            _ => Self::Vmm(VmmError::NoMemory), // heap errors are OOM-class
        }
    }
}

/// Initialize the full memory subsystem: PMM, VMM, then kernel heap.
///
/// `regions` are the normalized Multiboot2 memory regions (usable RAM first).
/// `reserved_end` is the physical address one-past-the-end of all kernel-reserved
/// memory (image, bootstrap page tables, stacks).
///
/// Returns an error if the memory map is unusable, the bitmap cannot be placed,
/// or page-table allocation fails. On error the kernel must halt controlled.
///
/// # Safety
/// Caller guarantees `regions` describe the real firmware memory map and that
/// `reserved_end` is below 4 GiB (readable via the bootstrap identity map).
pub unsafe fn memory_init(regions: &[MemoryRegion], reserved_end: u64) -> Result<(), MemoryError> {
    // 1. PMM: bitmap placed in reserved frames; kernel+bootstrap reserved.
    unsafe { pmm_init(regions, reserved_end)? };

    // 2. VMM: build kernel page tables from reserved mappings; switch CR3.
    unsafe { vmm_init()? };

    // 3. Heap: carve heap pages from PMM/VMM, link free list.
    unsafe { init_heap()? };

    Ok(())
}
