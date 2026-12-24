# Glacier Kernel Architecture

- **Status:** Baseline architecture — updated for Fusion 1.0.0 scope/status
- **Related ADRs:** ADR-0001 (kernel model), ADR-0002 (language boundaries),
  ADR-0003 (boot protocol, superseded in part by ADR-0005), ADR-0004
  (repository/build foundation), ADR-0005 (UEFI + GNU GRUB 2 EFI boot path)
- **Implementation status:** Fusion 1.0.0 Boot & CPU Foundation is implemented,
  built, host-tested and QEMU/OVMF UEFI + GRUB 2 EFI boot validated
  (`core/kernel` is a linked `no_std` ELF64 Multiboot2 kernel binary;
  `lib/glacier-boot` is a host-tested pure boot/CPU/ELF library;
  `tools/glacier-imagecheck` validates the image; GRUB config/ISO/QEMU harness
  and `glacier-bootcheck` added and validated against real QEMU logs). See
  `docs/releases/FUSION_1.0.0.md` and `docs/releases/FUSION_ROADMAP.md`. No
  memory manager, heap, scheduler, SMP, user mode, syscalls, drivers or storage
  exist yet.

## 1. Identity and scope

Glacier Kernel is an original, standalone kernel and the foundation of the
future GlacierOS. It is **not** Linux, not a Linux fork and incorporates no
Linux code. Linux documentation is used only as a conceptual reference for
subsystem organization, device model, configuration and build organization.

Kernel 1.0.0 scope covers: GRUB 2/Multiboot2 boot, x86_64 CPU foundation,
exceptions, interrupts/timers, physical/virtual memory, heap, HAL, hardware
discovery, device model, driver framework, scheduler/SMP, Ring 3, syscalls,
processes, minimal ELF loading, and block I/O foundations. Desktop, installer,
GLFS, full userland, network stack and VFS are out of scope.

## 2. Kernel model

Monolithic modular kernel (ADR-0001). Subsystems execute in Ring 0 but are
separated by source boundaries, explicit interfaces and dependency direction:

```text
User Mode (Epoch 0.8.0+)
       |
System Call Interface
       |
Kernel Core
       |
Generic Subsystems
       |
Hardware Abstraction Layer
       |
Architecture Implementation (arch/x86_64)
       |
Physical Hardware
```

Rules:

- `arch/` holds CPU-architecture-specific code only.
- Architecture-independent logic must not live in `arch/` and must not execute
  x86_64 instructions directly; it uses arch/HAL interfaces.
- Drivers use device-model, resource and subsystem APIs; the kernel core contains
  no board-, vendor- or controller-specific code.
- No dynamic kernel module loading requirement before 1.0.0.
- No generic abstraction without a real consumer; no empty placeholder folders.

## 3. Separation of concerns

| Layer | Meaning | Examples |
|---|---|---|
| CPU architecture | ISA-level behavior | x86_64 GDT/IDT, paging structures, context switch, CPUID |
| Firmware/platform | BIOS/ACPI/UEFI-provided environment | ACPI tables, firmware memory map |
| Bootloader | External loader | GNU GRUB 2 |
| Boot protocol | Handoff contract | Multiboot2 v2.0 (i386 protected-mode path first) |
| Test machine | Emulated environment | QEMU (first validation platform) |
| Kernel | Glacier Kernel | this project |

These layers have separate contracts; none implies support for another.

## 4. Languages and interop

Per ADR-0002:

- **Rust `no_std`** — primary language (`x86_64-unknown-none`, `core` only
  until the heap exists). `unsafe` is localized and documented.
- **C++20 freestanding** — only for justified specialized internal components
  with explicit C ABI boundary; no exceptions, RTTI, hosted headers, global
  constructors with side effects, `new`/`delete`, `thread_local`. Compiler:
  `clang++ --target=x86_64-unknown-none-elf` with the flags in
  `docs/architecture/BUILD_SYSTEM.md`.
- **Assembly x86_64** — only CPU/ABI-level operations (entry trampoline,
  GDT/IDT load, interrupt stubs, context switch, AP startup, idle).
- **Rust ↔ C++** — explicit C ABI, documented in `docs/architecture/ABI.md`.
  No shared symbol exists yet.

## 5. Error and panic model

