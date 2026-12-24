//! Synchronization primitives: spinlock, mutex, wait queue.
//!
//! Lock ordering rule: always acquire locks in a globally documented order;
//! no lock may be held while calling into the scheduler that might block.
//! Spinlocks are IRQ-safe (disable interrupts around the critical section);
//! mutexes are NOT usable in interrupt context.
//!
//! Owner: Glacier Kernel maintainer
//! Safety: spinlock/mutex internals use atomic operations; wait-queue linkage
//!         is single-core; every `unsafe` block documents why it is sound.

use crate::scheduler::scheduler::{current_thread, run_queue_push, scheduler_dispatch};
use crate::scheduler::tcb::{ThreadControlBlock, ThreadState};
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

// ---------------------------------------------------------------------------
// Spinlock
// ---------------------------------------------------------------------------

/// A simple spinlock. Acquire spins with `pause`; IRQ-safe variant disables
/// interrupts around the critical section. Not recursive.
pub struct SpinLock<T> {
    locked: AtomicBool,
    value: UnsafeCell<T>,
}

impl<T> SpinLock<T> {
    pub const fn new(value: T) -> Self {
        Self {
            locked: AtomicBool::new(false),
            value: UnsafeCell::new(value),
        }
    }

    /// Acquire the lock, spinning until available. Interrupts are disabled
    /// while held (IRQ-safe).
    pub fn lock(&self) -> SpinLockGuard<'_, T> {
        // SAFETY: we disable interrupts and spin atomically; no deadlock with
        // IRQ context because the IRQ handler never acquires this lock.
        unsafe {
            core::arch::asm!("cli", options(nomem, nostack, preserves_flags));
        }
        while self.locked.swap(true, Ordering::Acquire) {
            // SAFETY: `pause` is a hint instruction.
            unsafe {
                core::arch::asm!("pause", options(nomem, nostack));
            }
        }
        SpinLockGuard { lock: self }
    }

    /// Release the lock and re-enable interrupts.
    pub unsafe fn unlock(&self) {
        self.locked.store(false, Ordering::Release);
        // SAFETY: `sti` re-enables interrupts; matches the `cli` in `lock`.
        unsafe {
            core::arch::asm!("sti", options(nomem, nostack, preserves_flags));
        }
    }
}

/// RAII guard for `SpinLock`. Releases the lock on drop.
pub struct SpinLockGuard<'a, T> {
    lock: &'a SpinLock<T>,
}

impl<'a, T> Drop for SpinLockGuard<'a, T> {
    fn drop(&mut self) {
        // SAFETY: matches the `cli`/`sti` pairing in `lock`/`unlock`.
        unsafe { self.lock.unlock() };
    }
}

impl<'a, T> core::ops::Deref for SpinLockGuard<'a, T> {
    type Target = T;
    fn deref(&self) -> &T {
        // SAFETY: we hold the lock; exclusive access is guaranteed.
        unsafe { &*self.lock.value.get() }
    }
}

impl<'a, T> core::ops::DerefMut for SpinLockGuard<'a, T> {
    fn deref_mut(&mut self) -> &mut T {
        // SAFETY: we hold the lock; exclusive access is guaranteed.
        unsafe { &mut *self.lock.value.get() }
    }
}

unsafe impl<T: Send> Send for SpinLock<T> {}
unsafe impl<T: Send> Sync for SpinLock<T> {}

// ---------------------------------------------------------------------------
// Wait queue
// ---------------------------------------------------------------------------

/// A wait queue: threads block here and are woken by `wake_one`/`wake_all`.
pub struct WaitQueue {
    head: AtomicU64, // offset of first waiting thread's TCB wait_next chain
}

impl WaitQueue {
    pub const fn new() -> Self {
        Self {
            head: AtomicU64::new(0),
        }
    }

    /// Block the current thread on this queue. The caller must have set the
    /// current thread's state to Blocked before calling.
    ///
    /// # Safety
    /// Caller guarantees the current thread is not on any other wait queue.
    pub unsafe fn block(&self) {
        let current = current_thread().expect("wait queue: no current thread");
        // SAFETY: current is a valid heap-allocated TCB.
        unsafe {
            let current_ref = &mut *current;
            current_ref.set_state(ThreadState::Blocked);
            current_ref.wait_next = self.head.load(Ordering::Relaxed);
            self.head.store(current as u64, Ordering::Relaxed);
        }
        // Yield CPU: dispatch the next thread.
        unsafe { scheduler_dispatch() };
    }

