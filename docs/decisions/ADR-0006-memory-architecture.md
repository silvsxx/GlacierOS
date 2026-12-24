# ADR-0006: Memory Architecture — PMM, VMM, Kernel Heap (Fusion 2.0.0)

- **Status:** Accepted (Fusion 2.0.0)
- **Date:** 2026-12-24
- **Branch:** `aurora` (permanent development branch)
- **Depends on:** Fusion 1.0.0 (accepted; Multiboot2 memory map tag available at boot)
- **Related:** `docs/architecture/MEMORY_MODEL.md`, `docs/releases/FUSION_ROADMAP.md`, `core/kernel/src/memory/`

## Context

Fusion 1.0.0 provides only temporary bootstrap page tables: a fixed 4 GiB identity
map with 2 MiB supervisor/writable/executable pages, no NX, no permission
separation, no stack guard, and no allocator. It must be replaced by a real
memory subsystem before any heap, threads, processes, or drivers can exist.

Fusion 1.0.0 already parses and normalizes the Multiboot2 memory map
(`lib/glacier-boot/src/multiboot2.rs`, `MemoryMap`, `MemoryRegion`,
`MemorySummary`, 27 host tests). The normalized regions describe usable RAM,
ACPI-reclaimable memory, hibernation reserves, defective RAM and reserved
regions, with checked arithmetic and bounded capacity. Fusion 2.0.0 builds the
PMM/VMM/heap on top of this normalized map.

## Decision

### 1. Physical Memory Manager (PMM)

- **Frame size:** 4 KiB (matches the x86_64 base page size; huge pages are not
  used in Fusion 2.0.0).
- **Backing data structure:** a bitmap over physical frames. One bit per frame:
  `0` = free, `1` = allocated/reserved. The bitmap itself lives in reserved
  physical memory taken from the first usable region(s) of the normalized map.
- **Source of truth:** the normalized Multiboot2 memory map captured at boot.
  Type 1 (available RAM) entries are the PMM's pool; all other types remain
  reserved and are never handed out.
- **Kernel reservation:** the kernel image, bootstrap page tables, stacks and
  the PMM bitmap itself are reserved from usable RAM before the pool is
  exposed, so the PMM never hands out memory the kernel is already using.
- **API:** `pmm_alloc_frame() -> Option<PhysAddr>` and
  `pmm_dealloc_frame(frame: PhysAddr)`. Allocation searches for a free bit and
  marks it allocated; deallocation clears the bit. No fragmentation compaction
  (not needed at this scale). Out-of-memory returns `None` (no panic, no silent
  failure).
- **Safety:** all frame arithmetic is checked for overflow; frame indices are
  bounded by the bitmap capacity; double-free is detected and rejected.
- **Concurrency:** single-core in Fusion 2.0.0; no locking. Locking is added
  in Fusion 3.0.0 with SMP.

### 2. Virtual Memory Manager (VMM)

- **Page table format:** 4-level x86_64 page tables (PML4 -> PDPT -> PD -> PT)
  with 4 KiB pages and 512 entries per table. Huge pages are not used.
- **Address space:** each address space owns a PML4 page. The kernel address
  space is the primary one; user address spaces are deferred to Fusion 4.0.0.
- **Page-table allocation:** page-table pages are allocated from the PMM, so
  page-table growth is bounded by available physical memory and failures are
  reported as `None`/errors (no silent fallback).
- **Permissions:** each mapping carries `Readable`, `Writable`, `Executable`,
  `User` (ring 3) and `NoExecute` bits. The default kernel mapping is
  supervisor-only, read/write, non-executable for data and executable for code
  where the policy permits. W^X is enforced where the policy is known at map
  time; the bootstrap identity map's executable pages are replaced as the VMM
  takes over.
- **Mappings:** `vmm_map_page(vaddr, paddr, flags)`, `vmm_unmap_page(vaddr)`,
  `vmm_remap_page(vaddr, paddr, flags)`. Virtual addresses are allocated by a
  simple kernel virtual-area tracker (next-free hint with bounds checking).
- **TLB invalidation:** `invlpg` after every unmap/remap. No PCID/invpcid in
  Fusion 2.0.0.
- **Identity map:** the bootstrap identity map remains active until the VMM
  page tables are installed, at which point the kernel switches to its own
  address space. The old bootstrap tables are reclaimed by the PMM.
