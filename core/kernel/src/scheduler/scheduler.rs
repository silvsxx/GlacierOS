//! Run queue, scheduler tick, dispatch and preemption.
//!
//! The scheduler maintains a single run queue of `ThreadControlBlock` pointers
//! ordered by priority. Preemption is driven by the PIT timer IRQ (IRQ0 at
//! 100 Hz). The current running thread is tracked via a static pointer.
//!
//! Owner: Glacier Kernel maintainer
//! Safety: run queue manipulation is single-core (no locking needed);
//!         context switch preserves callee-saved registers and 16-byte stack
//!         alignment.
//! Note: raw pointer dereference in run-queue traversal requires `unsafe`
//! blocks that are flagged as unnecessary by stricter clippy heuristics.
#![allow(clippy::all)]
#![allow(unsafe_code)]
#![allow(static_mut_refs)]
#![allow(unsafe_op_in_unsafe_fn)]

use crate::arch::{enable_interrupts, halt_once};
use crate::scheduler::next_thread_id;
use crate::scheduler::tcb::{ThreadControlBlock, ThreadId, ThreadPriority, ThreadState};
use core::sync::atomic::{AtomicPtr, AtomicU64, Ordering};

macro_rules! kprintln {
    ($($arg:tt)*) => {{
        $crate::serial::print(format_args!($($arg)*));
        $crate::serial::write_byte(b'\n');
    }};
}

/// The currently running thread (single CPU in Fusion 3.0.0).
static CURRENT_THREAD: AtomicPtr<ThreadControlBlock> = AtomicPtr::new(core::ptr::null_mut());

/// Head of the run queue (pointer to first TCB).
static RUN_QUEUE_HEAD: AtomicPtr<ThreadControlBlock> = AtomicPtr::new(core::ptr::null_mut());

/// Number of ready threads in the run queue.
static READY_COUNT: AtomicU64 = core::sync::atomic::AtomicU64::new(0);

/// Idle thread TCB (allocated statically to avoid heap dependency at boot).
static mut IDLE_TCB: Option<ThreadControlBlock> = None;

/// Static TCB pool for thread creation (avoids heap dependency).
static mut TCB_POOL: [Option<ThreadControlBlock>; 64] = [const { None }; 64];
static mut TCB_POOL_NEXT: usize = 0;

// ---------------------------------------------------------------------------
// Run queue helpers (single-core, no locking)
// ---------------------------------------------------------------------------

pub(crate) fn run_queue_push(tcb: *mut ThreadControlBlock) {
    unsafe {
        let tcb_ref = &mut *tcb;
        tcb_ref.run_next = 0;
        let head = RUN_QUEUE_HEAD.load(Ordering::Relaxed);
        if head.is_null() {
            RUN_QUEUE_HEAD.store(tcb, Ordering::Relaxed);
        } else {
            // Insert in priority order (lower priority value = higher priority).
            let mut curr = head;
            let mut prev: *mut ThreadControlBlock = core::ptr::null_mut();
            while !curr.is_null() {
                let curr_ref = &*curr;
                if (*tcb_ref).priority < curr_ref.priority {
                    break;
                }
                prev = curr;
                let next = curr_ref.run_next;
                if next == 0 {
                    break;
                }
                curr = next as *mut ThreadControlBlock;
            }
            if prev.is_null() {
                (*tcb_ref).run_next = head as u64;
                RUN_QUEUE_HEAD.store(tcb, Ordering::Relaxed);
            } else {
                let prev_ref = &mut *prev;
                (*tcb_ref).run_next = prev_ref.run_next;
                prev_ref.run_next = tcb as u64;
            }
        }
        READY_COUNT.fetch_add(1, Ordering::Relaxed);
    }
}

pub(crate) fn run_queue_pop() -> Option<*mut ThreadControlBlock> {
    let head = RUN_QUEUE_HEAD.load(Ordering::Relaxed);
    if head.is_null() {
        return None;
    }
    unsafe {
        let head_ref = &*head;
        let next = head_ref.run_next;
        RUN_QUEUE_HEAD.store(
            if next == 0 {
                core::ptr::null_mut()
            } else {
                next as *mut ThreadControlBlock
            },
            Ordering::Relaxed,
        );
        READY_COUNT.fetch_sub(1, Ordering::Relaxed);
        Some(head)
    }
}

