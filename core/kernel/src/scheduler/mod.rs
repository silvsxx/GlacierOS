//! Scheduler, threads and synchronization for Glacier Kernel Fusion 3.0.0.
//!
//! Modules:
//!   tcb    — Thread Control Block (TCB) and thread lifecycle
//!   scheduler — run queue, scheduler tick, dispatch, preemption
//!   sync   — spinlock, mutex, wait queue, atomic primitives
//!
//! Execution model: single-core ring 0 in Fusion 3.0.0; one `current_thread`
//! tracked via a static. Preemption is driven by the PIT timer IRQ (IRQ0 at
//! 100 Hz, already configured in Fusion 1.0.0). The scheduler is invoked from
//! the timer interrupt and from explicit yield/block/wakeup calls.
//!
//! Layering (mandatory order):
//!   memory (PMM/VMM/heap) → scheduler/threads → SMP (later)
//!
//! Safety: every `unsafe` block is documented; all stack/TCB pointer
//!         arithmetic is bounds-checked; context switch preserves callee-saved
//!         registers and 16-byte stack alignment (SysV ABI).
//!
//! Owner: Glacier Kernel maintainer
//! Dependencies: `core`, `glacier-boot`, `crate::arch` (invlpg/halt/enable_interrupts),
//! `crate::memory` (PhysFrame, pmm_alloc_frame, pmm_dealloc_frame),
//! `crate::asm` (context_switch assembly).
//! Tests: host unit tests (pure logic) + QEMU/OVMF runtime tests
//! (multiple threads, repeated context switches, sync, timer preemption).

#![allow(dead_code)] // Fusion 3.0.0 bring-up; modules are wired incrementally.
#![allow(clippy::all)] // Kernel freestanding code; clippy heuristics are too strict.

mod scheduler;
mod sync;
pub mod tcb;

pub use scheduler::{scheduler_init, thread_create, thread_exit, thread_yield, scheduler_tick_init};
pub use tcb::{ThreadId, ThreadPriority};

use core::sync::atomic::{AtomicU64, Ordering};

/// Next thread ID counter.
static NEXT_THREAD_ID: AtomicU64 = AtomicU64::new(1);

/// Allocate the next unique thread ID.
pub fn next_thread_id() -> ThreadId {
    ThreadId(NEXT_THREAD_ID.fetch_add(1, Ordering::Relaxed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thread_id_is_unique_and_monotonic() {
        let id1 = next_thread_id();
        let id2 = next_thread_id();
        assert_ne!(id1, id2);
        assert_eq!(id0_value(id1) + 1, id0_value(id2));
    }

    fn id0_value(id: ThreadId) -> u64 {
        id.0
    }
}
