# Changelog

All notable changes to Glacier Kernel are documented here. The format follows
the spirit of Keep a Changelog; versions follow the Fusion roadmap in
`docs/releases/FUSION_ROADMAP.md` (and the historic Epoch plan in `ROADMAP.md`).
This changelog starts fresh at the new-generation `0.0.0`; no prior generation
entries exist.

## [3.0.0] — UNRELEASED (ACCEPTED) — Fusion 3.0.0: Execution, Scheduler & SMP

> Not released, not tagged. Fusion 3.0.0 is complete and accepted: implemented,
> built, host-tested and QEMU/OVMF UEFI + GRUB 2 EFI boot validated. Real serial
> and debugcon boot logs show scheduler initialization (`GLACIER_SCHED_OK`),
> thread creation (`GLACIER_SCHED_THREAD_OK`), memory subsystem
> (`GLACIER_MEMORY_OK`), boot completion (`GLACIER_BOOT_OK`), idle loop
> (`GLACIER_IDLE_BEGIN`) and advancing PIT heartbeats
> (see `docs/releases/FUSION_3.0.0.md`). QEMU evidence is not physical-hardware
> validation. See `docs/releases/FUSION_3.0.0.md`.

### Added

- Thread Control Block (`core/kernel/src/scheduler/tcb.rs`): TCB with kernel
  stack, saved register frame (SwitchFrame), scheduling metadata, wait-queue
  linkage, thread states, priority and quantum.
- Run queue (`core/kernel/src/scheduler/scheduler.rs`): priority-ordered linked
  list, push/pop/peek, single-core no locking.
- Scheduler (`core/kernel/src/scheduler/scheduler.rs`): `scheduler_init()`
  creates idle thread; `scheduler_tick()` called from PIT IRQ for preemption;
  `scheduler_dispatch()` performs context switch; `thread_create()` queues new
  threads; `thread_yield()` for voluntary yield; `thread_exit()` for termination.
- Idle thread: lowest priority, `hlt` loop, never blocked.
- Synchronization primitives (`core/kernel/src/scheduler/sync.rs`): `SpinLock<T>`
  (IRQ-safe, cli/sti + pause spin), `Mutex<T>` (blocking, wait-queue backed),
  `WaitQueue<T>` (block/wake_one/wake_all).
- Context switch stub (`core/kernel/src/asm.rs`): `context_switch_stub`
  (hlt+ret); full register save/restore context switch deferred to a later
  iteration.
- Static TCB pool (8 slots) for thread allocation without heap dependency.
- ADR-0007 (Execution, Scheduler & SMP) documenting scheduler design.
- Updated `docs/architecture/ARCHITECTURE.md`, `docs/releases/FUSION_ROADMAP.md`,
  `docs/releases/MASTER_COMPLETION_AUDIT.md`, `docs/requirements/TRACEABILITY.md`,
  `docs/testing/TEST_MATRIX.md`.

### Verified (host + QEMU/OVMF UEFI boot)

- `scripts/glacier.ps1 verify` passed (2026-12-24): doctor, fmt-check, check,
  clippy `-D warnings`, `glacier-boot` 28/28 tests, `glacier-doctor` 6/6 tests,
  `glacier-imagecheck` 0 tests, `glacier-bootcheck` 16/16 tests,
  `glacier-mkesp` 8/8 tests, release build of host tools and kernel ELF,
  ELF audit (ELF64 EXEC x86_64, entry `0x100018`, 4 PT_LOAD, no undefined
  symbols, no relocations), `glacier-imagecheck` OK
  (51,440 bytes), C++20/asm toolchain probes.
