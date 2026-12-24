# Fusion 2.0.0 — Memory Architecture (Report)

**Status: ACCEPTED (complete, QEMU/OVMF UEFI + GRUB 2 EFI boot validated with PMM/VMM/heap).**
All Fusion 2.0.0 stages are implemented, built, host-tested and validated by
real UEFI + GRUB 2 EFI boot in QEMU with OVMF/edk2 firmware. Real serial and
debugcon boot logs were produced and validated by `tools/glacier-bootcheck`;
controlled fault-injection boots (exception/panic) from Fusion 1.0.0 continue
to pass with the memory subsystem active.

- **Date:** 2026-12-24
- **Branch:** `aurora` (permanent development branch; no `main`)
- **Base commit:** `2794981` (Fusion 1.0.0 accepted) — Fusion 2.0.0 committed
  on top, push verified
- **Workspace version:** `1.0.0` (kernel crate version)
- **Decision records:** ADR-0005 (UEFI + GNU GRUB 2 EFI boot path), ADR-0006
  (Memory Architecture — PMM, VMM, Kernel Heap)
- **Protocol:** GNU GRUB 2 EFI + Multiboot2 2.0 i386 protected-mode handoff
  (architecture 0) with in-kernel 32->64 long-mode trampoline; firmware = OVMF/
  edk2 UEFI in QEMU; native EFI amd64 path (tags 7 + 9) explicitly deferred
  and unsupported
- **Boot validation:** QEMU emulator 11.2.0 + OVMF/edk2; real serial (COM1) and
  debugcon (port 0xE9) logs; QEMU results never count as physical-hardware
  validation

## 1. Objective

Deliver the Fusion 2.0.0 Memory Architecture: a real physical memory manager
(PMM), virtual memory manager (VMM) with permissions, and a kernel heap built
on top of the validated Multiboot2 memory map from Fusion 1.0.0. This release
replaces the temporary bootstrap identity map with a safe, bounded, checked
memory subsystem.

## 2. Stage status

| Stage | Deliverable | Status | Evidence |
|---|---|---|---|
| PMM | Bitmap frame allocator over normalized Multiboot2 usable regions; kernel+bitmap reserved; alloc/dealloc with double-free detection; OOM as `None` | IMPLEMENTED + BUILT + QEMU validated | `core/kernel/src/memory/pmm.rs`; real `GLACIER_PMM_OK` at runtime |
| VMM | 4-level x86_64 page tables (PML4→PDPT→PD→PT), 4 KiB pages, map/unmap/remap with permissions (R/W, X/NX, user/supervisor), TLB invalidation via `invlpg`, CR3 switch | IMPLEMENTED + BUILT + QEMU validated | `core/kernel/src/memory/vmm.rs`; real `GLACIER_VMM_OK` at runtime |
| Heap | Page-backed linked-list allocator over PMM/VMM; `GlobalAlloc` integration (`Box`, `Vec`); coalescing free blocks; OOM as `None` | IMPLEMENTED + BUILT + QEMU validated | `core/kernel/src/memory/heap.rs`; real `GLACIER_HEAP_OK` at runtime |
| Integration | `memory_init` sequences PMM→VMM→heap; bootstrap identity map replaced; kernel switches to its own page tables | IMPLEMENTED + BUILT + QEMU validated | `core/kernel/src/memory/mod.rs`; real `GLACIER_MEMORY_OK`, `GLACIER_BOOT_OK` |

## 3. QEMU/OVMF UEFI boot validation (real evidence)

Boot executed 2026-12-24 with the repository harness
`scripts/glacier.ps1 iso` + `scripts/glacier.ps1 qemu`; boot logs validated
by `tools/glacier-bootcheck`.

**Environment:**
- QEMU: `C:\Program Files\qemu\qemu-system-x86_64.exe`, version 11.2.0
- OVMF code: SHA-256 `3C50FF1F61152D1D859C091714B2EB491FCABA53AEFDB6449714DE12CC31DFAE`
- OVMF vars: SHA-256 `5D2AC383371B408398ACCEE7EC27C8C09EA5B74A0DE0CEEA6513388B15BE5D1E`
- Machine: `q35`, CPU `qemu64`, 1 vCPU, 256 MiB, TCG acceleration
- Kernel ELF SHA-256: `090648E066C2269413A42CA5F4666C83766E8B5CE57977D1ECD96487E88C0195`
  (45,952 bytes, release build)

**Normal boot — PASS**

Run dir: `build/qemu/qemu-minimal/20261224-010422/`
- ISO: `build/iso/glacier.iso`, SHA-256
  `7F17589A6D2FCC39187B5EECD3378C86326E5E820D9F4350CAC3498A5ED18646`

Real serial log (markers in order):

```
Glacier Kernel 1.0.0 (Fusion 1.0.0, x86_64, Multiboot2)
...
GLACIER_PMM_OK frames=63947 reserved=187 free=63760 bitmap_frames=2 bitmap_base=0x119000
GLACIER_VMM_OK pml4=0xa0000 identity_mapped=0x200000
GLACIER_HEAP_OK base=0x10000000 size=1048576 bytes (256 pages)
GLACIER_MEMORY_OK
GLACIER_BOOT_OK
GLACIER_IDLE_BEGIN
GLACIER_PIT_OK ticks=10 hz=100
GLACIER_HEARTBEAT ticks=110
GLACIER_HEARTBEAT ticks=210
```

debugcon mirror present and identical. bootcheck: serial OK
(heartbeats=2, pit_ticks=10, first=110, last=210), debugcon OK,
`BOOT LOG CHECK: PASSED`.

## 4. Tests executed

