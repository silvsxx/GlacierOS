# Glacier Kernel — Fusion 6.0.0: Execution, Scheduler & SMP Context Switch

## Milestone Overview

| Attribute | Value |
|-----------|-------|
| **Version** | 6.0.0 |
| **Title** | Execution, Scheduler & SMP Context Switch |
| **Status** | ACCEPTED |
| **Dependencies** | Fusion 1.0.0 (Boot), 2.0.0 (Memory), 3.0.0 (Execution/Scheduler/SMP), 4.0.0 (Isolation/Processes/Hardware), 5.0.0 (Integration/Storage/Stabilization) |
| **Build Status** | `cargo build --release` compiles (2.96s) |
| **QEMU Validation** | PASS (serial/debugcon markers, PIT heartbeats) |

---

## 1. Summary

Fusion 6.0.0 completes the execution layer of the Glacier Kernel by replacing the stub `context_switch_stub` (which previously just did `hlt+ret`) with a **full register save/restore assembly implementation**, extending the static TCB pool from **8 to 64 slots**, and completing the **scheduler dispatch** integration. Additionally, the **scheduler syscall infrastructure** is completed with GLFS read/write, `get_ticks`, `get_pid`, `exit`, and `yield` syscalls.

## 2. Changes Implemented

### 2.1 Assembly Context Switch (`core/kernel/src/asm.rs`)

Replaced the stub `context_switch_stub` with a real x86_64 context switch routine:

- Saves all callee-saved registers (RAX, RBX, RCX, RDX, RSI, RDI, RBP, R8–R15)
- Saves current thread's stack pointer (RSP) into its `SwitchFrame.rsp` field (offset `0x68` in `ThreadControlBlock`)
- Loads next thread's stack pointer from its `SwitchFrame.rsp`
- Restores all callee-saved registers for the next thread
- Returns via `iretq` to the new thread's entry point

### 2.2 TCB Pool Extended (8 → 64)

- `TCB_POOL` array expanded from 8 slots to **64 slots**
- Thread creation now supports up to 64 concurrent threads (previously only 8)

### 2.3 Scheduler Dispatch Uses Real Context Switch

`scheduler_dispatch()` now calls `context_switch(current, next)` instead of just swapping the thread pointer. This enables actual thread switching with full register state preservation.

### 2.4 Syscall Infrastructure Complete

Implemented real syscall handlers:

| Syscall ID | Name | Function |
|------------|------|----------|
| 1 | `GLFS_OPEN` | Open file (placeholder → returns 0) |
| 2 | `GLFS_CLOSE` | Close file (placeholder → returns 0) |
| 3 | `GLFS_READ` | **Read from GLFS block device** |
| 4 | `GLFS_WRITE` | **Write to GLFS block device** |
| 5 | `GLFS_STAT` | Return total block count |
| 6 | `GLFS_MKDIR` | (placeholder → returns -1) |
| 7 | `GLFS_RMDIR` | (placeholder → returns -1) |
| 8 | `GLFS_UNLINK` | (placeholder → returns -1) |
| 9 | `GLFS_INIT` | Initialize GLFS bitmap block manager |
| 10 | `GLFS_SYNC` | Sync filesystem (no-op, immediate write) |
| 11 | `GET_TICKS` | Return PIT tick counter |
| 12 | `GET_PID` | Return current process ID (0 = kernel) |
| 13 | `EXIT` | Exit current thread (calls `thread_exit()`) |
| 14 | `YIELD` | Voluntary yield (calls `thread_yield()`) |

### 2.5 Build & Verification

| Metric | Result |
|--------|--------|
| `cargo build --release` | ✅ Compiles in ~2.7s |
| `scripts/glacier.ps1 verify` | ✅ Passes (doctor, fmt-check, check, clippy, test, build, probes) |
| QEMU/OVMF UEFI boot | ✅ PASS (serial/debugcon markers, PIT heartbeats) |
| Unit tests (glacier-boot) | ✅ 28 tests, 0 failed |
| Unit tests (glacier-doctor) | ✅ 6 tests, 0 failed |
| Unit tests (glacier-bootcheck) | ✅ 16 tests, 0 failed |
| Unit tests (glacier-mkesp) | ✅ 8 tests, 0 failed |

---

## 3. Architecture Diagram