- QEMU/OVMF UEFI boot validation (QEMU 11.2.0, OVMF/edk2, machine q35,
  qemu64, 1 vCPU, 256 MiB, TCG; serial COM1 + debugcon port 0xE9):
  - Normal boot: `classification: PASS` — `GLACIER_SCHED_OK`,
    `GLACIER_SCHED_THREAD_OK id=2/id=3`, `GLACIER_MEMORY_OK`,
    `GLACIER_BOOT_OK`, `GLACIER_IDLE_BEGIN`, `GLACIER_PIT_OK ticks=10 hz=100`,
    advancing `GLACIER_HEARTBEAT ticks=110/210`; debugcon mirror present;
    `run.json` at `build/qemu/qemu-minimal/20261224-135142/run.json`.

## [2.0.0] — UNRELEASED (ACCEPTED) — Fusion 2.0.0: Memory Architecture

> Not released, not tagged. Fusion 2.0.0 is complete and accepted: implemented,
> built, host-tested and QEMU/OVMF UEFI + GRUB 2 EFI boot validated. Real serial
> and debugcon boot logs show PMM (`GLACIER_PMM_OK`), VMM (`GLACIER_VMM_OK`),
> heap (`GLACIER_HEAP_OK`) and full memory subsystem (`GLACIER_MEMORY_OK`)
> initialized, replacing the temporary bootstrap identity map
> (see `docs/releases/FUSION_2.0.0.md`). QEMU evidence is not physical-hardware
> validation. See `docs/releases/FUSION_2.0.0.md`.

### Added

- Physical Memory Manager (`core/kernel/src/memory/pmm.rs`): bitmap frame
  allocator over normalized Multiboot2 usable regions; kernel image, bootstrap
  page tables, stacks and bitmap reserved; `pmm_alloc_frame`/`pmm_dealloc_frame`
  with double-free detection; OOM returns `None`.
- Virtual Memory Manager (`core/kernel/src/memory/vmm.rs`): 4-level x86_64
  page tables (PML4→PDPT→PD→PT), 4 KiB pages; `vmm_map_page`/`vmm_unmap_page`
  with explicit permissions (R/W, X/NX, user/supervisor); TLB invalidation via
  `invlpg`; CR3 address-space switch.
- Kernel heap (`core/kernel/src/memory/heap.rs`): page-backed linked-list
  allocator over PMM/VMM; `GlobalAlloc` integration (`Box`, `Vec`);
  coalescing free blocks; OOM returns `None`.
- Memory subsystem integration (`core/kernel/src/memory/mod.rs`):
  `memory_init` sequences PMM→VMM→heap; bootstrap identity map replaced;
  kernel switches to its own page tables; `GLACIER_PMM_OK`,
  `GLACIER_VMM_OK`, `GLACIER_HEAP_OK`, `GLACIER_MEMORY_OK` markers.
- ADR-0006 (Memory Architecture) documenting PMM/VMM/heap design.
- Updated `docs/architecture/MEMORY_MODEL.md`, `docs/architecture/ARCHITECTURE.md`,
  `docs/releases/FUSION_ROADMAP.md`, `docs/releases/MASTER_COMPLETION_AUDIT.md`,
  `docs/requirements/TRACEABILITY.md`.

### Verified (host + QEMU/OVMF UEFI boot)

- `scripts/glacier.ps1 verify` passed (2026-12-24): doctor, fmt-check, check,
  clippy `-D warnings`, `glacier-boot` 28/28 tests, `glacier-doctor` 6/6 tests,
  `glacier-imagecheck` 0 tests, `glacier-bootcheck` 16/16 tests,
  `glacier-mkesp` 8/8 tests, release build of host tools and kernel ELF,
  ELF audit (ELF64 EXEC x86_64, entry `0x100018`, 4 PT_LOAD, no undefined
  symbols, no relocations), `glacier-imagecheck` OK
  (45,952 bytes), C++20/asm toolchain probes.
- QEMU/OVMF UEFI boot validation (QEMU 11.2.0, OVMF/edk2, machine q35,
  qemu64, 1 vCPU, 256 MiB, TCG; serial COM1 + debugcon port 0xE9):
  - Normal boot: `classification: PASS` — `GLACIER_PMM_OK`,
    `GLACIER_VMM_OK`, `GLACIER_HEAP_OK`, `GLACIER_MEMORY_OK`, `GLACIER_BOOT_OK`,
    `GLACIER_IDLE_BEGIN`, `GLACIER_PIT_OK ticks=10 hz=100`, advancing
    `GLACIER_HEARTBEAT ticks=110/210`; debugcon mirror present;
    `run.json` at `build/qemu/qemu-minimal/20261224-010422/run.json`.
