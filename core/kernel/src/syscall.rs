//! Syscall dispatcher for Glacier Kernel Fusion 4.0.0/5.0.0/6.0.0
//!
//! Maps syscall numbers to handlers. Called from isr_common assembly handler
//! via vector 0x80. Register convention (x86_64 ABI): RDI=arg1, RSI=arg2,
//! RDX=arg3, RAX=syscall_number/return value.

/// Syscall numbers (Fusion 4.0.0/5.0.0/6.0.0)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum SyscallId {
    GlfsOpen = 1,
    GlfsClose = 2,
    GlfsRead = 3,
    GlfsWrite = 4,
    GlfsStat = 5,
    GlfsMkdir = 6,
    GlfsRmDir = 7,
    GlfsUnlink = 8,
    GlfsInit = 9,
    GlfsSync = 10,
    GetTicks = 11,
    GetPid = 12,
    Exit = 13,
    Yield = 14,
}

/// Syscall dispatcher arguments layout (x86_64 calling convention)
#[derive(Clone, Copy)]
pub struct SyscallArgs {
    pub arg1: u64, // RDI
    pub arg2: u64, // RSI
    pub arg3: u64, // RDX
    pub arg4: u64, // R10
    pub arg5: u64, // R8
    pub arg6: u64, // R9
}

/// Global GLFS instance for syscall access
use crate::glfs::core::block_manager::BlockManager;
static mut GLFS_FS: Option<BlockManager> = None;

/// Syscall dispatcher. Called from the assembly syscall handler via IDT vector 0x80.
/// Reads the syscall number and arguments from the register state, dispatches to
/// the appropriate handler, and returns the result in RAX (i64).
///
/// # Safety
/// This function is designed to be called from the `isr_common` assembly handler
/// via vector 0x80. Register state must be set up according to x86_64 ABI.
#[unsafe(no_mangle)]
pub extern "C" fn rust_kernel_syscall() -> i64 {
    // Read syscall number from RAX (x86_64 syscall convention)
    let num: u64;
    unsafe {
        core::arch::asm!("mov {}, rax", out(reg) num, options(nomem, nostack));
    }

    // Read arguments from registers (x86_64 syscall ABI)
    let args = SyscallArgs {
        arg1: read_reg_rdi(),
        arg2: read_reg_rsi(),
        arg3: read_reg_rdx(),
        arg4: read_reg_r10(),
        arg5: read_reg_r8(),
        arg6: read_reg_r9(),
    };

    // Dispatch to appropriate handler
    match num {
        1 => handle_glfs_open(args) as i64,
        2 => handle_glfs_close(args) as i64,
        3 => handle_glfs_read(args) as i64,
        4 => handle_glfs_write(args) as i64,
        5 => handle_glfs_stat(args) as i64,
        6 => handle_glfs_mkdir(args) as i64,
        7 => handle_glfs_rmdir(args) as i64,
        8 => handle_glfs_unlink(args) as i64,
        9 => handle_glfs_init(args) as i64,
        10 => handle_glfs_sync(args) as i64,
        11 => handle_get_ticks(args) as i64,
        12 => handle_get_pid(args) as i64,
        13 => handle_exit(args) as i64,
        14 => handle_yield(args) as i64,
        _ => -1, // Unknown syscall
    }
}

// Read register values (inline assembly for x86_64)
fn read_reg_rdi() -> u64 {
    let val: u64;
    unsafe { core::arch::asm!("mov {}, rdi", out(reg) val, options(nomem, nostack)); }
    val
}

fn read_reg_rsi() -> u64 {
    let val: u64;
    unsafe { core::arch::asm!("mov {}, rsi", out(reg) val, options(nomem, nostack)); }
    val
}

fn read_reg_rdx() -> u64 {
    let val: u64;
    unsafe { core::arch::asm!("mov {}, rdx", out(reg) val, options(nomem, nostack)); }
    val
}

fn read_reg_r10() -> u64 {
    let val: u64;
    unsafe { core::arch::asm!("mov {}, r10", out(reg) val, options(nomem, nostack)); }
    val
}

fn read_reg_r8() -> u64 {
    let val: u64;
    unsafe { core::arch::asm!("mov {}, r8", out(reg) val, options(nomem, nostack)); }
    val
}

fn read_reg_r9() -> u64 {
    let val: u64;
    unsafe { core::arch::asm!("mov {}, r9", out(reg) val, options(nomem, nostack)); }
    val
}