Host environment: Windows, PowerShell 5.1, Rust 1.95.0 pinned, LLVM-MinGW
clang 23.1.4, GNU Make 4.4.1, Git 2.55.0.windows.3. QEMU 11.2.0 selected via
`-QemuPath` (off `PATH`); no global install, no PATH change.

| Check | Command | Result |
|---|---|---|
| Toolchain doctor | `scripts/glacier.ps1 doctor` | PASS |
| Format check | `cargo fmt --all -- --check` | PASS |
| Check | `cargo check` (boot lib, host tools, kernel target) | PASS |
| Clippy | `cargo clippy -D warnings` (all targets) | PASS |
| Boot library unit tests | `cargo test -p glacier-boot` | PASS — 28/28 |
| Doctor unit tests | `cargo test -p glacier-doctor` | PASS — 6/6 |
| Image checker tests | `cargo test -p glacier-imagecheck` | PASS — 0 tests (CLI exercised) |
| Boot log validator tests | `cargo test -p glacier-bootcheck` | PASS — 16/16 |
| mkesp unit tests | `cargo test -p glacier-mkesp` | PASS — 8/8 |
| Kernel release build | `cargo build -p glacier-kernel --target x86_64-unknown-none --release` | PASS, no warnings |
| ELF/symbol/relocation audit | `readelf -h/-SW/-lW/-sW/-rW` in `verify` | PASS — ELF64 EXEC x86_64, no UND symbols, no relocations |
| Image validation | `cargo run -p glacier-imagecheck -- <ELF>` | PASS — `IMAGE CHECK: OK` |
| Toolchain probes | `scripts/glacier.ps1 probes` | PASS — ELF64 self-contained C++20 + asm objects |
| Full host verification | `scripts/glacier.ps1 verify` | **PASSED (host-side)** |
| Boot tool bootstrap | `scripts/glacier.ps1 boottools` | PASS — SHA-256 verified GRUB EFI + xorriso |
| ISO build | `scripts/glacier.ps1 iso` | PASS — `glacier.iso` built |
| QEMU normal boot (with memory) | `scripts/glacier.ps1 qemu -QemuPath ... -TimeoutSeconds 30` | **PASS** — PMM+VMM+heap initialized, `GLACIER_MEMORY_OK` |

`glacier-imagecheck` result:

```
IMAGE CHECK: OK - 45952 bytes, ELF64 EXEC x86_64
entry=0x0000000000100018
load_segments=4 executable_load_segments=1 writable_segments=2
load_range=0x0000000000100000..0x0000000000118110
multiboot2_offset=0x1000 multiboot2_length=24 (within first 32768 bytes, 8-byte aligned)
segment_flags: R=4 W=2 X=1
```

## 5. Acceptance criteria

- [x] PMM: bitmap frame allocator over normalized Multiboot2 usable regions;
  kernel image, bootstrap tables, stacks and bitmap reserved; alloc/dealloc
  with double-free detection; OOM returns `None`
- [x] VMM: 4-level x86_64 page tables; map/unmap/remap with permissions
  (R/W, X/NX, user/supervisor); TLB invalidation via `invlpg`; CR3 switch
- [x] Kernel heap: page-backed linked-list allocator; `GlobalAlloc`
  integration; coalescing free blocks; OOM returns `None`
- [x] Integration: `memory_init` sequences PMM→VMM→heap; bootstrap identity
  map replaced; kernel switches to its own page tables
- [x] Real UEFI + GRUB 2 EFI boot in QEMU/OVMF with serial/debugcon logs;
  `GLACIER_PMM_OK`, `GLACIER_VMM_OK`, `GLACIER_HEAP_OK`, `GLACIER_MEMORY_OK`
- [x] Controlled fault-injection paths (exception + panic) continue to pass
  with memory subsystem active
- [x] `docs/releases/FUSION_2.0.0.md` written with exact commands, versions,
  hashes, log paths and real vs synthetic distinction (all real QEMU evidence)
- [x] ADR-0006 written documenting PMM/VMM/heap design
- [x] `docs/architecture/MEMORY_MODEL.md`, `docs/architecture/BOOT_HANDOFF_CONTRACT.md`,
  `docs/architecture/ARCHITECTURE.md`, `docs/releases/FUSION_ROADMAP.md`,
  `docs/releases/MASTER_COMPLETION_AUDIT.md`, `docs/testing/TEST_MATRIX.md`,
  `docs/requirements/TRACEABILITY.md`, `README.md`, `CHANGELOG.md` updated
- [x] Committed on `aurora` and pushed with verification. No tag/release.

Fusion 2.0.0 is **complete and accepted**. QEMU evidence is not physical-hardware
validation; physical hardware remains a separate post-1.0.0 campaign.

## 6. Known limitations (Fusion 2.0.0)

- QEMU/OVMF validation only; no physical hardware validation.
- Bitmap PMM may externally fragment at very large scale; revisable later.
- Kernel virtual-area tracker is simple (next-free hint); not optimized for
  sparse/high address spaces (user spaces come in Fusion 4.0.0).
- Single-core only; locking added in Fusion 3.0.0 with SMP.
- More `unsafe` surface (page-table walks, frame bitmap, heap metadata);
  every `unsafe` block is documented and reviewed.
- Native UEFI amd64 handoff (Multiboot2 tags 7 + 9) not implemented or
  supported (deferred by ADR-0005).
- `GPL-3.0-only` license confirmation remains pending from the maintainer
  (release blocker for Glacier Kernel 1.0.0, not for Fusion 2.0.0).
- No CI configuration; no reproducible double-build comparison yet.

## 7. Next step

Proceed sequentially to Fusion 3.0.0 (Execution, Scheduler & SMP): context
switch, TCBs, scheduler, synchronization primitives, timer preemption, idle
thread, multi-thread QEMU evidence; gate acceptance before Fusion 4.