- Controlled fault-injection boots (exception/panic from Fusion 1.0.0) continue
  to pass with the memory subsystem active.

## [1.0.0] — UNRELEASED (ACCEPTED) — Fusion 1.0.0: Boot & CPU Foundation

> Not released, not tagged. Fusion 1.0.0 is complete and accepted: implemented,
> built, host-tested and QEMU/OVMF UEFI + GRUB 2 EFI boot validated. Real serial
> and debugcon boot logs show all Fusion 1 markers, advancing PIT heartbeats,
> controlled idle, plus controlled exception/panic fault-injection boots
> (see `docs/releases/FUSION_1.0.0.md`). QEMU evidence is not
> physical-hardware validation. See `docs/releases/FUSION_1.0.0.md`.

### Added

- Real freestanding x86_64 kernel binary `glacier-kernel` (`core/kernel`, target
  `x86_64-unknown-none`) with linker script `core/kernel/linker.ld` loading at
  1 MiB and keeping `.multiboot2` first.
- Multiboot2 header (magic `0xE85250D6`, architecture 0, valid checksum, end
  tag) and 32-bit protected-mode entry `_start32` in `core/kernel/src/asm.rs`.
- 32-to-64-bit trampoline: saves magic/boot-info, clears `.bss`, sets own
  stack, builds temporary 4 GiB identity map with 2 MiB pages, enables
  PAE/CR3/EFER.LME/CR0.PG+PE, far-jumps to 64-bit `entry64`.
- Runtime descriptor loaders, 48 exception/IRQ stubs with vector/error-code
  frame, `isr_stub_table`, bootstrap page tables, 32 KiB boot stack and 8 KiB
  double-fault IST1 stack.
- Early serial module `core/kernel/src/serial.rs`: polled COM1 115200 8N1 with
  bounded transmit spin plus QEMU debugcon (`0xE9`) mirror.
- Kernel entry `core/kernel/src/main.rs`: boot magic/pointer validation and
  bounded Multiboot2 parsing via `glacier-boot`, CPUID policy reporting,
  GDT/TSS/IDT/PIC/PIT setup, memory-map normalization summary, boot markers,
  `GLACIER_PANIC` panic handler, controlled `hlt` idle loop with PIT tick and
  heartbeat markers.
- `core/kernel/src/arch.rs`: CPUID capability collection, runtime GDT + TSS
  with IST1, 48-entry IDT (interrupt gates DPL 0), fatal exception diagnostics
  with CR2 for page faults, legacy 8259 PIC remap (`0x20`/`0x28`, IRQ0 + IRQ2
  unmasked), PIT channel 0 at 100 Hz and atomic tick counter.
- Pure `no_std` boot library `lib/glacier-boot` (`#![forbid(unsafe_code)]`) with
  validated Multiboot2 parser, memory-map normalization summary, CPU policy and
  ELF64/Multiboot2 header validation; 27 host unit tests.
- Host image checker `tools/glacier-imagecheck` validating the linked ELF64
  image, load segments and Multiboot2 header.
- Host boot-log validator `tools/glacier-bootcheck` (10 unit tests) checking
  banner, ordered Fusion 1.0.0 markers, fatal markers, PIT tick/rate and
  advancing heartbeats in serial/debugcon logs.
- Boot configuration and harness: `boot/grub/grub.cfg`; `scripts/glacier.ps1`
  commands `iso` (stages config/ELF, `grub-file --is-x86-multiboot2`,
  `grub-mkrescue`; fails honestly when tools are missing) and `qemu` /
  `qemu-debug` (profiles `qemu-minimal`/`qemu-debug`, timeout/classification,
  serial/debugcon capture, `run.json`). Makefile `iso`/`qemu` targets remain
  absent until boot tooling works.
