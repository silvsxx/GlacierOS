//! Process model for Glacier Kernel Fusion 5.0.0
//!
//! Provides process management, user address spaces, and process switching.

#![allow(static_mut_refs)]

use crate::arch::ticks;
use crate::scheduler::tcb::{ThreadId, ThreadPriority};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ProcessState {
    Created = 0,
    Ready = 1,
    Running = 2,
    Blocked = 3,
    Terminated = 4,
}

#[derive(Debug, Clone, Copy)]
pub struct ProcessInfo {
    pub pid: u64,
    pub state: ProcessState,
    pub priority: ThreadPriority,
    pub cr3: u64,
    pub stack_top: u64,
    pub entry_point: u64,
    pub created_ticks: u64,
    pub cpu_time: u64,
}

pub struct ProcessManager {
    processes: [Option<ProcessInfo>; 64],
    process_count: usize,
    next_pid: u64,
    current_pid: u64,
}

impl ProcessManager {
    pub const fn new() -> Self {
        ProcessManager {
            processes: [None; 64],
            process_count: 0,
            next_pid: 1,
            current_pid: 0,
        }
    }

    pub fn create_process(&mut self, entry_point: u64, stack_top: u64, priority: ThreadPriority) -> Result<ThreadId, ProcessError> {
        if self.process_count >= 64 {
            return Err(ProcessError::NoSlots);
        }
        let pid = self.next_pid;
        self.next_pid += 1;
        let process = ProcessInfo {
            pid,
            state: ProcessState::Created,
            priority,
            cr3: 0,
            stack_top,
            entry_point,
            created_ticks: ticks(),
            cpu_time: 0,
        };
        for i in 0..64 {
            if self.processes[i].is_none() {
                self.processes[i] = Some(process);
                self.process_count += 1;
                return Ok(ThreadId(pid));
            }
        }
        Err(ProcessError::NoSlots)
    }

    pub fn destroy_process(&mut self, pid: u64) -> Result<(), ProcessError> {
        for i in 0..64 {
            if let Some(ref mut p) = self.processes[i] {
                if p.pid == pid {
                    self.processes[i] = None;
                    self.process_count -= 1;
                    if self.current_pid == pid {
                        self.current_pid = 0;
                    }
                    return Ok(());
                }
            }
        }
        Err(ProcessError::NotFound)
    }

    pub fn get_process(&self, pid: u64) -> Option<&ProcessInfo> {
        for i in 0..self.process_count {
            if let Some(ref p) = self.processes[i] {
                if p.pid == pid {
                    return Some(p);
                }
            }
        }
        None
    }

    pub fn set_current(&mut self, pid: u64) -> Result<(), ProcessError> {
        if self.get_process(pid).is_some() {
            self.current_pid = pid;
            Ok(())
        } else {
            Err(ProcessError::NotFound)
        }
    }

    pub const fn current_pid(&self) -> u64 {
        self.current_pid
    }

    pub const fn count(&self) -> usize {
        self.process_count
    }

    pub fn update_cpu_time(&mut self, pid: u64, ticks: u64) {
        for i in 0..self.process_count {
            if let Some(ref mut p) = self.processes[i] {
                if p.pid == pid {
                    p.cpu_time += ticks;
                    return;
                }
            }
        }
    }

    pub fn set_state(&mut self, pid: u64, state: ProcessState) -> Result<(), ProcessError> {
        for i in 0..self.process_count {
            if let Some(ref mut p) = self.processes[i] {
                if p.pid == pid {
                    p.state = state;
                    return Ok(());
                }
            }
        }
        Err(ProcessError::NotFound)
    }

    pub fn list_processes(&self) -> [Option<&ProcessInfo>; 64] {
        let mut result = [None; 64];
        let mut count = 0;
        for i in 0..self.process_count {
            if let Some(ref p) = self.processes[i] {
                result[count] = Some(p);
                count += 1;
            }
        }
        result
    }
}

impl Default for ProcessManager {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum ProcessError {
    Success = 0,
    NotFound = 1,
    NoSlots = 2,
    InvalidParam = 3,
    NoMemory = 4,
    AlreadyExists = 5,
}

static mut PROCESS_MANAGER: ProcessManager = ProcessManager::new();

pub unsafe fn process_manager() -> &'static mut ProcessManager {
    unsafe { &mut PROCESS_MANAGER }
}

pub fn create_user_process(entry_point: u64, stack_top: u64, priority: ThreadPriority) -> Result<ThreadId, ProcessError> {
    unsafe { process_manager().create_process(entry_point, stack_top, priority) }
}

pub fn current_pid() -> u64 {
    unsafe { process_manager().current_pid() }
}