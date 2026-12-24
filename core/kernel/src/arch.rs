//! x86_64 architecture bring-up for Glacier Kernel Fusion 1.0.0.
//!
//! Module:
//! Purpose: I/O port helpers, CPUID feature detection/policy application,
//!          runtime GDT + TSS, IDT + exception/IRQ dispatch, legacy 8259 PIC
//!          remap and PIT channel 0 at 100 Hz.
//! Status: IMPLEMENTED; compiled and inspected on the host; QEMU execution
//!         validation is PENDING (QEMU unavailable on the development host).
//! Dependencies: `core`, `glacier-boot`, assembly in [`crate::asm`].
//! Execution Context: single-core ring 0; interrupt dispatch may run on the
//!          boot stack (or IST1 for double fault).
//! Memory Ownership: all tables and stacks are static `.bss` objects.
//! Security Invariants: IDT gates are DPL 0 interrupt gates (0x8E); user
//!          pages, user selectors and I/O bitmap are not created.

use core::arch::x86_64::__cpuid;
use core::ptr::{addr_of, addr_of_mut};
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use crate::memory::vmm::VirtAddr;

use glacier_boot::cpu::{
    self, CpuCapabilities, CpuPolicyError, CpuPolicyReport, OPTIONAL_FEATURES,
};

const KERNEL_CODE_SELECTOR: u16 = 0x08;
const KERNEL_DATA_SELECTOR: u16 = 0x10;
const TSS_SELECTOR: u16 = 0x18;
const DOUBLE_FAULT_IST: u8 = 1;

const PIC1_COMMAND: u16 = 0x20;
const PIC1_DATA: u16 = 0x21;
const PIC2_COMMAND: u16 = 0xA0;
const PIC2_DATA: u16 = 0xA1;
const PIT_CHANNEL0: u16 = 0x40;
const PIT_COMMAND: u16 = 0x43;
const PIT_BASE_HZ: u32 = 1_193_182;

const TSS_SIZE: usize = 104;

static TICKS: AtomicU64 = AtomicU64::new(0);
static EXCEPTION_SELFTEST_ACTIVE: AtomicBool = AtomicBool::new(false);

/// ABI layout of the saved register frame built by `isr_common` in asm.rs.
#[repr(C)]
pub struct InterruptFrame {
    pub r15: u64,
    pub r14: u64,
    pub r13: u64,
    pub r12: u64,
    pub r11: u64,
    pub r10: u64,
    pub r9: u64,
    pub r8: u64,
    pub rdi: u64,
    pub rsi: u64,
    pub rbp: u64,
    pub rbx: u64,
    pub rdx: u64,
    pub rcx: u64,
    pub rax: u64,
    pub vector: u64,
    pub error_code: u64,
    pub rip: u64,
    pub cs: u64,
    pub rflags: u64,
}

/// Packed 10-byte descriptor-table pointer for `lgdt` / `lidt`.
#[repr(C, packed)]
struct TablePointer {
    limit: u16,
    base: u64,
}

#[repr(C, align(16))]
struct AlignedGdt([u64; 5]);

#[repr(C, align(16))]
struct AlignedIdt([u8; 4096]);

#[repr(C, align(16))]
struct AlignedTss([u8; TSS_SIZE]);

static mut GDT: AlignedGdt = AlignedGdt([0; 5]);
static mut IDT: AlignedIdt = AlignedIdt([0; 4096]);
static mut TSS: AlignedTss = AlignedTss([0; TSS_SIZE]);

unsafe extern "C" {
    static boot_stack_top: u8;
    static double_fault_stack_top: u8;
    static isr_stub_table: [u64; 48];

    fn glacier_load_gdt(pointer: *const TablePointer);
    fn glacier_load_idt(pointer: *const TablePointer);
    fn glacier_load_tr(selector: u16);
    fn glacier_read_cr2() -> u64;
    fn glacier_halt_forever() -> !;
}

