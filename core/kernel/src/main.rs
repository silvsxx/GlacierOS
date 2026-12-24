//! # Glacier Kernel — Fusion 1.0.0 freestanding boot entry (x86_64)
//!
//! Module:
//! Purpose: real Multiboot2 bootable kernel binary. The assembly entry in
//!          [`asm`] validates nothing itself: it saves EAX/EBX, clears `.bss`,
//!          installs bootstrap paging and enters long mode; this Rust entry
//!          validates the boot magic/pointer, parses Multiboot2 boot info via
//!          `glacier-boot`, applies the CPU policy, installs GDT/TSS/IDT/PIC/PIT
//!          and enters controlled `hlt` idle with PIT ticks.
//! Version: Fusion 1.0.0 (workspace version 1.0.0)
//! Status: IMPLEMENTED on the host (build + ELF/Multiboot2 + unit checks);
//!         QEMU/GRUB boot validation is PENDING (tooling absent).
//! Owner: Glacier Kernel maintainer
//! Public API: `glacier_kernel_main` (assembly entry call target)
//! Dependencies: `core`, `glacier-boot`; no `alloc`, no `std`, no external crates
//! Initialization Order: serial -> boot info parse -> CPUID/policy ->
//!          GDT/TSS -> IDT -> PIC -> PIT -> enable interrupts -> idle loop
//! Execution Context: single-core ring 0
//! Concurrency Model: interrupts disabled until the final idle phase; the
//!          timer IRQ only increments an atomic counter (no serial output in IRQ)
//! Memory Ownership: temporary bootstrap page tables (4 GiB identity map of
//!          2 MiB pages) in `.bss`; no allocator, PMM, VMM or heap here
//! Error Model: fatal boot errors print a `GLACIER_*_FAIL` marker and halt
//! Logging: COM1 115200 8N1 and QEMU debugcon port 0xE9
//! Security Invariants: boot info pointer is checked for null/alignment/range
//!          and `total_size` bounds before any read; all boots stay in ring 0
//! Tests: host unit tests in `lib/glacier-boot`; image validation in
//!          `tools/glacier-imagecheck`; QEMU runtime tests pending tooling
//! Known Limitations: no memory allocator, no scheduler, no SMP, no storage
//!          drivers, no UEFI path; bootstrap identity map covers only 4 GiB

#![no_std]
#![no_main]

mod arch;
mod asm;
mod serial;

use core::panic::PanicInfo;

use glacier_boot::multiboot2::{self, BootError, BootInfo, MemoryRegion, MemoryRegionKind};

macro_rules! kprint {
    ($($arg:tt)*) => {
        $crate::serial::print(format_args!($($arg)*))
    };
}

macro_rules! kprintln {
    ($($arg:tt)*) => {{
        $crate::serial::print(format_args!($($arg)*));
        $crate::serial::write_byte(b'\n');
    }};
}

/// Read and validate Multiboot2 boot information from the 32-bit physical
/// address passed in EBX.
///
/// The bootstrap identity map covers the low 4 GiB, so the physical address is
/// directly readable. The pointer, alignment, header size and total size are
/// validated with bounded arithmetic before constructing the full slice.
fn read_boot_info(magic: u32, info_addr: u32) -> Result<BootInfo<'static>, BootError> {
    multiboot2::validate_boot_magic(magic)?;
    multiboot2::validate_boot_info_pointer(info_addr)?;

    let ptr = info_addr as *const u8;
    // SAFETY: the pointer is non-null and has at least 16 readable bytes below
    // 4 GiB per validate_boot_info_pointer; the identity map makes it readable.
    let header = unsafe { core::slice::from_raw_parts(ptr, 8) };
    let total_size = multiboot2::read_total_size(header)?;
    let end = (info_addr as u64).checked_add(total_size as u64);
    match end {
        Some(end) if end <= (u32::MAX as u64) + 1 => {}
        _ => return Err(BootError::PointerOutOfRange),
    }
    // SAFETY: total_size was bounded by MAX_BOOT_INFO_SIZE and the end address
    // stays within the 4 GiB bootstrap identity map; the bootloader guarantees
    // the structure occupies total_size bytes.
    let bytes = unsafe { core::slice::from_raw_parts(ptr, total_size as usize) };
    multiboot2::parse(bytes)
}

fn print_printable(bytes: &[u8]) {
    for &byte in bytes {
        if (0x20..=0x7E).contains(&byte) {
            serial::write_byte(byte);
        }
    }
}

fn print_string_field(label: &str, value: Option<&str>) {
    kprint!("{}=", label);
    match value {
        Some(text) => {
            for ch in text.chars() {
                if ch.is_control() {
                    serial::write_byte(b'?');
                } else {
                    serial::print(format_args!("{}", ch));
                }
            }
        }
        None => kprint!("<none>"),
    }
    serial::write_byte(b'\n');
}

