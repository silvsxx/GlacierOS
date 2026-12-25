# Glacier Kernel — Fusion Roadmap

- **Status:** Active development roadmap for the Fusion series.
- **Branch:** `aurora` is the permanent development branch until the public
  GlacierOS launch. It is never renamed, never split into `fusion/x.y.z`
  branches, and never merged into any other branch without explicit launch
  authorization.
- **Release authority:** the maintainer authorizes every release and tag. No tag
  is created automatically by a build, script or milestone completion.
- **Related:** `ROADMAP.md` (historic Epoch plan and status vocabulary),
  `VERSIONING.md`, `PATCH_POLICY.md`, `docs/releases/FUSION_1.0.0.md`.

## 1. Fusion milestones

| Version | Title | Scope | Status |
|---|---|---|---|
| **1.0.0** | Boot & CPU Foundation | Real x86_64 Multiboot2 kernel image; 32-to-64-bit entry trampoline; validated boot-info parser; early serial/debugcon logging; panic; CPUID policy; GDT/TSS/IDT; exceptions; PIC/PIT baseline; controlled idle | **ACCEPTED** — implemented, built, host-tested and QEMU/OVMF UEFI + GRUB 2 EFI boot validated; real serial/debugcon logs with all Fusion 1 markers, advancing PIT heartbeats, and controlled exception/panic fault-injection boots; see `docs/releases/FUSION_1.0.0.md` |
| **2.0.0** | Memory | Physical frame allocator (PMM), virtual memory manager (VMM) with permissions, kernel heap, reservations from the Multiboot2 memory map, OOM and fault handling | **ACCEPTED** — implemented, built, host-tested and QEMU/OVMF UEFI + GRUB 2 EFI boot validated with PMM/VMM/heap active; real serial/debugcon logs with `GLACIER_PMM_OK`, `GLACIER_VMM_OK`, `GLACIER_HEAP_OK`, `GLACIER_MEMORY_OK`; see `docs/releases/FUSION_2.0.0.md` |
| **3.0.0** | Execution, Scheduler & SMP | Thread model, kernel stacks, context switching, scheduler, synchronization primitives, per-CPU data, AP startup and SMP coordination | **ACCEPTED** — implemented, built, host-tested and QEMU/OVMF UEFI + GRUB 2 EFI boot validated with scheduler/threads active; real serial/debugcon logs with `GLACIER_SCHED_OK`, `GLACIER_SCHED_THREAD_OK`, `GLACIER_MEMORY_OK`; see `docs/releases/FUSION_3.0.0.md` |
| **4.0.0** | Isolation, Processes & Hardware | Ring 3, user address spaces, syscalls, validated ELF loading, process model, HAL/ACPI/PCI discovery, device model and driver framework, storage/block foundation | **ACCEPTED** — implemented, built, host-tested and QEMU/OVMF UEFI + GRUB 2 EFI boot validated; GLFS filesystem, syscall infrastructure, device driver framework (block, console), process manager, static TCB pool; real serial/debugcon logs with `GLACIER_SCHED_OK`, `GLACIER_SCHED_THREAD_OK`, `GLACIER_GLFS_INIT_OK`, `GLACIER_DRIVER_INIT_OK`, `GLACIER_PROCESS_INIT_OK` markers; see `docs/releases/FUSION_4.0.0.md` |
| **5.0.0** | Integration, Storage & Stabilization | Subsystem integration, storage stack, regression/QEMU matrix, stability, audits, performance baseline and release-candidate hardening | **ACCEPTED** — GLFS kernel integration, bitmap block manager, journaling framework, ext2 read-only reader, serial console driver, RAM disk device, process manager with process states and priorities; built host-tested and QEMU/OVMF UEFI + GRUB 2 EFI boot validated; see `docs/releases/FUSION_5.0.0.md` |
| **6.0.0** | Execution, Scheduler & SMP Context Switch | Real context switch assembly (register save/restore), TCB pool extended to 64 slots, full syscall implementation (GLFS read/write, get_ticks, get_pid, exit, yield), kernel QEMU validation | **ACCEPTED** — context_switch assembly implemented (save/restore callee-saved registers), TCB pool 8→64 slots, syscalls functional (read/write to GLFS block device), QEMU/OVMF UEFI boot validated with real serial/debugcon logs; see `docs/releases/FUSION_6.0.0.md` |