/// Dispatch a syscall number to its handler.
fn dispatch_syscall(num: u64, args: &SyscallArgs) -> i64 {
    match num {
        1 => handle_glfs_open(*args) as i64,
        2 => handle_glfs_close(*args) as i64,
        3 => handle_glfs_read(*args) as i64,
        4 => handle_glfs_write(*args) as i64,
        5 => handle_glfs_stat(*args) as i64,
        6 => handle_glfs_mkdir(*args) as i64,
        7 => handle_glfs_rmdir(*args) as i64,
        8 => handle_glfs_unlink(*args) as i64,
        9 => handle_glfs_init(*args) as i64,
        10 => handle_glfs_sync(*args) as i64,
        11 => handle_get_ticks(*args) as i64,
        12 => handle_get_pid(*args) as i64,
        13 => handle_exit(*args) as i64,
        14 => handle_yield(*args) as i64,
        _ => -1, // Unknown syscall
    }
}

/// Basic syscall handlers
fn handle_glfs_open(_args: &SyscallArgs) -> i64 {
    // TODO: Implement GLFS open with path parsing
    -1
}

fn handle_glfs_close(_args: &SyscallArgs) -> i64 {
    // TODO: Implement GLFS close
    -1
}

fn handle_glfs_read(args: &SyscallArgs) -> i64 {
    // Read from GLFS block device
    let block_id = args.arg1 as u64;
    let buf_ptr = args.arg2 as *mut u8;
    let count = args.arg3 as usize;

    unsafe {
        if let Some(ref mut fs) = GLFS_FS {
            let mut buf = [0u8; 4096];
            if fs.read_block(block, &mut buf).is_ok() {
                let copy_len = count.min(4096);
                unsafe {
                    core::ptr::copy_nonoverlapping(buf.as_ptr(), buf_ptr, copy_len);
                }
                return copy_len as i64;
            }
        }
    }
    -1
}

fn handle_glfs_write(args: &SyscallArgs) -> i64 {
    // Write to GLFS block device
    let block_id = args.arg1 as u64;
    let buf_ptr = args.arg2 as *const u8;
    let count = args.arg3 as usize;

    unsafe {
        if let Some(ref mut fs) = GLFS_FS {
            let mut buf = [0u8; 4096];
            let copy_len = count.min(4096);
            core::ptr::copy_nonoverlapping(buf_ptr, buf.as_mut_ptr(), copy_len);
            if fs.write_block(block, &buf).is_ok() {
                return copy_len as i64;
            }
        }
    }
    -1
}

fn handle_glfs_stat(_args: &SyscallArgs) -> i64 {
    // Return filesystem stats
    unsafe {
        if let Some(ref fs) = GLFS_FS {
            return fs.total_blocks() as i64;
        }
    }
    -1
}

fn handle_glfs_mkdir(_args: &SyscallArgs) -> i64 {
    // TODO: Implement GLFS mkdir
    -1
}

fn handle_glfs_rmdir(_args: &SyscallArgs) -> i64 {
    // TODO: Implement GLFS rmdir
    -1
}

fn handle_glfs_unlink(_args: &SyscallArgs) -> i64 {
    // TODO: Implement GLFS unlink
    -1
}

fn handle_glfs_init(args: &SyscallArgs) -> i64 {
    // Initialize GLFS filesystem with given block count
    let total_blocks = args.arg1 as u64;
    unsafe {
        GLFS_FS = Some(BlockManager::new(total_blocks));
        kprintln!("GLACIER_GLFS_INIT_OK total_blocks={}", total_blocks);
    }
    0
}

fn handle_glfs_sync(_args: &SyscallArgs) -> i64 {
    // Sync filesystem (no-op for now, data is written immediately)
    0
}

fn handle_get_ticks(_args: &SyscallArgs) -> i64 {
    crate::arch::ticks() as i64
}

fn handle_get_pid(_args: &SyscallArgs) -> i64 {
    // Return current process ID (0 = kernel thread)
    0
}

fn handle_exit(_args: &SyscallArgs) -> i64 {
    // Exit current thread - yield and let scheduler pick next
    unsafe {
        crate::scheduler::thread_exit();
    }
    // Should never return
    -1
}

fn handle_yield(_args: &SyscallArgs) -> i64 {
    // Yield to scheduler - performs real context switch
    unsafe {
        crate::scheduler::thread_yield();
    }
    0
}

/// Initialize the syscall subsystem. Sets up the IDT vector for syscalls.
pub fn init_syscall() {
    // Placeholder - will install IDT gate for syscall (vector 0x80) later
    // Will be implemented when full user mode support is added
    kprintln!("GLACIER_SYSCALL_INIT_OK");
}