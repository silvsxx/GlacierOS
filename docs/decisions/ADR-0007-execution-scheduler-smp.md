# ADR-0007: Execution, Scheduler & SMP (Fusion 3.0.0)

- **Status:** Accepted (Fusion 3.0.0)
- **Date:** 2026-12-24
- **Branch:** `aurora` (permanent development branch)
- **Depends on:** Fusion 2.0.0 (accepted; PMM/VMM/heap available)
- **Related:** `docs/architecture/MEMORY_MODEL.md`, `docs/releases/FUSION_ROADMAP.md`, `core/kernel/src/scheduler/`

## Context

Fusion 2.0.0 provides a working PMM (bitmap frame allocator), VMM (4-level page
tables with permissions) and kernel heap (linked-list allocator + `GlobalAlloc`).
The kernel can allocate frames, map pages and run `Box`/`Vec`. However, the
kernel is still single-threaded: there is one execution context (the `main`
loop in `glacier_kernel_main`), no thread control blocks, no context switch,
no scheduler, no synchronization primitives and no timer preemption.

Fusion 3.0.0 adds the execution foundation: threads, context switching,
scheduler, synchronization, timer preemption and an idle thread. SMP (multiple
vCPUs) is designed but not yet implemented; per-CPU data structures and AP
startup are deferred to a later SMP-specific effort.

## Decision

### 1. Thread model (TCB)

- Each thread is represented by a `ThreadControlBlock` (TCB) containing:
  - Kernel stack pointer (top of the thread's kernel stack)
  - Saved register frame (callee-saved registers + instruction pointer)
  - Thread state (Running, Ready, Blocked, Terminated)
  - Priority and scheduling metadata
  - Wait queue linkage (for blocking on locks/conditions)
  - Allocation back-pointer (frames/pages owned by the thread, for cleanup)
- TCBs are allocated from the kernel heap (`Box<ThreadControlBlock>`).
- Kernel stacks are allocated from the PMM/VMM (one 4 KiB page per stack in
  Fusion 3.0.0; growable stacks deferred).
- No user-mode threads yet (Ring 3 is Fusion 4.0.0).

### 2. Context switch (assembly)

- A context switch saves the current thread's callee-saved registers (RBX, RBP,
  R12-R15, RSP, RFLAGS, RIP) onto its kernel stack and loads the next thread's
  saved state.
- Implemented in x86_64 assembly (`core/kernel/src/scheduler/context_switch.S`
  or inline `global_asm!` in `asm.rs`) to preserve the existing Assembly-first
  policy for CPU/ABI operations.
- The switch is triggered by the scheduler timer interrupt (IRQ0, PIT at 100 Hz)
  or an explicit yield.
- Stack alignment: 16-byte alignment before any `call` (SysV ABI).
- No floating-point/SIMD context save in Fusion 3.0.0 (deferred; FPU/SSE state
  is left as-is, meaning threads must not use x87/SSE unless explicitly
  documented).

### 3. Scheduler

- A single run queue of `ThreadControlBlock` pointers, ordered by priority
  (Fusion 3.0.0: static priority, no dynamic adjustment).
- The scheduler is invoked from the timer IRQ handler (preemption) and from
  explicit yield/block/wakeup calls.
- Scheduling algorithm: priority-based round-robin within each priority level.
- The current running thread is tracked via a per-CPU `current_thread` pointer
  (single CPU in Fusion 3.0.0; per-CPU array in SMP).
- Thread creation: `thread_create(entry, arg, priority) -> ThreadId`.
- Thread exit: `thread_exit()` marks the thread Terminated and schedules the
  next thread; stack/TCB cleanup is deferred to a reaper (Fusion 3.0.0: leak
  on exit, documented as known limitation).

### 4. Synchronization primitives

- **Spinlock:** `SpinLock<T>` — acquire spins with `pause` instruction; IRQ-safe
  variant disables interrupts around the critical section. Documented lock
  ordering to prevent deadlocks.