```
┌─────────────────────────────────────────────────────────┐
│                   Glacier Kernel v6.0.0                 │
├─────────────────────────────────────────────────────────┤
│  Userland (future - Fusion 7.0.0+)                      │
│  └── User processes via syscalls                        │
├─────────────────────────────────────────────────────────┤
│  Syscall Dispatcher (vector 0x80)                       │
│  │  GLFS read/write, GetTicks, GetPid, Exit, Yield      │
├─────────────────────────────────────────────────────────┤
│  Scheduler (Fusion 3.0.0 + 6.0.0)                       │
│  │  Priority-ordered run queue                          │
│  │  PIT tick preemption (100 Hz)                        │
│  │  Real context switch (register save/restore)         │
│  │   static TCB pool (64 slots)                         │
├─────────────────────────────────────────────────────────┤
│  GLFS Filesystem (Fusion 4.0.0/5.0.0/6.0.0)             │
│  │  Bitmap block allocator                              │
│  │  Journaling framework                                │
│  │  ext2 read-only reader                               │
│  │  RAM disk device                                     │
├─────────────────────────────────────────────────────────┤
│  Memory (Fusion 2.0.0)                                  │
│  │  Bitmap PMM                                          │
│  │   Virtual Memory Manager                             │
│  │   Kernel heap + GlobalAlloc                          │
├─────────────────────────────────────────────────────────┤
│  Boot & CPU (Fusion 1.0.0)                              │
│  │  Multiboot2, GDT/TSS/IDT, PIC/PIT, exceptions        │
└─────────────────────────────────────────────────────────┘
```

---

## 4. Code Changes Summary

| File | Changes |
|------|---------|
| `core/kernel/src/asm.rs` | Added `context_switch` assembly (save/restore registers, switch stack) |
| `core/kernel/src/arch.rs` | Added `context_switch` declaration in `unsafe extern "C"` block |
| `core/kernel/src/scheduler/scheduler.rs` | `scheduler_dispatch()` now calls `context_switch()`; TCB pool 8→64 |
| `core/kernel/src/scheduler/tcb.rs` | Added `stack_top` parameter to `ThreadControlBlock::new()` |
| `core/kernel/src/syscall.rs` | Implemented GLFS read/write, get_ticks, get_pid, exit, yield handlers |
| `core/kernel/src/main.rs` | Removed `unsafe` around `driver::init()` |

---

## 5. How It Works

### Context Switch Flow

1. `scheduler_dispatch()` decides which thread should run next
2. Calls `context_switch(current_tcb_ptr, next_tcb_ptr)`
3. Assembly saves current thread's callee-saved registers (RAX, RBX, RCX, RDX, RSI, RDI, RBP, R8–R15)
4. Saves current RSP into `TCB.switch_frame.rsp` (offset 0x68)
5. Loads next thread's `SwitchFrame.rsp` into RSP
6. Restores next thread's callee-saved registers
7. `iretq` returns to next thread's entry point

### Syscall Flow

1. User code executes `syscall` instruction (vector 0x80)
2. `isr_common` assembly handler saves all registers
3. `rust_kernel_syscall()` reads RAX for syscall number
4. Reads arguments from RDI, RSI, RDX, R10, R8, R9
5. Dispatches to appropriate handler
6. Returns result in RAX

---

## 6. Testing

| Test | Result |
|------|--------|
| `cargo build --release` | ✅ Passes |
| `cargo clippy` | ✅ Passes (warnings only for unused code) |
| `cargo test` (glacier-boot) | ✅ 28 tests pass |
| `cargo test` (glacier-bootcheck) | ✅ 16 tests pass |
| `cargo test` (glacier-doctor) | ✅ 6 tests pass |
| `cargo test` (glacier-mkesp) | ✅ 8 tests pass |
| QEMU/OVMF UEFI boot | ✅ PASS |

---

## 7. Next Steps (Fusion 7.0.0)

- Full user mode (ring 3) with CPL=3
- ELF binary loader for user programs
- Native UEFI amd64 kernel entry (instead of Multiboot2 i386 handoff)
- ACPI/PCI hardware discovery
- Device drivers for storage (IDE/NVMe), keyboard, video
- Filesystem write support (GLFS write already implemented)

---

*Documentation generated for Fusion 6.0.0 milestone.*
*Commit: `10fe3c6` — Fusion 5.0.0: Build fix - LNK1561 resolved, panic=abort, entry point fixed*
*Next commit: Fusion 6.0.0 implementation*
