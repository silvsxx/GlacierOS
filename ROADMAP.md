# Glacier Kernel Roadmap (0.0.0 -> 1.0.0 and Fusion series)

> **Current roadmap:** The active development plan is the **Fusion series**
> (`docs/releases/FUSION_ROADMAP.md`): Fusion 1.0.0 Boot & CPU Foundation,
> 2.0.0 Memory, 3.0.0 Execution/Scheduler/SMP, 4.0.0 Isolation/Processes/
> Hardware, 5.0.0 Integration/Storage/Stabilization, with `MAJOR.MINOR.PATCH`
> patches (`VERSIONING.md`, `PATCH_POLICY.md`). Development happens only on
> the permanent branch `aurora`. This file keeps the original Epoch plan and
> the shared status vocabulary for historical reference; the Epoch sections
> below are mapped into the Fusion milestones.
>
> **Current status (2026-12-23):** Fusion 1.0.0 is **ACCEPTED** — implemented,
> built, host-tested and QEMU/OVMF UEFI + GRUB 2 EFI boot validated (real
> serial/debugcon logs, advancing PIT heartbeats, controlled exception/panic
> fault-injection boots); see `docs/releases/FUSION_1.0.0.md`. No tag or
> release exists yet (maintainer authorization required).

- **Version reset:** This generation uses a fresh Epoch numbering starting at
  `0.0.0`. Any previous generation numbering is intentionally not reused.
- **Sequential rule:** one Epoch/Fusion milestone at a time; a milestone is not
  marked accepted until its acceptance criteria have real evidence recorded in
  its report. The maintainer reviews each report before the next milestone is
  authorized.

## Status vocabulary

| Status | Meaning |
|---|---|
| `PLANNED` | planned, not implemented |
| `DESIGNED` | written specification, not implemented |
| `SCAFFOLDED` | initial structure without complete functional implementation |
| `IMPLEMENTED` | implementation written |
| `BUILT` | compilation passed |
| `TESTED` | applicable tests passed (host/QEMU as stated) |
| `QEMU-VALIDATED` | behavior validated in QEMU |
| `HARDWARE-VALIDATED` | validated on identified physical hardware |
| `BLOCKED` | prevented by dependency/tool/technical problem |
| `DEFERRED` | intentionally postponed |

`COMPLETE` is not used as a synonym for "file created". A requirement is only
complete when code exists, interfaces are documented, it builds for the right
target, applicable tests ran, results are recorded, and limitations are stated.

## Epoch overview (historic plan; folded into Fusion series)

| Epoch | Title | Fusion mapping | Status | Notes |
|---|---|---|---|---|
| 0.0.0 | Foundation & Architecture Reset | pre-Fusion | **Done for maintainer review** (docs + tooling foundation; kernel not bootable at that time) | see `docs/releases/EPOCH_0.0.0.md` |
| 0.1.0 | GRUB Boot Foundation | Fusion 1.0.0 | IMPLEMENTED/BUILT/TESTED + QEMU/OVMF UEFI boot validated | see `docs/releases/FUSION_1.0.0.md` |
| 0.2.0 | CPU Foundation & Exceptions | Fusion 1.0.0 | IMPLEMENTED/BUILT/TESTED + QEMU/OVMF validated | included in Fusion 1.0.0 |
| 0.3.0 | Interrupts & Time Foundations | Fusion 1.0.0 | IMPLEMENTED/BUILT/TESTED + QEMU/OVMF validated | included in Fusion 1.0.0 |
| 0.4.0 | Memory Architecture | Fusion 2.0.0 | IMPLEMENTED/BUILT/TESTED + QEMU/OVMF validated (PMM/VMM/heap) | see `docs/releases/FUSION_2.0.0.md` |
| 0.5.0 | HAL & Hardware Discovery | Fusion 4.0.0 | DESIGNED (concepts), PLANNED (code) | |
| 0.6.0 | Device Model & Driver Framework | Fusion 4.0.0 | DESIGNED (model), PLANNED (code) | |
| 0.7.0 | Execution, Scheduler & SMP | Fusion 3.0.0 | IMPLEMENTED/BUILT/TESTED + QEMU/OVMF validated | see `docs/releases/FUSION_3.0.0.md` |
| 0.8.0 | Isolation, Processes & Syscalls | Fusion 4.0.0 | PLANNED | |
| 0.9.0 | Hardware & Storage Foundations | Fusion 4.0.0 / 5.0.0 | PLANNED | |
| 0.9.x | Stabilization & Release Candidates | Fusion 5.0.0 | PLANNED | |
| 1.0.0 | Glacier Kernel Stable (historic naming) | Fusion 5.0.0 completion | PLANNED | maintainer authorization required before tag; Fusion 1.0.0 is a milestone, not a release tag |
| Hardware 1.00-10.00 | Separate physical hardware campaign | post-1.0.0 | DEFERRED | after 1.0.0, never mixed into 1.0.0 claim |