fn cpuid(leaf: u32) -> (u32, u32, u32, u32) {
    // CPUID is unconditionally available on x86_64 CPUs.
    let result = __cpuid(leaf);
    (result.eax, result.ebx, result.ecx, result.edx)
}

/// Boot-time CPU identity and validated feature policy.
pub struct CpuInfo {
    pub vendor: [u8; 12],
    pub brand: [u8; 48],
    pub has_brand: bool,
    pub policy: CpuPolicyReport,
}

fn collect_capabilities() -> (CpuCapabilities, [u8; 12], [u8; 48], bool) {
    let (max_basic, ebx, ecx, edx) = cpuid(0);
    let vendor = CpuCapabilities::vendor_string(ebx, edx, ecx);

    let mut feature_ecx = 0u32;
    let mut feature_edx = 0u32;
    if max_basic >= 1 {
        let (_, _, leaf1_ecx, leaf1_edx) = cpuid(1);
        feature_ecx = leaf1_ecx;
        feature_edx = leaf1_edx;
    }

    let (max_extended, _, _, _) = cpuid(0x8000_0000);
    let mut ext_feature_ecx = 0u32;
    let mut ext_feature_edx = 0u32;
    if max_extended >= 0x8000_0001 {
        let (_, _, ext_ecx, ext_edx) = cpuid(0x8000_0001);
        ext_feature_ecx = ext_ecx;
        ext_feature_edx = ext_edx;
    }

    let mut brand = [0u8; 48];
    let has_brand = max_extended >= 0x8000_0004;
    if has_brand {
        let mut leaves = [0u32; 12];
        for (index, leaf) in [0x8000_0002u32, 0x8000_0003, 0x8000_0004]
            .iter()
            .enumerate()
        {
            let (eax, ebx, ecx, edx) = cpuid(*leaf);
            let base = index * 4;
            leaves[base] = eax;
            leaves[base + 1] = ebx;
            leaves[base + 2] = ecx;
            leaves[base + 3] = edx;
        }
        brand = CpuCapabilities::brand_string(leaves);
    }

    let capabilities = CpuCapabilities {
        max_basic_leaf: max_basic,
        max_extended_leaf: max_extended,
        feature_ecx,
        feature_edx,
        ext_feature_ecx,
        ext_feature_edx,
    };
    (capabilities, vendor, brand, has_brand)
}

/// Detect CPU identity and enforce the Fusion 1.0.0 feature policy.
pub fn detect_cpu() -> Result<CpuInfo, CpuPolicyError> {
    let (capabilities, vendor, brand, has_brand) = collect_capabilities();
    let policy = cpu::evaluate(capabilities)?;
    Ok(CpuInfo {
        vendor,
        brand,
        has_brand,
        policy,
    })
}

/// I/O port write (ring 0 only; kernel runs entirely in ring 0).
pub fn outb(port: u16, value: u8) {
    // SAFETY: `out` is privileged but this code executes in ring 0.
    unsafe {
        core::arch::asm!(
            "out dx, al",
            in("dx") port,
            in("al") value,
            options(nomem, nostack, preserves_flags)
        );
    }
}

/// I/O port read (ring 0 only; kernel runs entirely in ring 0).
pub fn inb(port: u16) -> u8 {
    let value: u8;
    // SAFETY: `in` is privileged but this code executes in ring 0.
    unsafe {
        core::arch::asm!(
            "in al, dx",
            in("dx") port,
            out("al") value,
            options(nomem, nostack, preserves_flags)
        );
    }
    value
}

fn io_wait() {
    outb(0x80, 0);
}

unsafe fn write_u16(ptr: *mut u8, value: u16) {
    // SAFETY: caller guarantees `ptr` is valid for a 2-byte write.
    unsafe {
        core::ptr::write_unaligned(ptr.cast::<u16>(), value);
    }
}

unsafe fn write_u32(ptr: *mut u8, value: u32) {
    // SAFETY: caller guarantees `ptr` is valid for a 4-byte write.
    unsafe {
        core::ptr::write_unaligned(ptr.cast::<u32>(), value);
    }
}

