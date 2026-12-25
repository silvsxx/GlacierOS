//! Syscall dispatcher for Glacier Kernel Fusion 4.0.0/5.0.0
//!
//! Maps syscall numbers to handlers. Called from isr_common assembly handler
//! via vector 0x80. Register convention (x86_64 ABI): RDI=arg1, RSI=arg2,
//! RDX=arg3, RAX=syscall_number/return value.

/// Syscall numbers (Fusion 4.0.0/5.0.0)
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

/// Syscall dispatcher. Called from the assembly syscall handler via IDT vector 0x80.
/// Reads the syscall number and arguments from the register state, dispatches to
/// the appropriate handler, and returns the result in RAX (i64).
///
/// # Safety
///
/// This function is designed to be called from the `isr_common` assembly handler
/// via a dedicated IDT vector (vector 0x80). The register state must be set up
/// according to the x86_64 calling convention. For initial development, this can
/// also be called from a direct `call` instruction in Rust/tests.
///
/// Returns the syscall result in RAX (i64), or a negative error code.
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

/// Basic syscall handlers (kernel-only, no user mode yet)
fn handle_glfs_open(_args: &SyscallArgs) -> i64 {
    // TODO: Implement GLFS open
    -1
}

fn handle_glfs_close(_args: &SyscallArgs) -> i64 {
    // TODO: Implement GLFS close
    -1
}

fn handle_glfs_read(_args: &SyscallArgs) -> i64 {
    // TODO: Implement GLFS read
    -1
}

fn handle_glfs_write(_args: &SyscallArgs) -> i64 {
    // TODO: Implement GLFS write
    -1
}

fn handle_glfs_stat(_args: &SyscallArgs) -> i64 {
    // TODO: Implement GLFS stat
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

fn handle_glfs_init(_args: &SyscallArgs) -> i64 {
    // TODO: Initialize GLFS filesystem
    0
}

fn handle_glfs_sync(_args: &SyscallArgs) -> i64 {
    // TODO: Sync filesystem
    0
}

fn handle_get_ticks(_args: &SyscallArgs) -> i64 {
    crate::arch::ticks() as i64
}

fn handle_get_pid(_args: &SyscallArgs) -> i64 {
    // TODO: Return current process ID
    0
}

fn handle_exit(_args: &SyscallArgs) -> i64 {
    // TODO: Exit current process
    -1
}

fn handle_yield(_args: &SyscallArgs) -> i64 {
    // TODO: Yield to scheduler
    0
}

/// Initialize the syscall subsystem. Sets up the IDT vector for syscalls.
pub fn init_syscall() {
    // Placeholder - will install IDT gate for syscall (vector 0x80) later
    // Will be implemented when full user mode support is added
}
PYEOF
cat > core/kernel/src/syscall.rs