Fusion milestones are sequential. A later milestone is not started before the
previous milestone's acceptance evidence is recorded and its blockers are
resolved or explicitly waived by the maintainer.

## 2. Patch and minor releases

Versions follow `MAJOR.MINOR.PATCH`:

- **MAJOR** selects the Fusion milestone (`1` Boot & CPU, `2` Memory, `3`
  Execution/Scheduler/SMP, `4` Isolation/Processes/Hardware, `5`
  Integration/Storage/Stabilization).
- **MINOR** is reserved for backward-compatible additions within a Fusion line
  when the maintainer authorizes them.
- **PATCH** is for corrections that do not change architecture or public
  contracts. See `PATCH_POLICY.md`.

The workspace version is the single source of truth (`Cargo.toml`
`[workspace.package].version`); the kernel exposes it as `KERNEL_VERSION`.

## 3. Fusion 1.0.0 scope (current)

Required stages:

- **A** — ELF64 linker script and loadable kernel image at 1 MiB.
- **B** — Multiboot2 header in the first 32 KiB, 8-byte aligned, arch 0.
- **C** — 32-bit protected-mode entry and long-mode trampoline with temporary
  bootstrap page tables.
- **D** — Validated Multiboot2 boot-info parser with host unit tests, tag
  boundary checks, malformed-input rejection and memory-map normalization
  summary.
- **E** — Early serial (COM1) and QEMU debugcon (`0xE9`) logging.
- **F** — Minimal panic handler that logs and halts.
- **G** — CPUID feature policy, runtime GDT, TSS, IDT and fatal exception
  diagnostics.
- **H** — Legacy 8259 PIC remap and PIT channel 0 baseline timer.
- **I** — Distinguishable controlled idle loop driven by `hlt` and PIT ticks.

Explicitly out of scope for Fusion 1.0.0: PMM, VMM, heap, DMA, scheduler, SMP,
user mode, syscalls, storage, UEFI, graphics drivers. Bootstrap page tables are
temporary only and are not a memory subsystem.

**Blocking dependency:** `grub-mkrescue`, `grub-file` and `xorriso` are absent
on the development host; QEMU 11.2.0 exists at `C:\Program Files\qemu\` but is
not on `PATH` and cannot load a Multiboot2 ELF via `-kernel`. The GRUB config,
ISO/QEMU harness and boot-log validator are prepared and host-tested. Host-side
validation does not substitute for a real GRUB/Multiboot2 boot in QEMU; Fusion
1.0.0 is not complete until that run is recorded with serial/debugcon evidence.

## 4. Relationship to the original Epoch roadmap

The original `ROADMAP.md` IN PROGRESS Epoch 0.1.0 through 0.9.x and Kernel 1.0.0.
The Fusion series reorganizes the same engineering scope into five larger
milestones without discarding any requirement:

| Original Epoch | Fusion line |
|---|---|
| 0.1.0 Boot, 0.2.0 CPU, 0.3.0 Interrupts/time | Fusion 1.0.0 |
| 0.4.0 Memory architecture | Fusion 2.0.0 |
| 0.7.0 Scheduler/SMP | Fusion 3.0.0 |
| 0.5.0 HAL/discovery, 0.6.0 Device model, 0.8.0 Processes/syscalls, 0.9.0 Storage | Fusion 4.0.0 |
| 0.9.x Stabilization and 1.0.0 release hardening | Fusion 5.0.0 |

`ROADMAP.md` remains the status vocabulary reference and historical plan;
`docs/releases/FUSION_ROADMAP.md` is authoritative for Fusion release scope.

## 5. Evidence rules

- Host tests and build checks are recorded as host/build evidence only; they
  never count as boot validation.
- QEMU validation is recorded with the exact command, tool versions, ELF/ISO
  SHA-256 hashes, serial/debugcon log, timeout and result classification.
- QEMU results never count as physical-hardware validation.
- `NOT RUN`, `BLOCKED`, `INCOMPLETE` and `PARTIAL` are used honestly; no
  subsystem is claimed without implementation and executed tests.