- Error categories (Epoch 0.0.0 naming contract, to be mapped to concrete
  `enum`/integer codes in the epochs that implement them):
  invalid input; unsupported feature; resource unavailable; out of memory;
  timeout; device failure; permission denied; state conflict; internal
  invariant violation; fatal architecture fault.
- Recoverable failures preserve consistent state, release partial resources,
  report the caller and log context; no infinite retry loops; transient vs
  permanent failures are distinguished.
- Fatal failures stop the operation, capture minimal context and halt
  controlled; panic path avoids allocation and potentially held locks.
- Panic policy (minimal handler in Fusion 1.0.0): a panic is a
  test failure, never a success; secondary CPUs follow the global panic policy;
  QEMU tests classify panic, triple fault and timeout separately from valid
  idle.

## 6. Concurrency and ownership principles

- Every shared structure documents: owner, CPUs that may access it, whether it
  is reachable in interrupt context, required locks, lock ordering, lifetime,
  blocking behavior and failure behavior.
- No spinlock while sleeping; no blocking allocation in interrupt context; no
  arbitrary allocation inside interrupt handlers.
- SMP primitives are designed before enabling SMP (Epoch 0.7.0).
- Resource ownership is explicit; no driver may silently claim an MMIO range,
  I/O port range, IRQ or DMA region already in use.

## 7. Subsystem status matrix (Fusion 1.0.0)

| Subsystem | Status | Fusion line | Notes |
|---|---|---|---|
| Docs, ADRs, requirements, test matrix, Fusion policies | UPDATED / written (docs) | pre-Fusion + 1.0.0 | `EPOCH_0.0.0.md`, `FUSION_1.0.0.md`, `FUSION_ROADMAP.md`, `VERSIONING.md`, `PATCH_POLICY.md` |
| Build/verification foundation, toolchain doctor | IMPLEMENTED + BUILT + TESTED (host) | pre-Fusion + 1.0.0 | `verify` host pipeline passes; see `FUSION_1.0.0.md` |
| GRUB 2 + Multiboot2 boot | IMPLEMENTED + BUILT + host ELF/header validated; **QEMU/OVMF UEFI runtime validated** | 1.0.0 | `docs/releases/FUSION_1.0.0.md`; real serial/debugcon logs, advancing PIT heartbeats, exception/panic fault boots |
| Early boot/entry trampoline, serial log, panic | IMPLEMENTED + BUILT + QEMU/OVMF validated | 1.0.0 | long-mode trampoline, COM1 + debugcon, panic handler (fault-panic boot exercised), controlled idle |
| CPU foundation, GDT, TSS, IDT, exceptions | IMPLEMENTED + BUILT + QEMU/OVMF validated | 1.0.0 | CPUID policy, 48 IDT gates, fatal diagnostics with CR2; breakpoint self-test returned |
| Interrupt controller, timer | IMPLEMENTED + BUILT + QEMU/OVMF validated (PIC remap + PIT 100 Hz baseline) | 1.0.0 | legacy 8259 + PIT tick counter/heartbeat markers |
| Memory architecture (boot map summary, PMM, VMM, heap, DMA) | IMPLEMENTED + BUILT + QEMU/OVMF validated (PMM bitmap, VMM 4-level page tables with permissions, kernel heap + GlobalAlloc); DMA PLANNED | 2.0.0 | `docs/releases/FUSION_2.0.0.md`; real GLACIER_PMM/VMM/HEAP_OK markers in QEMU |
| HAL, ACPI, PCI, GHD | DESIGNED (concepts) | 4.0.0 | no code |
| Device model, driver framework, GDM | DESIGNED | 4.0.0 | no code |
| Threads, scheduler, sync, SMP | IMPLEMENTED + BUILT + QEMU/OVMF validated (TCBs, run queue, scheduler tick, idle thread, spinlock/mutex/wait queue); static TCB pool; context switch stub | 3.0.0 | `docs/releases/FUSION_3.0.0.md`; real GLACIER_SCHED_OK/SCHED_THREAD_OK markers in QEMU |
| Ring 3, processes, syscalls, ELF loader | PLANNED | 4.0.0 | no code |
| Block I/O foundations | PLANNED | 4.0.0 / 5.0.0 | no code |
| VFS, network stack, GLFS, desktop, userland | DEFERRED | post-1.0.0 | out of scope |

