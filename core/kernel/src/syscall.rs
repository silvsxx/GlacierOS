//! Syscall dispatcher for Glacier Kernel Fusion 4.0.0
//!
//! Maps syscall numbers to handlers. Called from isr_common assembly handler
//! via vector 0x80. Register convention (x86_64 ABI): RDI=arg1, RSI=arg2,
//! RDX=arg3, RAX=syscall_number/return value.

/// Syscall numbers (Fusion 4.0.0)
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
}

/// Syscall dispatcher arguments layout (x86_64 calling convention)
#[derive(Clone, Copy)]
pub struct SyscallArgs {
    pub arg1: u64, // RDI
    pub arg2: u64, // RSI
    pub arg3: u64, // RDX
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
#[pub unsafe no_mangle]
pub extern "C" fn rust_kernel_syscall() -> i64 {
    // Read syscall number from RDI (x86_64 ABI calling convention)
    let num = core::arch::x86_64::__readgsqword(0) as u32;
    
    // Read args from the saved state - for now use placeholder values
    let args = SyscallArgs {
        arg1: 0, // Would be RDI
        arg2: 0, // Would be RSI
        arg3: 0, // Would be RDX
    };
    
    // Dispatch to appropriate handler
    match num {
        1 => handle_glfs_open(args) as i64,
        2 => handle_glfs_close(args) as i64,
        3 => handle_glfs_read(args) as i64,
        4 => handle_glfs_write(args) as i64,
        5 => handle_glfs_stat(args) as i64,
        6 => handle_glfs_mkdir(args) as i64,
        7 => handle_glfs_unlink(args) as i64,
        8 => handle_glfs_unlink(args) as i64,
        _ => -1, // Unknown syscall
    }
}
/// Dispatch a syscall number to its handler.
fn dispatch_syscall(_num: u64, _args: &SyscallArgs) -> i64 {
    -1 // Not implemented yet
}
/// Basic syscall handlers (kernel-only, no user mode yet)
fn handle_glfs_open(_args: &SyscallArgs) -> i64 {
    0
}
fn handle_glfs_close(_args: &SyscallArgs) -> i64 {
    0
}
fn handle_glfs_read(_args: &SyscallArgs) -> i64 {
    0
}
fn handle_glfs_write(_args: &SyscallArgs) -> i64 {
    0
}
fn handle_glfs_stat(_args: &SyscallArgs) -> i64 {
    0
}
fn handle_glfs_mkdir(_args: &SyscallArgs) -> i64 {
    0
}
fn handle_glfs_unlink(_args: &SyscallArgs) -> i64 {
    0
}
/// Initialize the syscall subsystem. Sets up the IDT vector for syscalls.
/// Currently a no-op; full IDT gate installation will be done in a later iteration.
pub fn init_syscall() {
    // Placeholder - will install IDT gate for syscall (vector 0x80) later
}
PYEOF
cat > core/kernel/src/syscall.rs