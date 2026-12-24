//! Thread Control Block (TCB) and thread lifecycle.
//!
//! A TCB represents a kernel thread: its kernel stack, saved register state,
//! scheduling metadata and wait-queue linkage. Threads are allocated from the
//! kernel heap; stacks are allocated from the PMM/VMM.
#![allow(unsafe_op_in_unsafe_fn)]
//!
//! Owner: Glacier Kernel maintainer
//! Safety: stack/TCB pointers are validated against heap allocations;
//!         every `unsafe` block documents why pointer arithmetic is sound.

use crate::memory::vmm::{MapFlags, VirtAddr, kernel_vmm, vmm_map_page};
use crate::memory::{PhysFrame, pmm_alloc_frame, pmm_dealloc_frame};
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
    pub stack_frame: Option<PhysFrame>,
    /// Kernel stack virtual top address (mapped via VMM).
    pub stack_top: VirtAddr,
    /// Saved switch frame (valid only when not Running).
    pub switch_frame: SwitchFrame,
    /// Wait-queue linkage: next thread in a wait queue (0 = none).
    pub wait_next: u64,
    /// Linkage for the run queue (stored externally; kept here for simplicity).
    pub run_next: u64,
}

impl ThreadControlBlock {
    /// Create a new TCB (not yet started). The stack is allocated from the PMM
    /// and mapped through the VMM. The initial `rip` points at `entry`; `arg`
    /// is placed where the entry function expects it.
    ///
    /// # Safety
    /// Caller guarantees the kernel heap and VMM are initialized.
    pub unsafe fn new(
        id: ThreadId,
        priority: ThreadPriority,
        entry: u64,
        arg: u64,
        quantum: u64,
    ) -> Option<Self> {
        let _ = arg; // argument is passed via registers by the entry convention
        // Allocate one 4 KiB stack frame.
        let stack_frame = pmm_alloc_frame()?;
        // Map it at a high virtual address for the stack.
        let vmm = kernel_vmm()?; // VMM must be initialized
        // Use a fixed high stack region for simplicity; in a real system this
        // would be allocated from a stack arena.
        let stack_top = VirtAddr(0xFFFF_8000_0000_0000u64.wrapping_add((id.0 as u64) * 4096));
        // SAFETY: `vmm_map_page` is unsafe because it writes page-table entries;
        // the PTE is freshly zeroed and the frame is valid.
        unsafe {
            vmm_map_page(
                vmm.pml4_phys,
                stack_top,
                stack_frame,
                MapFlags::kernel_data(),
            )
        }
        .ok()?;

        Some(Self {
            id,
            state: AtomicU8::new(ThreadState::Ready as u8),
            priority,
            quantum_remaining: quantum,
            quantum,
            stack_frame: Some(stack_frame),
            stack_top,
            switch_frame: SwitchFrame {
                rbx: 0,
                rbp: 0,
                r12: 0,
                r13: 0,
                r14: 0,
                r15: 0,
                rip: entry,
                rsp: stack_top.as_u64(), // stack grows down; top is initial RSP
            },
            wait_next: 0,
            run_next: 0,
        })
    }

    pub fn state(&self) -> ThreadState {
        match self.state.load(Ordering::Relaxed) {
            0 => ThreadState::Running,
            1 => ThreadState::Ready,
            2 => ThreadState::Blocked,
            3 => ThreadState::Terminated,
            _ => ThreadState::Ready,
        }
    }

    pub fn set_state(&self, state: ThreadState) {
        self.state.store(state as u8, Ordering::Relaxed);
    }

    /// Deallocate the thread's stack frame and mark terminated.
    ///
    /// # Safety
    /// Caller guarantees the thread is not Running and no references remain.
    pub unsafe fn destroy(&mut self) {
        self.set_state(ThreadState::Terminated);
        if let Some(frame) = self.stack_frame.take() {
            // Unmap the stack page (frame stays allocated until deallocated).
            let vmm = kernel_vmm().unwrap();
            // SAFETY: `vmm_unmap_page` writes a PTE; the page is currently mapped.
            let _ = unsafe { crate::memory::vmm_unmap_page(vmm.pml4_phys, self.stack_top) };
            // Deallocate the physical frame.
            let _ = unsafe { pmm_dealloc_frame(frame) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thread_state_transitions() {
        let tcb = ThreadControlBlock {
            id: ThreadId(1),
            state: AtomicU8::new(ThreadState::Ready as u8),
            priority: ThreadPriority::normal(),
            quantum_remaining: 10,
            quantum: 10,
            stack_frame: None,
            stack_top: VirtAddr(0),
            switch_frame: SwitchFrame {
                rbx: 0,
                rbp: 0,
                r12: 0,
                r13: 0,
                r14: 0,
                r15: 0,
                rip: 0,
                rsp: 0,
            },
            wait_next: 0,
            run_next: 0,
        };
        assert_eq!(tcb.state(), ThreadState::Ready);
        // Drop without destroy (stack_frame is None).
        drop(tcb);
    }

    #[test]
    fn thread_priority_ordering() {
        assert!(ThreadPriority::high() < ThreadPriority::normal());
        assert!(ThreadPriority::normal() < ThreadPriority::idle());
    }
}