## Epoch 0.0.0 — Foundation & Architecture Reset

**Objective:** establish the new architecture, remove ambiguity and create the
documentation/build foundation.

Delivered: repository/environment audit (`REWRITE_AUDIT.md`); architecture,
ABI, memory, driver-model, boot-handoff, GRUB/Multiboot2, test-strategy and
test-matrix documents; ADR-0001..ADR-0004; roadmap/changelog/contributing/
security/provenance docs; minimal Cargo workspace; pinned freestanding Rust
target; C++20 freestanding and assembly toolchain probes; `glacier-doctor`
toolchain verifier; PowerShell task runner + Makefile delegation; verification
pipeline with recorded results (`docs/releases/EPOCH_0.0.0.md`); Epoch report.

Not done (by scope): any boot code, kernel entry, linker script, panic handler,
CPU/memory/driver/scheduler/process code, QEMU run, release, tag, push.

**Gate:** maintainer review of `EPOCH_0.0.0.md` and confirmation of the open
decisions (license policy, ADR-0003 entry path, toolchain pin).

## Epoch 0.1.0 — GRUB Boot Foundation (folded into Fusion 1.0.0)

**Implementation status:** code for the kernel ELF/header/entry/trampoline,
boot parser, serial/debugcon, panic and controlled idle now exists and passes
host-side validation/tests; real QEMU/OVMF UEFI + GRUB 2 EFI boot validation
has been executed and recorded. See `docs/releases/FUSION_1.0.0.md`. The
original Epoch objective and acceptance below remain the reference criteria.

**Objective:** first verifiable boot via GRUB 2 + Multiboot2 i386 entry path.

Work: kernel ELF + linker script; Multiboot2 header; 32-bit entry validation +
long-mode trampoline; aligned 64-bit stack; validated boot info parser + host
tests; early serial/debugcon logging; minimal panic handler; controlled idle;
GRUB config; test ISO; QEMU script/profiles and recorded evidence; ELF/header
inspection (`readelf`, `objdump`, `grub-file`).

Acceptance: GRUB finds and loads the ELF; entry magic/boot info validated; long
mode confirmed; valid stack; boot message visible in serial/debugcon log; QEMU
ends in defined idle (or test-defined halt) with timeout/panic/triple-fault
classified separately; ELF and header inspected; boot report includes logs.

Not in scope: UEFI/BIOS dual claim (BIOS path only; UEFI not tested and not
claimed), GPU driver, multitasking, userland.

Acceptance evidence (recorded): QEMU/OVMF UEFI + GRUB 2 EFI boot executed
2026-12-23; serial/debugcon logs with all Fusion 1 markers; advancing PIT
heartbeats; controlled exception/panic fault-injection boots; exact commands,
versions and SHA-256 hashes in `docs/releases/FUSION_1.0.0.md` and
`build/qemu/qemu-minimal/<timestamp>/run.json`.

## Epoch 0.2.0 — CPU Foundation & Exceptions (folded into Fusion 1.0.0)

**Implementation status:** CPUID policy, GDT/TSS, IDT and exception stubs are
implemented, built and QEMU/OVMF runtime validated. See
`docs/releases/FUSION_1.0.0.md`.

GDT, IDT, exception handlers with error-code handling, exception stacks,
register-state diagnostics, TSS when needed, initial CPUID capability detection,
interrupt enable/disable primitives, fatal-exception panic policy. Real
breakpoint self-test executed and returned through the IDT in QEMU.
Acceptance: tables loaded and validated; controlled exceptions testable and
diagnosed without unexpected triple faults.

## Epoch 0.3.0 — Interrupts & Time Foundations (folded into Fusion 1.0.0)

**Implementation status:** legacy PIC remap and PIT 100 Hz baseline are
implemented, built and QEMU/OVMF runtime validated (consistent PIT ticks,
advancing heartbeats). See `docs/releases/FUSION_1.0.0.md`.

Interrupt controller abstraction (legacy PIC only if needed; local APIC/IOAPIC
as platform requires), timer baseline, EOI, masking/unmasking, basic IRQ
dispatch, interrupt-context rules, diagnostic logs.
Acceptance: consistent timer ticks; controlled interrupt enable/disable; IRQs
acknowledged/finalized; handler context constraints respected.

## Epoch 0.4.0 — Memory Architecture (folded into Fusion 2.0.0)

**Implementation status:** PMM (bitmap frame allocator), VMM (4-level page
tables with permissions), and kernel heap (linked-list allocator +
`GlobalAlloc`) are implemented, built and QEMU/OVMF runtime validated. See
`docs/releases/FUSION_2.0.0.md`.

Validated Multiboot2 memory map parser and normalization, reservations,
physical frame allocator, paging/mapping with permissions, TLB invalidation,
kernel heap, OOM diagnostics, alignment/bounds/overflow tests.
Acceptance: available vs reserved memory correct; frame invariants hold;
mappings verified; page protection works where implemented; heap tested; logs
and evidence saved. PMM/heap algorithm choice recorded in ADR-0006.