unsafe fn write_u64(ptr: *mut u8, value: u64) {
    // SAFETY: caller guarantees `ptr` is valid for an 8-byte write.
    unsafe {
        core::ptr::write_unaligned(ptr.cast::<u64>(), value);
    }
}

fn build_tss_descriptor(base: u64, limit: u64) -> (u64, u64) {
    let low = (limit & 0xFFFF)
        | ((base & 0xFF_FFFF) << 16)
        | (0x89u64 << 40)
        | (((limit >> 16) & 0xF) << 48)
        | (((base >> 24) & 0xFF) << 56);
    let high = base >> 32;
    (low, high)
}

/// Install runtime GDT, TSS and IDT.
pub fn init_descriptor_tables() {
    let tss_ptr = addr_of_mut!(TSS) as *mut u8;
    let gdt_ptr = addr_of_mut!(GDT) as *mut u8;
    let idt_ptr = addr_of_mut!(IDT) as *mut u8;

    // SAFETY: single-threaded boot initialization of static .bss objects.
    let (tss_low, tss_high) = unsafe {
        core::ptr::write_bytes(tss_ptr, 0, TSS_SIZE);
        write_u64(tss_ptr.add(4), addr_of!(boot_stack_top) as u64);
        write_u64(tss_ptr.add(36), addr_of!(double_fault_stack_top) as u64);
        write_u16(tss_ptr.add(102), TSS_SIZE as u16);

        write_u64(gdt_ptr, 0);
        write_u64(gdt_ptr.add(8), 0x00AF_9A00_0000_FFFF);
        write_u64(gdt_ptr.add(16), 0x00CF_9200_0000_FFFF);
        build_tss_descriptor(tss_ptr as u64, (TSS_SIZE - 1) as u64)
    };
    // SAFETY: gdt_ptr remains valid and aligned to 16 bytes.
    unsafe {
        write_u64(gdt_ptr.add(24), tss_low);
        write_u64(gdt_ptr.add(32), tss_high);
    }

    let gdtr = TablePointer {
        limit: (5 * 8 - 1) as u16,
        base: gdt_ptr as u64,
    };
    // SAFETY: gdtr is a valid 10-byte descriptor-table pointer on the stack;
    // glacier_load_gdt loads it and reloads CS/DS/ES/FS/GS/SS.
    unsafe {
        glacier_load_gdt(addr_of!(gdtr));
        glacier_load_tr(TSS_SELECTOR);
    }

    // SAFETY: idt_ptr points to a 4096-byte aligned static table. Slots
    // 0..48 are populated from the assembly stub table; the rest stay zero
    // (not present), so no unused gate can be invoked.
    unsafe {
        core::ptr::write_bytes(idt_ptr, 0, 4096);
        let stubs = addr_of!(isr_stub_table) as *const u64;
        for vector in 0..48usize {
            let handler = stubs.add(vector).read();
            let entry = idt_ptr.add(vector * 16);
            let ist = if vector == 8 { DOUBLE_FAULT_IST } else { 0 };
            write_u16(entry, handler as u16);
            write_u16(entry.add(2), KERNEL_CODE_SELECTOR);
            *entry.add(4) = ist;
            *entry.add(5) = 0x8E; // present, DPL 0, 64-bit interrupt gate
            write_u16(entry.add(6), (handler >> 16) as u16);
            write_u32(entry.add(8), (handler >> 32) as u32);
            write_u32(entry.add(12), 0);
        }
    }

    let idtr = TablePointer {
        limit: 4095,
        base: idt_ptr as u64,
    };
    // SAFETY: idtr is a valid 10-byte IDTR image and the table is populated.
    unsafe {
        glacier_load_idt(addr_of!(idtr));
    }
    let _ = KERNEL_DATA_SELECTOR;
}