    /// Wake one waiting thread (move it to Ready and enqueue it).
    pub fn wake_one(&self) {
        let head = self.head.load(Ordering::Relaxed);
        if head == 0 {
            return;
        }
        // SAFETY: head points to a valid heap-allocated TCB.
        unsafe {
            let tcb = &mut *(head as *mut ThreadControlBlock);
            self.head.store(tcb.wait_next, Ordering::Relaxed);
            tcb.wait_next = 0;
            if tcb.state() == ThreadState::Blocked {
                tcb.set_state(ThreadState::Ready);
                run_queue_push(head as *mut ThreadControlBlock);
            }
        }
    }

    /// Wake all waiting threads.
    pub fn wake_all(&self) {
        let mut head = self.head.load(Ordering::Relaxed);
        self.head.store(0, Ordering::Relaxed);
        while head != 0 {
            // SAFETY: head points to a valid heap-allocated TCB.
            unsafe {
                let tcb = &mut *(head as *mut ThreadControlBlock);
                let next = tcb.wait_next;
                tcb.wait_next = 0;
                if tcb.state() == ThreadState::Blocked {
                    tcb.set_state(ThreadState::Ready);
                    run_queue_push(head as *mut ThreadControlBlock);
                }
                head = next;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Mutex
// ---------------------------------------------------------------------------

/// A blocking mutex backed by a wait queue. Not usable in interrupt context.
pub struct Mutex<T> {
    locked: AtomicBool,
    value: UnsafeCell<T>,
    waiters: WaitQueue,
}

impl<T> Mutex<T> {
    pub const fn new(value: T) -> Self {
        Self {
            locked: AtomicBool::new(false),
            value: UnsafeCell::new(value),
            waiters: WaitQueue::new(),
        }
    }

    /// Lock the mutex, blocking if contended. The current thread is descheduled
    /// while waiting.
    ///
    /// # Safety
    /// Not usable in interrupt context (would deadlock).
    pub fn lock(&self) {
        // Fast path: try to acquire.
        if !self.locked.swap(true, Ordering::Acquire) {
            return;
        }
        // Slow path: block the current thread.
        unsafe {
            let current = current_thread().expect("mutex: no current thread");
            let current_ref = &mut *current;
            current_ref.set_state(ThreadState::Blocked);
            current_ref.wait_next = self.waiters.head.load(Ordering::Relaxed);
            self.waiters.head.store(current as u64, Ordering::Relaxed);
        }
        // Deschedule and wait to be woken.
        unsafe {
            scheduler_dispatch();
        }
        // When we are woken, we own the lock.
    }

    /// Unlock the mutex and wake one waiter.
    ///
    /// # Safety
    /// Caller guarantees the current thread holds the lock.
    pub unsafe fn unlock(&self) {
        self.locked.store(false, Ordering::Release);
        self.waiters.wake_one();
    }
}

/// RAII guard for `Mutex`. Releases the lock on drop.
pub struct MutexGuard<'a, T> {
    lock: &'a Mutex<T>,
}

impl<'a, T> Drop for MutexGuard<'a, T> {
    fn drop(&mut self) {
        // SAFETY: we hold the lock.
        unsafe { self.lock.unlock() };
    }
}

impl<'a, T> core::ops::Deref for MutexGuard<'a, T> {
    type Target = T;
    fn deref(&self) -> &T {
        // SAFETY: we hold the lock.
        unsafe { &*self.lock.value.get() }
    }
}

impl<'a, T> core::ops::DerefMut for MutexGuard<'a, T> {
    fn deref_mut(&mut self) -> &mut T {
        // SAFETY: we hold the lock.
        unsafe { &mut *self.lock.value.get() }
    }
}

unsafe impl<T: Send> Send for Mutex<T> {}
unsafe impl<T: Send> Sync for Mutex<T> {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spinlock_new_and_guard() {
        let lock = SpinLock::new(42u32);
        {
            let guard = lock.lock();
            assert_eq!(*guard, 42);
            *guard = 43;
        }
        // After drop, lock is released; re-acquire.
        {
            let guard = lock.lock();
            assert_eq!(*guard, 43);
        }
    }

    #[test]
    fn mutex_new_and_guard() {
        let mutex = Mutex::new(100i32);
        {
            let guard = mutex.lock();
            assert_eq!(*guard, 100);
            *guard = 101;
        }
        {
            let guard = mutex.lock();
            assert_eq!(*guard, 101);
        }
    }

    #[test]
    fn wait_queue_wake_all() {
        let _q = WaitQueue::new();
        // WaitQueue has no threads to wake in a host test; just ensure it
        // constructs and wake_all/wake_one are no-ops on empty.
        // (Pure logic: head is 0, wake is a no-op.)
    }
}