Status vocabulary is defined in `ROADMAP.md` (`PLANNED` … `HARDWARE-VALIDATED`).

## 8. Planned directory responsibilities

| Directory | Responsibility | First real content |
|---|---|---|
| `core/kernel/src/asm.rs` | Multiboot2 header, 32-bit entry, long-mode trampoline, ISR stubs, bootstrap page tables/stacks, linker.ld | Fusion 1.0.0 (implemented; runtime pending) |
| `core/kernel/src/{main,arch,serial}.rs` | init sequence, CPUID/GDT/TSS/IDT/PIC/PIT, fatal exceptions, serial/debugcon, panic, idle | Fusion 1.0.0 (implemented; runtime pending) |
| `lib/glacier-boot/` | validated Multiboot2 parser, memory-map summary, CPU policy, ELF64/header validation, host tests | Fusion 1.0.0 (tested host) |
| `tools/glacier-imagecheck/` | host ELF64/Multiboot2 image validator | Fusion 1.0.0 (tested host) |
| `boot/grub/` | project GRUB config, ISO layout | Fusion 1.0.0 (planned; tooling missing) |
| `arch/x86_64/` | `cpu/`, `descriptors/`, `interrupts/`, `paging/`, `context/`, `smp/`, `asm/` (future split; currently inside `core/kernel/src`) | Fusion 1.0.0+ |
| `core/kernel/` | main kernel crate: init sequence, core state, logging | Fusion 1.0.0 |
| `core/{panic,scheduler,process,thread,synchronization,ipc,time,syscall}/` | core mechanisms | 0.2.0 / 0.3.0 / 0.7.0 / 0.8.0 |
| `memory/{boot,physical,virtual,heap,allocators,dma}/` | memory layers | Fusion 2.0.0 |
| `hardware/{discovery,device-model,resource-manager,firmware,buses/*}/` | HAL and discovery | Fusion 4.0.0 |
| `drivers/{core,storage,graphics,network,input,audio}/` | concrete drivers | Fusion 4.0.0+ |
| `subsystems/{block,vfs,network,security,crypto}/` | reusable internal services | Fusion 4.0.0 / 5.0.0 |
| `interfaces/{abi,driver-api,syscall,public-headers}/` | shared ABI/headers | when first shared symbol exists |
| `lib/`, `config/`, `tools/`, `scripts/`, `tests/`, `docs/` | shared libs, config, host tools, scripts, tests, docs | `tools/`, `scripts/`, `tests/toolchain/`, `docs/` exist now |

## 9. Initialization order (design intent)

The concrete order is implemented and validated in each Epoch; the dependency
constraints are:

```text
GRUB handoff
  -> entry/trampoline (validate magic + boot info pointer)
  -> early serial/debugcon logging + minimal panic
  -> GDT/IDT + exception handlers
  -> CPU capability detection (CPUID), feature policy
  -> boot memory map capture/normalization (validated)
  -> physical frame allocator -> virtual memory -> kernel heap
  -> interrupt controller + timer
  -> HAL, ACPI, PCI discovery, device registry
  -> device model + driver framework + probes
  -> scheduler/threads (after timer + context switch) -> SMP
  -> Ring 3, processes, syscalls, ELF loader
  -> block I/O foundation
```

A subsystem must not initialize before its dependencies exist; no stub may
return fake success to bypass a dependency.

## 10. Requirements and traceability

Stable requirement IDs use `GLK-<SUBSYSTEM>-<NUMBER>` and live in
`docs/requirements/TRACEABILITY.md` together with implementation, test and
evidence references. Test IDs and statuses live in
`docs/testing/TEST_MATRIX.md`. A requirement is never marked complete based on
documentation alone; a compilation or device detection is never treated as
behavioral evidence.

## 11. Security and performance posture

- Validate all external structures (boot info, ACPI, PCI config, ELF, user
  pointers) for size, alignment, bounds and overflow.
- Explicit page permissions; no permissive mappings as bug workaround; W^X
  where viable; NX when available.
- Measure before optimizing; no unmeasured performance claims; correctness,
  predictability, security, then measured performance.
- No secrets in repository or logs; dependency and provenance audit in
  `UPSTREAM_SOURCES.md`.