/// Remap the legacy 8259 PICs to vectors 0x20..0x2F and unmask only IRQ0
/// (PIT) plus the IRQ2 cascade line.
pub fn init_pic() {
    outb(PIC1_COMMAND, 0x11);
    io_wait();
    outb(PIC2_COMMAND, 0x11);
    io_wait();
    outb(PIC1_DATA, 0x20); // master vector base 32
    io_wait();
    outb(PIC2_DATA, 0x28); // slave vector base 40
    io_wait();
    outb(PIC1_DATA, 0x04); // slave on IRQ2
    io_wait();
    outb(PIC2_DATA, 0x02); // cascade identity
    io_wait();
    outb(PIC1_DATA, 0x01); // 8086 mode
    io_wait();
    outb(PIC2_DATA, 0x01);
    io_wait();
    outb(PIC1_DATA, 0xFA); // unmask IRQ0 and IRQ2, mask the rest
    outb(PIC2_DATA, 0xFF); // mask all slave IRQs
}

/// Program PIT channel 0 as a rate generator at approximately `hz` hertz.
///
/// Rejects zero or out-of-range rates before touching hardware so the 16-bit
/// divisor cannot truncate to an invalid value.
pub fn init_pit(hz: u32) -> Result<u16, &'static str> {
    if hz == 0 || hz > PIT_BASE_HZ {
        return Err("pit-rate-out-of-range");
    }
    let divisor = PIT_BASE_HZ / hz;
    if divisor == 0 || divisor > 0xFFFF {
        return Err("pit-divisor-out-of-range");
    }
    let divisor = divisor as u16;
    outb(PIT_COMMAND, 0x36); // channel 0, lobyte/hibyte, mode 3
    outb(PIT_CHANNEL0, (divisor & 0xFF) as u8);
    outb(PIT_CHANNEL0, (divisor >> 8) as u8);
    Ok(divisor)
}

/// Trigger a controlled `int3` breakpoint exception and verify that the IDT
/// handler observed it and returned through `iretq` without halting.
///
/// The handler recognizes vector 3 only while this one-shot self-test flag is
/// active; every other exception remains fatal. Interrupt gates clear IF on
/// entry, so the self-test runs with interrupts disabled and the diagnostic
/// output cannot be interleaved with timer IRQs.
pub fn run_exception_selftest() -> bool {
    EXCEPTION_SELFTEST_ACTIVE.store(true, Ordering::SeqCst);
    // SAFETY: IDT vector 3 is installed as a DPL 0 interrupt gate, the handler
    // clears the self-test flag and returns to the instruction after `int3`.
    // The kernel is single-core ring 0 here with interrupts disabled by the gate.
    unsafe {
        core::arch::asm!("int3", options(nomem, nostack));
    }
    !EXCEPTION_SELFTEST_ACTIVE.load(Ordering::SeqCst)
}

/// Enable maskable interrupts.
pub fn enable_interrupts() {
    // SAFETY: IDT, GDT, TSS, PIC and PIT are already initialized.
    unsafe {
        core::arch::asm!("sti", options(nomem, nostack, preserves_flags));
    }
}

/// Halt until the next interrupt (used by the controlled idle loop).
pub fn halt_once() {
    // SAFETY: `hlt` is privileged and interrupts are enabled in the idle loop.
    unsafe {
        core::arch::asm!("hlt", options(nomem, nostack, preserves_flags));
    }
}

/// Invalidate a single TLB entry for the given virtual address.
///
/// Called by the VMM after changing any active mapping.
pub fn invlpg(vaddr: VirtAddr) {
    // SAFETY: `invlpg` is privileged and valid in ring 0; `vaddr` is a virtual
    // address in the current address space.
    unsafe {
        core::arch::asm!("invlpg [rax]", in("rax") vaddr.as_u64(), options(nomem, nostack));
    }
}

/// Number of PIT timer interrupts observed so far.
pub fn ticks() -> u64 {
    TICKS.load(Ordering::Relaxed)
}

