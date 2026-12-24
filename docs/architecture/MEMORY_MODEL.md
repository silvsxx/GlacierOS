# Glacier Kernel — Memory Model

- **Status:** DESIGNED (terminology and contracts); no memory-management
  subsystem exists yet. Fusion 1.0.0 provides only temporary bootstrap page
  tables (4 GiB identity map) and a host-tested memory-map summary; PMM/VMM/heap
  implementation begins in Fusion 2.0.0.
- **Releases:** 0.0.0 (design), Fusion 2.0.0 (implementation planned)
- **Related requirements:** see `GLK-MM-*` in `docs/requirements/TRACEABILITY.md`
  (planned identifiers) and test cases `MM-*` in `docs/testing/TEST_MATRIX.md`.

## 1. Terminology (normative)

Never use "address" alone when the address space matters. Always qualify:

| Term | Definition |
|---|---|
| Virtual address | Address in a CPU paging context (CR3 address space), used by instructions |
| Physical address | Address on the physical memory bus as seen with paging off, used by page tables and PTE entries |
| Bus/device address | Address a device (DMA engine) sees; equals physical only when explicitly stated/configured |
| Frame | Aligned physical memory unit (x86_64 base page = 4 KiB) managed by the physical allocator |
| Page | Virtual memory unit mapped by page-table entries (4 KiB base page; large pages only with justification) |
| Region | Contiguous range `[base, base+length)` in a defined address space; length may be zero only if explicitly allowed by the API |
| Mapping | Relationship virtual page → physical frame with permissions and cache attributes |
| Reservation | Range excluded from allocation (kernel image, boot info, modules, firmware/ACPI, MMIO, framebuffer, page tables) |
| Owner | Entity responsible for a frame/reservation/resource lifetime |
| Permissions | Read/write/execute/supervisor-user attributes of a mapping |
| Cache attributes | Memory type applied to a mapping (e.g. write-back RAM vs uncacheable device memory); policy finalized with HAL/VMM in Epoch 0.4.0/0.5.0 |

## 2. Layers and dependencies

```text
Boot Memory (capture + normalize Multiboot2 memory map)
        |
Physical Memory Manager (frame allocation/free)
        |
Virtual Memory Manager (page tables, map/unmap, permissions, address spaces)
        |
Kernel Heap (validated after PMM + VMM)
        |
DMA contract (device-visible buffers; requires IOMMU or explicit constraints)
```

Order is mandatory: heap only after physical+virtual memory are reliable; DMA
never assumes arbitrary virtual addresses are device-accessible.

### 2.1 Boot memory

- Capture the Multiboot2 memory map tag (type 6) with full validation: size,
  entry size (multiple of 8, at least 24 bytes), reserved fields ignored,
  entry count bounds, overflow, termination.
- Normalize into an internal region list with explicit types and provenance
  (bootloader/firmware-distinguished): usable RAM (type 1), ACPI-reclaimable
  (type 3), reserved/preserve-on-hibernation (type 4), defective (type 5),
  everything else reserved.
- The map lists all standard RAM **including** regions occupied by the kernel,
  boot info, modules and page tables; the kernel must explicitly reserve those
  before the allocator can hand out frames.
- Handle overlaps deterministically, reject/ignore truncated or out-of-range
  entries, detect overflow on `base + length`.
- MultiBoot2 boot information and tag memory is a reservation until parsed and
  copied; never overwrite it prematurely.

### 2.2 Physical Memory Manager (PMM)

- Frame size: 4 KiB base frame; alignment parameter made explicit for larger
  alignment requests.
- Initial algorithm candidate: simple bitmap frame allocator (one bit per
  frame) over normalized usable regions minus reservations. Alternative
  (buddy allocator, free-list) is deferred until a baseline benchmark/need
  exists; the choice will be recorded in an ADR in Epoch 0.4.0 before coding.
- API must support: reserve range, allocate frame(s) with alignment, free,
  query counters (free/used/reserved), OOM as a defined error.
- Invariants: never allocate a reserved frame; never allocate outside usable
  RAM; double free and free-of-reserved are detected (at least in debug/test
  builds) and rejected; alignment validated; frame counts consistent.
- Diagnostics: free/used/reserved counters and fragmentation info.

### 2.3 Virtual Memory Manager (VMM)

- Explicit x86_64 4-level page tables (PML4 → PDPT → PD → PT); large pages
  2 MiB/1 GiB only when justified and tested.
- Canonical address validation; reject non-canonical, overflowed, misaligned
  and cross-boundary ranges that are not page-aligned.
- Map/unmap/protect primitives with explicit permissions (supervisor/user,
  read/write, NX when CPUID reports it) and cache attributes.
- Every mapping call documents: source frame ownership, target virtual range,
  length, alignment, permissions, cache attributes, ownership after mapping,
  failure behavior (rollback of partial page-table allocations), TLB
  invalidation requirement.
- TLB invalidation is mandatory after changing any active mapping; SMP
  shootdown arrives with SMP (Epoch 0.7.0).
- W^X where viable; user pages not executable by default without explicit
  need; kernel memory never exposed to user mappings.
- Address spaces and kernel/user separation are designed in Epoch 0.8.0 on top
  of these primitives.

### 2.4 Kernel heap

- Only after PMM + VMM are tested.
- Small explicit API; explicit alignment; min/max size; overflow rejection;
  OOM is a defined error/diagnostic; zeroing policy for sensitive allocations;
  allocation allowed only in documented contexts (forbidden in interrupt
  context unless a specific safe path exists).
- Algorithm selection deferred to an ADR with requirements comparison in
  Epoch 0.4.0; start with the simplest auditable design, then measure.
- Tests: small/large allocation, alignment, free, fragmentation, repetition,
  OOM, size overflow, guarded use-after-free/double-free in instrumented test
  builds.

### 2.5 DMA

- Distinguish virtual, physical and device/bus addresses everywhere.
- No DMA support is claimed while the platform mechanism is absent; identity
  mapping is an explicit configuration, never an assumption.
- IOMMU support is only claimed after integration and testing.
- Buffers: ownership, lifetime (must remain valid for entire I/O), alignment,
  device addressing limits, cache coherency policy documented per device.
- `memory/dma/` will not be created until a real consumer exists (Epoch 0.9.0
  at the earliest).

## 3. Mapping contract (template for every map API)

```text
Name:
Source frame:      who allocates/owns the physical frame and when it is freed
Target virtual:    address space + range
Length/alignment:  page-aligned; overflow-checked
Permissions:       S/U, R/W, X (NX), cache attributes
Ownership after:   caller/VM retains ownership of frame? unmapped on free?
Failure behavior:  no partial mapping; page-table allocation rolled back
TLB:               required invalidation scope
Preconditions:     physical memory manager state, page-table availability
```

## 4. Required test areas (Epoch 0.4.0; all NOT RUN in 0.0.0)

Host-testable pure logic: memory-map normalization (overlap, holes, overflow,
empty map, reserved removal), alignment/range arithmetic, allocator invariants
with synthetic maps.

QEMU-only: page permissions (read-only, NX), TLB behavior, kernel/user
boundary, guard pages, page-table allocation failure rollback.

## 5. Open decisions

- PMM initial algorithm: bitmap vs free-list (recommend bitmap first; ADR in
  0.4.0).
- Heap algorithm and OOM policy (ADR in 0.4.0).
- Cache-attribute policy for MMIO vs RAM (with HAL, Epoch 0.5.0).
- TLB shootdown protocol for SMP (with SMP, Epoch 0.7.0).