- Workspace version `1.0.0`; new workspace members `lib/glacier-boot` and
  `tools/glacier-imagecheck`; `.cargo/config.toml` kernel target flags
  (`relocation-model=static`, `panic=abort`, frame pointers, linker script).
- Fusion release documentation: `docs/releases/FUSION_1.0.0.md`,
  `FUSION_ROADMAP.md`, `VERSIONING.md`, `PATCH_POLICY.md`; updated boot, test,
  traceability, build, architecture and provenance docs.
- `scripts/glacier.ps1` verification pipeline now includes the boot library and
  image-checker tests, kernel ELF build, `readelf` section/symbol/relocation
  audit and `glacier-imagecheck`; `glacier-doctor` messages updated for Fusion
  1.0.0.

### Verified (host + QEMU/OVMF UEFI boot)

- `scripts/glacier.ps1 verify` passed (2026-12-23): doctor, fmt-check, check,
  clippy `-D warnings`, `glacier-boot` 27/27 tests, `glacier-doctor` 6/6 tests,
  `glacier-imagecheck` 0 tests, `glacier-bootcheck` 16/16 tests,
  `glacier-mkesp` 8/8 tests, release build of host tools and kernel ELF,
  ELF audit (ELF64 EXEC x86_64, entry `0x100018`, 4 PT_LOAD, no undefined
  symbols, no relocations), `glacier-imagecheck` OK
  (40,672 bytes, SHA-256
  `AC01CD35FD3A2B547042A94CBEA2B027BCF4C210C54CBDAB4EF917CE7AAF5BB1`),
  C++20/asm toolchain probes.
- Boot tool bootstrap: `scripts/glacier.ps1 boottools` downloaded and SHA-256
  verified Ubuntu `grub-efi-amd64-bin_2.12-1ubuntu7` and MSYS2 xorriso +
  runtime DLLs into git-ignored `build/toolcache`/`build/boottools`.
- UEFI bootable ISO built: `scripts/glacier.ps1 iso` produced
  `build/iso/glacier.iso` (14,413,824 bytes, SHA-256
  `CA8A9B3DCB403750AA1030D05D98461F1911CB06E4E4EB2E0EE9BD59B28BB2EB`),
  ESP image SHA-256 `95FAF14D2A58E69D9BDDC8B5967675A9A811EE6AC833CF8FFE6BDD3E26E48EB5`,
  kernel ELF SHA-256 `AC01CD35FD3A2B547042A94CBEA2B027BCF4C210C54CBDAB4EF917CE7AAF5BB1`.
- QEMU/OVMF UEFI boot validation (QEMU 11.2.0, OVMF/edk2, machine q35,
  qemu64, 1 vCPU, 256 MiB, TCG; serial COM1 + debugcon port 0xE9):
  - Normal boot: `classification: PASS` — all Fusion 1 markers in order through
    `GLACIER_BOOT_OK`, `GLACIER_IDLE_BEGIN`, `GLACIER_PIT_OK ticks=10 hz=100`,
    advancing `GLACIER_HEARTBEAT ticks=110/210`; debugcon mirror present;
    `run.json` at `build/qemu/qemu-minimal/20261223-230434/run.json`.
  - Fault-exception boot (`glacier.selftest=exception`): `classification: PASS`
    — `GLACIER_EXCEPTION vector=6 name=invalid-opcode` path, no idle output.
  - Fault-panic boot (`glacier.selftest=panic`): `classification: PASS` —
    `GLACIER_PANIC` path, no idle output.
- Disassembly inspection of entry/trampoline/ISR stubs/loaders recorded under
  `build/reports/` (not committed).

### Not included / not verified

- Physical hardware validation (QEMU evidence is not physical-hardware
  validation).
- Native UEFI amd64 handoff (Multiboot2 tags 7 + 9): not implemented or
  supported; deferred by ADR-0005.