/// Stop the CPU permanently (fatal exception / panic path).
pub fn halt_forever() -> ! {
    // SAFETY: cli+hlt loop halts until reset; no return.
    unsafe { glacier_halt_forever() }
}

fn exception_name(vector: u64) -> &'static str {
    match vector {
        0 => "divide-error",
        1 => "debug",
        2 => "nmi",
        3 => "breakpoint",
        4 => "overflow",
        5 => "bound-range",
        6 => "invalid-opcode",
        7 => "device-not-available",
        8 => "double-fault",
        9 => "coprocessor-segment",
        10 => "invalid-tss",
        11 => "segment-not-present",
        12 => "stack-segment-fault",
        13 => "general-protection",
        14 => "page-fault",
        15 => "reserved",
        16 => "x87-fp",
        17 => "alignment-check",
        18 => "machine-check",
        19 => "simd-fp",
        20 => "virtualization",
        21 => "control-protection",
        22 => "reserved",
        23 => "reserved",
        24 => "reserved",
        25 => "reserved",
        26 => "reserved",
        27 => "reserved",
        28 => "reserved",
        29 => "vmm-communication",
        30 => "security",
        31 => "reserved",
        _ => "irq",
    }
}

fn send_eoi(vector: u64) {
    if vector >= 40 {
        outb(PIC2_COMMAND, 0x20);
    }
    outb(PIC1_COMMAND, 0x20);
}

/// Called from `isr_common` with the saved register frame.
///
/// # Safety
/// `frame` must point to the live [`InterruptFrame`] built by assembly with
/// 8-byte alignment; the kernel calls this only from `isr_common`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn glacier_interrupt_dispatch(frame: *mut InterruptFrame) {
    if frame.is_null() {
        crate::serial::print(format_args!("GLACIER_EXCEPTION null-frame\n"));
        halt_forever();
    }
    // SAFETY: non-null pointer to the assembly-built frame (see contract).
    let frame = unsafe { &mut *frame };
    let vector = frame.vector;
    if vector == 3 && EXCEPTION_SELFTEST_ACTIVE.swap(false, Ordering::SeqCst) {
        crate::serial::print(format_args!(
            "GLACIER_SELFTEST_EXCEPTION_OK vector={} name={} error=0x{:x} rip=0x{:x} cs=0x{:x} rflags=0x{:x}\n",
            vector,
            exception_name(vector),
            frame.error_code,
            frame.rip,
            frame.cs,
            frame.rflags
        ));
        return;
    }
    if vector < 32 {
        let cr2 = if vector == 14 {
            // SAFETY: reading CR2 is privileged and valid in ring 0.
            unsafe { glacier_read_cr2() }
        } else {
            0
        };
        crate::serial::print(format_args!(
            "GLACIER_EXCEPTION vector={} name={} error=0x{:x} rip=0x{:x} cs=0x{:x} rflags=0x{:x} cr2=0x{:x}\n",
            vector,
            exception_name(vector),
            frame.error_code,
            frame.rip,
            frame.cs,
            frame.rflags,
            cr2
        ));
        halt_forever();
    }

    if vector == 32 {
        TICKS.fetch_add(1, Ordering::Relaxed);
        send_eoi(vector);
        return;
    }

    // Unhandled/masked IRQ: acknowledge and return without spamming serial
    // from interrupt context. Only IRQ0 and the cascade are unmasked.
    send_eoi(vector);
}

/// All optional features the policy evaluated as present, comma separated.
pub fn print_feature_report(policy: &CpuPolicyReport) {
    let mut first = true;
    for feature in OPTIONAL_FEATURES {
        if policy.has_optional(*feature) {
            let separator = if first { "" } else { "," };
            crate::serial::print(format_args!("{}{}", separator, feature_name(*feature)));
            first = false;
        }
    }
    if first {
        crate::serial::print(format_args!("none"));
    }
}

fn feature_name(feature: glacier_boot::cpu::Feature) -> &'static str {
    feature.name()
}