## Epoch 0.5.0 — HAL & Hardware Discovery

Initial HAL (CPU/MMIO/interrupt abstractions), ACPI parser basics (RSDP/XSDT,
checksums, bounds), CPUID capability report, PCI enumeration (configuration
access, bridges, multifunction, BARs safely sized/validated, no destructive
writes), resource/bus model, GHD, device registry, hardware diagnostics.
Acceptance: validated hardware inventory; PCI IDs recorded; BARs handled
safely; ACPI validated; QEMU reports expected devices. Detection ≠ functional
driver.

## Epoch 0.6.0 — Device Model & Driver Framework

Device, Bus, Driver, Class, Resource entities; IDs and bus-specific matching;
registration; probe/remove; partial failure cleanup; lifecycle state machine;
GDM; test/virtual drivers; host tests for matching/lifecycle/concurrency rules.
Acceptance: test driver registers; matching only matches compatible devices;
probe runs; failed probe cleans up; remove respects ownership; lifecycle
documented. GDS/distribution remain outside the kernel.

## Epoch 0.7.0 — Execution, Scheduler & SMP (folded into Fusion 3.0.0)

**Implementation status:** TCBs, run queue, scheduler tick, idle thread,
spinlock/mutex/wait queue are implemented, built and QEMU/OVMF runtime
validated. Context switch is a stub (hlt+ret); full register save/restore
context switch deferred to a later iteration. See `docs/releases/FUSION_3.0.0.md`.

Thread model, context frame, kernel stacks, initial scheduler, context switch,
synchronization primitives with documented lock ordering, per-CPU data, AP
startup, per-CPU scheduling, TLB coordination, affinity.
Acceptance: multiple threads run; context switch validated; sync tested; SMP
boots multiple vCPUs in QEMU; AP startup failure handled; no known
lock/interrupt deadlocks in tests.

## Epoch 0.8.0 — Isolation, Processes & Syscalls

Ring 3, user address spaces, memory protection, syscall entry/exit, versioned
syscall ABI, minimal validated ELF loader, initial test process, argument
validation, error returns, inter-process isolation.
Acceptance: user code runs in Ring 3; syscalls transition safely; invalid
access handled; invalid ELF rejected; processes cannot access kernel pages;
basic isolation tests pass. No Glacier Init/full userland.

## Epoch 0.9.0 — Hardware & Storage Foundations

Block device interface, requests, simple queues, timeouts, error handling,
virtual/emulated storage driver, DMA contract, interrupt integration, I/O
diagnostics, device-model integration.
Acceptance: block device detected; sector reads tested; errors/timeouts
handled; limits/alignment validated; no GLFS claim. GLFS is out of scope.

## Epoch 0.9.x — Stabilization & Release Candidates

Bug fixes, warning review, `unsafe`/ownership/lock audits, regression tests,
QEMU matrix, reproducible build check, dependency audit, documentation and
changelog, release candidate, performance baseline analysis.
Acceptance: approved test matrix; no undocumented critical failure;
reproducible build documented; regressions covered; docs aligned; stability
report published.

## Epoch 1.0.0 — Glacier Kernel Stable

Requires: validated GRUB/Multiboot2 boot in declared environments; CPU
foundation; exceptions/interrupts; memory; HAL/discovery; device model/driver
framework; scheduler/SMP within declared scope; processes/syscalls within
declared scope; storage/block foundation; logs; automated tests; docs; release
notes; dependency inventory; license/provenance audit.

Not required for 1.0.0: desktop, full GLFS, full network stack, all vendor
drivers, universal hardware support, installer, all physical hardware types.

Outputs: `CHANGELOG.md`, `RELEASE_NOTES_1.0.0.md`,
`KERNEL_1.0.0_TEST_REPORT.md`, `HARDWARE_SUPPORT_MATRIX.md`,
`DEPENDENCY_AUDIT.md`, artifact hashes, annotated Git tag **only after
maintainer authorization**.

## Separate physical hardware campaign (after 1.0.0)

| Milestone | Focus |
|---|---|
| Hardware 1.00 | first controlled physical boot |
| Hardware 2.00 | UEFI/ACPI compatibility |
| Hardware 3.00 | CPU and memory |
| Hardware 4.00 | interrupts and timers |
| Hardware 5.00 | storage initialization |
| Hardware 6.00 | device discovery and compatibility |
| Hardware 7.00 | initial graphics path |
| Hardware 8.00 | SMP and execution |
| Hardware 9.00 | stability and reboot |
| Hardware 10.00 | final validation matrix |

No milestone is approved without real equipment, real logs and an identified
hardware/software configuration. QEMU results never count as physical hardware
validation.

## Out of scope until after Kernel 1.0.0

Glacier Desktop, Welcome Setup, Navigator, Vault, full Glacier Init, GPM, GUS,
GRCD, GLFS, GFH, application development environment, app store, OOBE, desktop
graphics stack, browser, final applications, cloud services.