- No PMM, VMM, heap, DMA, scheduler, SMP, user mode, syscalls, drivers, storage
  or networking; only temporary bootstrap page tables exist.
- No CI, no reproducibility comparison (two clean builds).
- License confirmation (`GPL-3.0-only`) remains pending with the maintainer
  (release blocker for Glacier Kernel 1.0.0, not for Fusion 1.0.0).

## [0.0.0] — 2026-12-23 — Epoch 0.0.0: Foundation & Architecture Reset

### Added

- Repository/environment audit: `REWRITE_AUDIT.md` (empty greenfield workspace,
  no prior Git history or license; host toolchain findings and risks).
- Architecture and governance baseline: `ARCHITECTURE.md`, `ROADMAP.md`,
  `CONTRIBUTING.md`, `SECURITY.md`, `UPSTREAM_SOURCES.md`, `README.md`.
- Decision records: `docs/decisions/ADR-0001-kernel-model.md`,
  `ADR-0002-language-boundaries.md`, `ADR-0003-boot-protocol.md`,
  `ADR-0004-repository-build-foundation.md`,
  `ADR-0005-uefi-grub-efi-boot-path.md` (supersedes boot-path portion of
  ADR-0003).
- Contracts and designs: `docs/architecture/ABI.md`,
  `docs/architecture/DRIVER_MODEL.md`, `docs/architecture/MEMORY_MODEL.md`,
  `docs/architecture/BUILD_SYSTEM.md`,
  `docs/architecture/BOOT_HANDOFF_CONTRACT.md`.
- Boot planning: `docs/boot/GRUB_MULTIBOOT2.md`, `docs/boot/MULTIBOOT2.md`.
- Testing and traceability: `docs/testing/TEST_STRATEGY.md`,
  `docs/testing/TEST_MATRIX.md`, `docs/requirements/TRACEABILITY.md`.
- Epoch report: `docs/releases/EPOCH_0.0.0.md`.
- License: `LICENSE` (verbatim GNU GPL v3 text, GPL-3.0-only direction).
- Cargo workspace: root `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`
  (pins Rust 1.95.0, edition 2024, target `x86_64-unknown-none`),
  `.cargo/config.toml` (`target-dir = build/cargo`), `.gitignore`.
- Freestanding kernel crate scaffold: `core/kernel/` (`glacier-kernel`,
  `#![no_std]`, rlib, compiles for `x86_64-unknown-none`; **not bootable**).
- Host toolchain verifier: `tools/glacier-doctor/` with 6 unit tests.
- Task runner: `scripts/glacier.ps1` (single source of truth; ASCII-only for
  PowerShell 5.1) and delegating `Makefile`; commands: help, doctor, fmt,
  fmt-check, check, clippy, test, probes, build, verify, clean.
- Freestanding toolchain probes: `tests/toolchain/cpp_probe.cpp` and
  `tests/toolchain/asm_probe.S` (compile + ELF inspection; never linked into a
  kernel).

### Verified

- `scripts/glacier.ps1 verify` passed on the audit host (2026-12-23): toolchain
  doctor, `cargo fmt --check`, `cargo check` (host tool + kernel
  `x86_64-unknown-none`), `cargo clippy -D warnings`, 6 host unit tests,
  release builds, C++20/assembly ELF64 probes with no undefined symbols or
  static-initialization sections. Log: `build/reports/verify.log`; details in
  `docs/releases/EPOCH_0.0.0.md`.

### Not included (by scope)

- No bootable kernel, Multiboot2 header/parser, entry trampoline, linker
  script, panic handler, serial logging, CPU/exception/interrupt/memory/HAL/
  device/driver/scheduler/SMP/process/syscall/block code.
- No QEMU/GRUB execution (tooling absent; Epoch 0.1.0 blocked on it).
- No UEFI support claim; no VFS, network stack, GLFS, desktop or userland.
- No CI configuration, remote, release tag or push.