fn print_cpu_info(info: &arch::CpuInfo) {
    kprintln!(
        "GLACIER_CPU max_basic_leaf=0x{:x} max_extended_leaf=0x{:x}",
        info.policy.capabilities.max_basic_leaf,
        info.policy.capabilities.max_extended_leaf
    );
    kprint!("GLACIER_CPU_VENDOR ");
    print_printable(&info.vendor);
    serial::write_byte(b'\n');
    if info.has_brand {
        let mut start = 0usize;
        let mut end = info.brand.len();
        while start < end && (info.brand[start] == 0 || info.brand[start] == b' ') {
            start += 1;
        }
        while end > start && (info.brand[end - 1] == 0 || info.brand[end - 1] == b' ') {
            end -= 1;
        }
        kprint!("GLACIER_CPU_BRAND ");
        print_printable(&info.brand[start..end]);
        serial::write_byte(b'\n');
    }
    kprint!("GLACIER_CPU_FEATURES required=long-mode optional=");
    arch::print_feature_report(&info.policy);
    serial::write_byte(b'\n');
    kprintln!("GLACIER_CPU_OK");
}

fn print_memory_map(info: &BootInfo<'_>) {
    let Some(map) = info.memory_map else {
        kprintln!("GLACIER_MEMMAP_WARN not-present");
        return;
    };
    let mut regions = [MemoryRegion {
        base_addr: 0,
        length: 0,
        kind: MemoryRegionKind::Reserved,
    }; 64];
    match multiboot2::normalize_memory_map(&map, &mut regions) {
        Ok(summary) => {
            kprintln!(
                "GLACIER_MEMMAP_OK entries={} zero_length={} normalized={} usable_bytes=0x{:x} reserved_bytes=0x{:x} acpi_bytes=0x{:x} total_bytes=0x{:x}",
                summary.entry_count,
                summary.zero_length_entries,
                summary.normalized_regions,
                summary.usable_bytes,
                summary.reserved_bytes,
                summary.acpi_reclaimable_bytes,
                summary.total_bytes
            );
        }
        Err(error) => {
            kprintln!(
                "GLACIER_MEMMAP_ERROR entries={} error={}",
                map.entry_count(),
                error
            );
        }
    }
}

fn print_boot_info(info: &BootInfo<'_>, magic: u32, info_addr: u32) {
    kprintln!(
        "GLACIER_BOOT_MAGIC_OK magic=0x{:08x} bootinfo=0x{:08x} total_size={}",
        magic,
        info_addr,
        info.total_size
    );
    print_string_field("GLACIER_BOOTLOADER", info.bootloader_name);
    print_string_field("GLACIER_CMDLINE", info.command_line);
    kprintln!(
        "GLACIER_BOOTINFO_OK modules={} framebuffer={} acpi_rsdp_v1={} acpi_rsdp_v2={} efi_bs_not_terminated={} unknown_tags_ignored={}",
        info.module_count,
        info.framebuffer.is_some(),
        info.acpi_rsdp_v1,
        info.acpi_rsdp_v2,
        info.efi_boot_services_not_terminated,
        info.unknown_tags_ignored
    );
    print_memory_map(info);
}

/// C entry called by the 64-bit trampoline with RDI/RSI arguments.
#[unsafe(no_mangle)]
pub extern "C" fn glacier_kernel_main(magic: u32, boot_info_addr: u32) -> ! {
    serial::init();
    kprintln!(
        "Glacier Kernel {} (Fusion 1.0.0, x86_64, Multiboot2)",
        env!("CARGO_PKG_VERSION")
    );

    let boot_info = match read_boot_info(magic, boot_info_addr) {
        Ok(info) => info,
        Err(error) => {
            kprintln!(
                "GLACIER_BOOT_FAIL stage=bootinfo error={} ({})",
                error.as_str(),
                error
            );
            arch::halt_forever();
        }
    };

    let cpu = match arch::detect_cpu() {
        Ok(info) => info,
        Err(error) => {
            kprintln!("GLACIER_BOOT_FAIL stage=cpu error={} ({})", error, error);
            arch::halt_forever();
        }
    };
    print_cpu_info(&cpu);

    arch::init_descriptor_tables();
    kprintln!("GLACIER_GDT_OK code=0x08 data=0x10 tss=0x18 ist1=double-fault");
    kprintln!("GLACIER_IDT_OK vectors=0..47 double_fault_ist=1");
    arch::init_pic();
    kprintln!("GLACIER_PIC_OK remap=0x20/0x28 mask=0xfa/0xff");
    let divisor = arch::init_pit(100);
    kprintln!("GLACIER_PIT_CONFIGURED hz=100 divisor={}", divisor);

    print_boot_info(&boot_info, magic, boot_info_addr);

    kprintln!("GLACIER_BOOT_OK");
    arch::enable_interrupts();
    kprintln!("GLACIER_IDLE_BEGIN");

    let mut pit_ok = false;
    let mut last_heartbeat = 0u64;
    loop {
        arch::halt_once();
        let ticks = arch::ticks();
        if !pit_ok && ticks >= 10 {
            pit_ok = true;
            last_heartbeat = ticks;
            kprintln!("GLACIER_PIT_OK ticks={} hz=100", ticks);
        }
        if pit_ok && ticks >= last_heartbeat.saturating_add(100) {
            last_heartbeat = ticks;
            kprintln!("GLACIER_HEARTBEAT ticks={}", ticks);
        }
    }
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    kprintln!("GLACIER_PANIC {}", info);
    arch::halt_forever();
}