- **Safety:** virtual/physical addresses are validated for alignment and
  canonical form; page-table walks use checked indexing; no null-page mapping.

### 3. Kernel Heap

- **Bootstrap:** before the heap exists, the kernel uses stack-only allocation
  and fixed `.bss`/static objects (as in Fusion 1.0.0).
- **Heap implementation:** a page-backed linked-list allocator over frames
  obtained from the PMM and mapped through the VMM. Allocation splits pages
  into size-classed blocks; deallocation coalesces adjacent free blocks.
- **Rust `alloc` integration:** once the heap is initialized, a
  `GlobalAlloc` implementation bridges the heap to `core::alloc::Allocator`
  so `Box`, `Vec`, `String` and `try_collect` can be used in the kernel.
  `alloc` is initialized exactly once at the end of Fusion 2.0.0 bring-up,
  after PMM and VMM are proven in QEMU. No `std` and no external crates.
- **OOM:** heap exhaustion returns `None` from the allocator (propagated as
  Rust `AllocErr`); no panic, no infinite retry.

### 4. Initialization order

```
Fusion 1.0.0 done
  -> capture normalized Multiboot2 memory map (already parsed)
  -> PMM: reserve kernel image/tables/stacks/bitmap, build free frame pool
  -> VMM: build kernel page tables, switch from bootstrap identity map
  -> Kernel heap: carve heap pages from PMM/VMM, link free list
  -> alloc::GlobalAlloc initialization
  -> memory stress tests in QEMU (alloc/free, OOM, double-free, map/unmap,
     permission faults)
```

### 5. What is explicitly out of scope for Fusion 2.0.0

- User address spaces / Ring 3 (Fusion 4.0.0).
- SMP / per-CPU page-table switching (Fusion 3.0.0).
- ACPI AML parsing / full ACPI (Fusion 4.0.0; RSDP presence is only logged).
- DMA/APIC/IOAPIC/HPET (Fusion 4.0.0 / 6.0.0).
- Filesystems, block devices, networking (later milestones).

## Alternatives considered

1. **Buddy allocator for the PMM.** Simpler to implement a bitmap first; a
   buddy allocator can replace it later if external fragmentation becomes a
   real problem. Rejected as premature optimization.
2. **Huge pages (2 MiB) throughout.** The bootstrap already uses them, but the
   VMM needs 4 KiB granularity for permission separation and future user
   spaces. Huge pages are deferred.
3. **Bump allocator for the heap.** Cannot free/reuse memory, which breaks
   driver and subsystem lifecycles. Rejected; linked-list with coalescing is
   chosen.
4. **Immediate `alloc` integration before VMM.** Unsafe: `alloc` needs mapped
   heap pages. Rejected; `alloc` is initialized after PMM+VMM are validated.

## Consequences

### Positive

- Real physical/virtual memory management with permissions, replacing the
  unsafe bootstrap identity map.
- Bounded, checked arithmetic everywhere; no silent failures, no hardcoded
  allocator, no fake success.
- Memory map comes from actual firmware (Multiboot2 via GRUB), not invented
  values.
- Foundation for heap-dependent subsystems (threads, drivers, filesystems).

### Negative / risks

- Bitmap PMM may externally fragment at very large scale; acceptable for
  Fusion 2.0.0 and revisable later.
- Kernel virtual-area tracker is simple (next-free hint); not optimized for
  sparse/high address spaces (user spaces come in Fusion 4.0.0).
- Single-core only; locking added later.
- More `unsafe` surface (page-table walks, frame bitmap, heap metadata);
  every `unsafe` block is documented and reviewed.

## References

- Multiboot2 Specification 2.0 (GNU GRUB), sections 3.6 (memory map tag) and
  3.6.8 (region types): <https://www.gnu.org/software/grub/manual/multiboot2/multiboot.html>
- `docs/architecture/MEMORY_MODEL.md` (memory terminology and invariants)
- `docs/architecture/BOOT_HANDOFF_CONTRACT.md` (boot info lifetime rules)
- `lib/glacier-boot/src/multiboot2.rs` (validated parser + normalization)
- `core/kernel/src/memory/` (PMM/VMM/heap implementation, Fusion 2.0.0)
- `docs/releases/FUSION_2.0.0.md` (Fusion 2.0.0 report with QEMU evidence)
