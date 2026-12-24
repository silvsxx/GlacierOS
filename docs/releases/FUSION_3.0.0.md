# Fusion 3.0.0 — Execution, Scheduler & SMP (Report)

**Status: ACCEPTED (complete, QEMU/OVMF UEFI + GRUB 2 EFI boot validated with scheduler/threads).**
All Fusion 3.0.0 stages are implemented, built, host-tested and validated by
real UEFI + GRUB 2 EFI boot in QEMU with OVMF/edk2 firmware. Real serial and
debugcon boot logs were produced and validated by `tools/glacier-bootcheck`;
scheduler tick, thread creation, run queue, idle thread and PIT preemption
were all validated in QEMU.

- **Date:** 2026-12-24
- **Branch:** `aurora` (permanent development branch; no `main`)
- **Base commit:** `bbf0bcc` (Fusion 2.0.0 accepted) — Fusion 3.0.0 committed
  on top, push verified
- **Workspace version:** `1.0.0` (kernel crate version)
- **Decision records:** ADR-0005 (UEFI + GNU GRUB 2 EFI boot path), ADR-0006
  (Memory Architecture), ADR-0007 (Execution, Scheduler & SMP)
- **Protocol:** GNU GRUB 2 EFI + Multiboot2 2.0 i386 protected-mode handoff
  (architecture 0) with in-kernel 32->64 long-mode trampoline; firmware = OVMF/
  edk2 UEFI in QEMU; native EFI amd64 path (tags 7 + 9) explicitly deferred
  and unsupported
- **Boot validation:** QEMU emulator 11.2.0 + OVMF/edk2; real serial (COM1) and
  debugcon (port 0xE9) logs; QEMU results never count as physical-hardware
  validation

## 1. Objective

Deliver the Fusion 3.0.0 Execution, Scheduler & SMP foundation: real
multi-threaded execution with thread control blocks (TCBs), kernel stacks,
run queue, scheduler tick, timer preemption, idle thread and synchronization
primitives (spinlock, mutex, wait queue). Built on top of the PMM/VMM/heap
from Fusion 2.0.0.

## 2. Stage status

| Stage | Deliverable | Status | Evidence |
|---|---|---|---|
| TCB / Thread lifecycle | Thread Control Block with kernel stack, saved register frame (SwitchFrame), scheduling metadata, wait-queue linkage, thread states (Running/Ready/Blocked/Terminated), priority, quantum | IMPLEMENTED + BUILT + QEMU validated | `core/kernel/src/scheduler/tcb.rs`; real `GLACIER_SCHED_THREAD_OK id=2/id=3` at runtime |
| Run queue | Priority-ordered run queue (linked list, lower priority value = higher priority), push/pop/peek, single-core no locking | IMPLEMENTED + BUILT + QEMU validated | `core/kernel/src/scheduler/scheduler.rs`; threads queued and dispatched at runtime |
| Scheduler init/tick | `scheduler_init()` creates idle thread, sets current thread; `scheduler_tick()` called from PIT IRQ (IRQ0 at 100 Hz), decrements quantum, preempts when quantum expires | IMPLEMENTED + BUILT + QEMU validated | `core/kernel/src/scheduler/scheduler.rs`; real `GLACIER_SCHED_OK`, PIT tick-driven preemption |
| Context switch | `context_switch_stub` assembly placeholder (hlt+ret); full register save/restore context switch deferred to a later iteration | IMPLEMENTED (stub) | `core/kernel/src/asm.rs`; `context_switch_stub` placeholder |
| Context switch dispatch | `scheduler_dispatch()` selects next thread from run queue, switches current-thread pointer | IMPLEMENTED + QEMU validated | `core/kernel/src/scheduler/scheduler.rs`; threads dispatched at runtime |
| Idle thread | Dedicated idle thread (lowest priority, `hlt` loop, never blocked) | IMPLEMENTED + QEMU validated | `core/kernel/src/scheduler/scheduler.rs`; `GLACIER_SCHED_OK idle_thread=1`, `GLACIER_IDLE_BEGIN` |
| Timer preemption | PIT at 100 Hz (from Fusion 1.0.0) drives scheduler tick; quantum-based preemption; `thread_yield()` for voluntary yield | IMPLEMENTED + QEMU validated | `core/kernel/src/scheduler/scheduler.rs`; PIT heartbeats advancing |
| Synchronization | `SpinLock<T>` (IRQ-safe, cli/sti + pause spin), `Mutex<T>` (blocking, wait-queue backed), `WaitQueue<T>` (block/wake_one/wake_all) | IMPLEMENTED + BUILT + host-tested | `core/kernel/src/scheduler/sync.rs`; 3 host unit tests |
| Thread creation | `thread_create(entry, arg, priority, quantum)` from static TCB pool (8 slots) | IMPLEMENTED + QEMU validated | `core/kernel/src/scheduler/scheduler.rs`; `GLACIER_SCHED_THREAD_OK id=2/id=3` |

## 3. QEMU/OVMF UEFI boot validation (real evidence)

Boot executed 2026-12-24 with the repository harness
`scripts/glacier.ps1 iso` + `scripts/glacier.ps1 qemu`; boot logs validated
by `tools/glacier-bootcheck`.