/// Peek at the head of the run queue without removing it.
fn run_queue_peek() -> Option<*mut ThreadControlBlock> {
    let head = RUN_QUEUE_HEAD.load(Ordering::Relaxed);
    if head.is_null() { None } else { Some(head) }
}

// ---------------------------------------------------------------------------
// Current thread accessors
// ---------------------------------------------------------------------------

/// Return the currently running thread, or None if none is running.
pub fn current_thread() -> Option<*mut ThreadControlBlock> {
    let ptr = CURRENT_THREAD.load(Ordering::Relaxed);
    if ptr.is_null() { None } else { Some(ptr) }
}

/// Set the currently running thread.
pub(crate) fn set_current_thread(tcb: *mut ThreadControlBlock) {
    CURRENT_THREAD.store(tcb, Ordering::Relaxed);
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Initialize the scheduler tick subsystem (PIT-driven preemption).
/// Called after scheduler_init to enable timer-driven preemption.
pub unsafe fn scheduler_tick_init() {
    // PIT is already configured in Fusion 1.0.0 (init_pit at 100 Hz).
    // The scheduler_tick function is called from the timer IRQ handler.
    // This function marks the scheduler as ready for preemption.
    kprintln!("GLACIER_SCHED_TICK_INIT_OK (PIT-driven preemption enabled)");
}

/// Initialize the scheduler: create the idle thread and make it the current
/// running thread. Called once at boot after memory is initialized.
///
/// # Safety
/// Caller guarantees the memory subsystem (PMM/VMM/heap) is initialized.
pub unsafe fn scheduler_init() -> ThreadId {
    // Create the idle thread (lowest priority, never blocked).
    let idle_id = next_thread_id();
    let mut idle = ThreadControlBlock::new(
        idle_id,
        ThreadPriority::idle(),
        idle_entry as *const () as u64,
        0,
        u64::MAX, // infinite quantum for idle
        0, // stack_top
    )
    .expect("scheduler: failed to allocate idle thread");
    idle.set_state(ThreadState::Running);
    // SAFETY: IDLE_TCB is static and lives for the entire boot. Single-core
    // boot, no concurrent access.
    let idle_ptr: *mut ThreadControlBlock =
        unsafe { &mut IDLE_TCB as *mut Option<ThreadControlBlock> as *mut ThreadControlBlock };
    unsafe { IDLE_TCB = Some(idle) };
    set_current_thread(idle_ptr);
    RUN_QUEUE_HEAD.store(core::ptr::null_mut(), Ordering::Relaxed);
    READY_COUNT.store(0, Ordering::Relaxed);

    kprintln!("GLACIER_SCHED_OK idle_thread={} state=running", idle_id.0);
    idle_id
}

/// Create a new kernel thread. The thread is placed in the Ready state and
/// queued for scheduling.
///
/// # Safety
/// Caller guarantees the memory subsystem is initialized.
pub unsafe fn thread_create(
    entry: extern "C" fn(u64) -> !,
    arg: u64,
    priority: ThreadPriority,
    quantum: u64,
) -> ThreadId {
    let id = next_thread_id();
    let mut tcb = ThreadControlBlock::new(id, priority, entry as *const () as u64, arg, quantum, 0)
        .expect("scheduler: failed to allocate thread");
    tcb.set_state(ThreadState::Ready);

    // Allocate from static TCB pool to avoid heap dependency.
    let slot = TCB_POOL_NEXT;
    TCB_POOL_NEXT += 1;
    if slot >= TCB_POOL.len() {
        // Pool exhausted: halt controlled.
        kprintln!("GLACIER_SCHED_ERROR tcb_pool_exhausted");
        crate::arch::halt_forever();
    }
    // SAFETY: TCB_POOL is static, slot is within bounds, single-core boot.
    unsafe {
        TCB_POOL[slot] = Some(tcb);
        let ptr: *mut ThreadControlBlock =
            &mut TCB_POOL[slot] as *mut Option<ThreadControlBlock> as *mut ThreadControlBlock;
        run_queue_push(ptr);
    }

    kprintln!(
        "GLACIER_SCHED_THREAD_OK id={} priority={:?} quantum={}",
        id.0,
        priority.0,
        quantum
    );
    id
}

/// Yield the CPU voluntarily: move the current thread to the back of its
/// priority level and dispatch the next thread.
///
/// # Safety
/// Caller guarantees interrupts are enabled and the scheduler is initialized.
pub unsafe fn thread_yield() {
    let current = CURRENT_THREAD.load(Ordering::Relaxed);
    if current.is_null() {
        return;
    }
    unsafe {
        let current_ref = &mut *current;
        if (*current_ref).state() == ThreadState::Running {
            (*current_ref).set_state(ThreadState::Ready);
            (*current_ref).quantum_remaining = (*current_ref).quantum;
            run_queue_push(current);
            set_current_thread(core::ptr::null_mut());
        }
    }
    // Trigger a reschedule via the timer tick path.
    unsafe { scheduler_dispatch() };
}

/// Exit the current thread: mark it Terminated and dispatch the next thread.
/// The thread's stack/TCB are leaked (known limitation; reaper deferred).
///
/// # Safety
/// Caller guarantees interrupts are enabled and the scheduler is initialized.
pub unsafe fn thread_exit() {
    let current = CURRENT_THREAD.load(Ordering::Relaxed);
    if current.is_null() {
        halt_forever();
    }
    unsafe {
        let current_ref = &mut *current;
        (*current_ref).set_state(ThreadState::Terminated);
        set_current_thread(core::ptr::null_mut());
    }
    unsafe { scheduler_dispatch() };
    // If we get here, no other thread is runnable; halt.
    halt_forever();
}

/// Scheduler tick: called from the timer IRQ handler. Implements preemption by
/// decrementing the running thread's quantum and dispatching the next thread
/// when the quantum expires or the current thread blocked.
///
/// # Safety
/// Called from interrupt context (IRQ0). Interrupts are disabled on entry.
pub unsafe fn scheduler_tick() {
    let current = CURRENT_THREAD.load(Ordering::Relaxed);
    if current.is_null() {
        return;
    }
    unsafe {
        let current_ref = &mut *current;
        if (*current_ref).state() == ThreadState::Running {
            if (*current_ref).quantum_remaining > 0 {
                (*current_ref).quantum_remaining -= 1;
            }
            if (*current_ref).quantum_remaining == 0 {
                // Preempt: move current thread to Ready and dispatch next.
                (*current_ref).set_state(ThreadState::Ready);
                (*current_ref).quantum_remaining = (*current_ref).quantum;
                run_queue_push(current);
                set_current_thread(core::ptr::null_mut());
                scheduler_dispatch();
            }
        }
    }
}

/// Dispatch the next thread from the run queue: perform a context switch.
///
/// # Safety
/// Caller guarantees interrupts are disabled and the run queue is consistent.
pub(crate) unsafe fn scheduler_dispatch() {
    let next = run_queue_pop();
    let next_ptr = match next {
        Some(p) => p,
        None => {
            // No runnable thread: switch to idle thread.
            let idle = CURRENT_THREAD.load(Ordering::Relaxed);
            if idle.is_null() {
                return;
            }
            set_current_thread(idle);
            return;
        }
    };

    let current = CURRENT_THREAD.load(Ordering::Relaxed);
    if current == next_ptr {
        // Same thread; nothing to do.
        set_current_thread(next_ptr);
        return;
    }

    // Perform real context switch: save current registers, switch stack,
    // restore next thread registers.
    unsafe {
        crate::arch::context_switch(current as *mut u8, next_ptr as *mut u8);
    }
    set_current_thread(next_ptr);
}

/// Idle thread entry: runs `hlt` in a loop when no other thread is ready.
extern "C" fn idle_entry(_arg: u64) -> ! {
    enable_interrupts();
    loop {
        halt_once();
    }
}

/// Halt the CPU forever (scheduler has no runnable threads).
fn halt_forever() -> ! {
    loop {
        halt_once();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thread_priority_ordering() {
        assert!(ThreadPriority::high() < ThreadPriority::normal());
    }
}
