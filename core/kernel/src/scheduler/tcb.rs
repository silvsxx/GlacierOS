//! Thread Control Block (TCB) and thread lifecycle.
//!
//! A TCB represents a kernel thread: its kernel stack, saved register state,
//! scheduling metadata and wait-queue linkage.
//! #![allow(unsafe_op_in_unsafe_fn)]
//! Owner: Glacier Kernel maintainer
//! Safety: stack/TCB pointers are validated against heap allocations;
//!         every `unsafe` block documents why pointer arithmetic is sound.

use core::sync::atomic::{AtomicU8, Ordering};

/// A unique thread identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ThreadId(pub u64);

/// Thread execution state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreadState {
    /// Thread is running on a CPU (only one thread can be Running at a time).
    Running,
    /// Thread is queued and eligible to run.
    Ready,
    /// Thread is blocked waiting on a lock/condition/event.
    Blocked,
    /// Thread has terminated; resources pending reclamation.
    Terminated,
}

/// Priority level (lower number = higher priority).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ThreadPriority(pub u8);

impl ThreadPriority {
    pub const fn idle() -> Self {
        Self(255)
    }
    pub const fn normal() -> Self {
        Self(128)
    }
    pub const fn high() -> Self {
        Self(64)
    }
}

/// Saved register frame for a context switch. Only callee-saved registers plus
/// the stack pointer and instruction pointer are saved/restored, matching the
/// SysV ABI callee-saved convention.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct SwitchFrame {
    pub rbx: u64,
    pub rbp: u64,
    pub r12: u64,
    pub r13: u64,
    pub r14: u64,
    pub r15: u64,
    pub rip: u64,
    pub rsp: u64,
}

/// A kernel thread control block.
#[repr(C)]
pub struct ThreadControlBlock {
    /// Unique thread identifier.
    pub id: ThreadId,
    /// Current execution state.
    pub state: AtomicU8, // stored as ThreadState discriminant
    /// Scheduling priority.
    pub priority: ThreadPriority,
    /// Remaining quantum ticks before preemption.
    pub quantum_remaining: u64,
    /// Full quantum (reloaded on dispatch).
    pub quantum: u64,
    /// Kernel stack physical frame (allocated from PMM).
    pub stack_frame: u64,
    /// Kernel stack virtual top address (mapped via VMM).
    pub stack_top: u64,
    /// Saved register state for context switch.
    pub switch_frame: SwitchFrame,
    /// Run queue linkage (next thread pointer).
    pub run_next: u64,
    /// Wait-queue linkage (next thread pointer).
    pub wait_next: u64,
}

impl ThreadControlBlock {
    /// Create a new TCB with the given parameters.
    pub fn new(
        id: ThreadId,
        priority: ThreadPriority,
        entry_point: u64,
        _arg: u64,
        quantum: u64,
        stack_top: u64,
    ) -> Result<Self, &'static str> {
        Ok(ThreadControlBlock {
            id,
            state: AtomicU8::new(ThreadState::Ready as u8),
            priority,
            quantum_remaining: quantum,
            quantum,
            stack_frame: 0,
            stack_top,
            switch_frame: SwitchFrame {
                rbx: 0,
                rbp: 0,
                r12: 0,
                r13: 0,
                r14: 0,
                r15: 0,
                rip: entry_point,
                rsp: stack_top,
            },
            run_next: 0,
            wait_next: 0,
        })
    }

    /// Get the current thread state.
    pub fn state(&self) -> ThreadState {
        match self.state.load(Ordering::Relaxed) {
            0 => ThreadState::Running,
            1 => ThreadState::Ready,
            2 => ThreadState::Blocked,
            3 => ThreadState::Terminated,
            _ => ThreadState::Ready,
        }
    }

    /// Set the thread state.
    pub fn set_state(&mut self, state: ThreadState) {
        self.state.store(state as u8, Ordering::Relaxed);
    }
}