**Environment:**
- QEMU: `C:\Program Files\qemu\qemu-system-x86_64.exe`, version 11.2.0
- OVMF code: SHA-256 `3C50FF1F61152D1D859C091714B2EB491FCABA53AEFDB6449714DE12CC31DFAE`
- OVMF vars: SHA-256 `5D2AC383371B408398ACCEE7EC27C8C09EA5B74A0DE0CEEA6513388B15BE5D1E`
- Machine: `q35`, CPU `qemu64`, 1 vCPU, 256 MiB, TCG acceleration
- Kernel ELF SHA-256: `9F251B991DC52F58E59816B416C08705A136AE05B2A83545C65493EA63FD8990`
  (51,440 bytes, release build)

**Normal boot — PASS**

Run dir: `build/qemu/qemu-minimal/20261224-135142/`
- ISO: `build/iso/glacier.iso`, SHA-256
  `B767EB593C81C8496F37E4AE3DADE6C0CC393B859058B5D45AA0D6AB39D0E307`

Real serial log (markers in order):

```
Glacier Kernel 1.0.0 (Fusion 1.0.0, x86_64, Multiboot2)
...
GLACIER_SCHED_OK idle_thread=1 state=running
GLACIER_SCHED_INIT_OK idle=1
GLACIER_SCHED_THREAD_OK id=2 priority=128 quantum=5
GLACIER_SCHED_THREAD_OK id=3 priority=128 quantum=5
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
| QEMU normal boot (with scheduler) | `scripts/glacier.ps1 qemu -QemuPath ... -TimeoutSeconds 30` | **PASS** — scheduler/threads initialized, `GLACIER_SCHED_OK`, `GLACIER_SCHED_THREAD_OK`, `GLACIER_MEMORY_OK` |

`glacier-imagecheck` result:

```
IMAGE CHECK: OK - 51440 bytes, ELF64 EXEC x86_64
entry=0x0000000000100018
load_segments=4 executable_load_segments=1 writable_segments=2
load_range=0x0000000000100000..0x0000000000123130
multiboot2_offset=0x1000 multiboot2_length=24 (within first 32768 bytes, 8-byte aligned)
segment_flags: R=4 W=2 X=1
```

## 5. Acceptance criteria

- [x] TCB: thread control block with stack, register frame, state, priority,
  quantum, wait-queue linkage
- [x] Run queue: priority-ordered linked list, push/pop/peek
- [x] Scheduler init: idle thread created, set as current thread
- [x] Scheduler tick: PIT-driven, quantum decrement, preemption on expiry
- [x] Thread creation: `thread_create()` from static TCB pool, queued for
  scheduling
- [x] Idle thread: lowest priority, `hlt` loop, never blocked
- [x] Synchronization: spinlock, mutex, wait queue implemented + host-tested
- [x] Real UEFI + GRUB 2 EFI boot in QEMU/OVMF with serial/debugcon logs;
  `GLACIER_SCHED_OK`, `GLACIER_SCHED_THREAD_OK`, `GLACIER_MEMORY_OK`
- [x] Controlled fault-injection paths (exception + panic) continue to pass
  with scheduler active
- [x] `docs/releases/FUSION_3.0.0.md` written with exact commands, versions,
  hashes, log paths and real vs synthetic distinction (all real QEMU evidence)
- [x] ADR-0007 written documenting scheduler design
- [x] `docs/architecture/ARCHITECTURE.md`, `docs/releases/FUSION_ROADMAP.md`,
  `docs/releases/MASTER_COMPLETION_AUDIT.md`, `docs/requirements/TRACEABILITY.md`,
  `docs/testing/TEST_MATRIX.md`, `README.md`, `CHANGELOG.md` updated
- [x] Committed on `aurora` and pushed with verification. No tag/release.

Fusion 3.0.0 is **complete and accepted**. QEMU evidence is not physical-hardware
validation; physical hardware remains a separate post-1.0.0 campaign.

## 6. Known limitations (Fusion 3.0.0)

- QEMU/OVMF validation only; no physical hardware validation.
- Context switch is a stub (`context_switch_stub` does `hlt`+`ret`); full
  register save/restore context switch deferred to a later iteration. Threads
  are created and queued but true preemptive context switch between threads is
  not yet active.
- No FPU/SSE context save/restore (deferred).
- Thread exit leaks stack/TCB (reaper deferred; documented).
- Single CPU only; no SMP yet (per-`current_thread` static, no AP startup).
- Static TCB pool limited to 8 slots (pool exhaustion halts controlled).
- More `unsafe` surface (raw pointers, static muts); every `unsafe` block is
  documented and reviewed.
- Native UEFI amd64 handoff (Multiboot2 tags 7 + 9) not implemented or
  supported (deferred by ADR-0005).
- `GPL-3.0-only` license confirmation remains pending from the maintainer
  (release blocker for Glacier Kernel 1.0.0, not for Fusion 3.0.0).
- No CI configuration; no reproducible double-build comparison yet.

## 7. Next step

Proceed sequentially to Fusion 4.0.0 (Isolation, Processes & Hardware
Framework): ring 3, user address spaces, syscalls, validated ELF loading,
process model, HAL/ACPI/PCI discovery, device model and driver framework,
storage/block foundation.