- **Mutex:** `Mutex<T>` — blocking mutex backed by a wait queue; holder blocks
  on contention and is woken on release. Not usable in interrupt context.
- **Atomic:** `AtomicU32`/`AtomicU64` wrappers over `core::sync::atomic` for
  lock-free counters (e.g., tick counter already exists in `arch.rs`).
- **Wait queue:** `WaitQueue` — threads block on a queue and are woken by
  `wake_one()`/`wake_all()`. Used by mutex and future subsystems.
- Lock ordering rule: always acquire locks in a globally documented order;
  no lock may be held while calling into the scheduler that might block.

### 5. Timer preemption

- The existing PIT at 100 Hz (from Fusion 1.0.0) drives the scheduler tick.
- On each timer IRQ, the scheduler increments a per-thread quantum counter.
- When the quantum expires, the running thread is preempted: its state is set
  to Ready, it is enqueued at the tail of its priority level, and the next
  thread is dispatched via context switch.
- Threads can voluntarily yield via `thread_yield()`.

### 6. Idle thread

- A dedicated idle thread runs when no other thread is Ready.
- The idle thread executes `hlt` in a loop (same as the Fusion 1.0.0 controlled
  idle) and is never blocked or terminated.
- The idle thread has the lowest priority and is always Ready.

### 7. Initialization order

```
Fusion 2.0.0 done
  -> scheduler_init(): allocate idle TCB, initialize run queue
  -> thread_create() for any early kernel threads
  -> enable timer interrupts (PIT already running from Fusion 1.0.0)
  -> first context switch to the first scheduled thread
  -> scheduler runs from timer IRQ (preemption) + explicit yields
```

### 8. What is explicitly out of scope for Fusion 3.0.0

- SMP / AP startup / per-CPU data beyond `current_thread` (single CPU).
- User-mode threads / Ring 3 (Fusion 4.0.0).
- FPU/SSI context save/restore (deferred).
- Priority inheritance / priority ceiling (documented as future work).
- Thread cancellation / clean stack reclamation (leak on exit documented).
- Read-write locks, condition variables, semaphores (deferred; mutex+wait
  queue sufficient).

## Alternatives considered

1. **Fully preemptive scheduler with quantum from the start.**
   - Chosen: timer IRQ preemption is simple and matches the existing PIT
     infrastructure from Fusion 1.0.0.
2. **Cooperative-only scheduler (no preemption).**
   - Rejected: the directive requires timer preemption for Fusion 3.0.0.
3. **Linked-list run queue vs priority array.**
   - Chosen: linked list ordered by priority; simple and sufficient for the
     small thread counts in Fusion 3.0.0.
4. **Save full FPU/SSE state on context switch.**
   - Rejected: not needed for Fusion 3.0.0 (no FPU-using threads); documented
     as a known limitation.

## Consequences

### Positive

- Real multi-threaded execution with context switching in QEMU/OVMF.
- Preemption via the existing PIT timer; no new hardware dependencies.
- Synchronization primitives with documented lock ordering.
- Builds on the PMM/VMM/heap from Fusion 2.0.0 (stacks/TCBs from heap).

### Negative / risks

- No FPU/SSE context save: threads using x87/SSE will corrupt state.
- Thread exit leaks stack/TCB (documented; reaper deferred).
- Single CPU only; no SMP yet.
- More `unsafe` surface (context switch assembly, raw stack pointers,
  TCB linkage); every `unsafe` block is documented and reviewed.
- Priority-based round-robin may starve low-priority threads under load;
  documented as a known limitation.

## References

- `core/kernel/src/scheduler/` (scheduler implementation, Fusion 3.0.0)
- `core/kernel/src/asm.rs` (context switch assembly, to be added)
- `docs/architecture/MEMORY_MODEL.md` (frame/page ownership for stacks)
- `docs/releases/FUSION_3.0.0.md` (Fusion 3.0.0 report with QEMU evidence)
- `docs/releases/FUSION_ROADMAP.md` (Fusion plan)
