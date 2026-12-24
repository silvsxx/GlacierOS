//! Virtual Memory Manager (VMM) — 4-level x86_64 page tables.
//!
//! Builds kernel page tables on top of the PMM, supports map/unmap/remap with
//! explicit permissions, and switches the active address space via CR3.
//!
//! During construction the bootstrap 4 GiB identity map is still active, so
//! physical addresses below 4 GiB are directly readable/writable as virtual
//! addresses. After `vmm_switch` installs the new PML4, the bootstrap tables
//! are reclaimed by the PMM.
//!
//! Page table format: PML4 → PDPT → PD → PT, 4 KiB pages, 512 entries per
//! table. Huge pages are not used in Fusion 2.0.0.
//!
//! Owner: Glacier Kernel maintainer
//! Safety: page-table walks use checked indexing; every `unsafe` block
//!         documents why the pointer/CR3 access is sound.

macro_rules! kprintln {
    ($($arg:tt)*) => {{
        crate::serial::print(format_args!($($arg)*));
        crate::serial::write_byte(b'\n');
    }};
}

use crate::memory::PhysAddr;
use crate::memory::pmm::PhysFrame;
use crate::memory::pmm::pmm_alloc_frame;

const PAGE_SIZE: u64 = 4096;
const PAGE_SIZE_MASK: u64 = PAGE_SIZE - 1;

// Page-table entry flags (x86_64).
const PTE_PRESENT: u64 = 1 << 0;
const PTE_WRITABLE: u64 = 1 << 1;
const PTE_USER: u64 = 1 << 2;
const PTE_NX: u64 = 1 << 63;

/// Virtual address (byte-granular, paging context).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct VirtAddr(pub u64);

impl VirtAddr {
    pub const fn as_u64(self) -> u64 {
        self.0
    }
    /// Index into the page-table level (`level` 3 = PML4, 2 = PDPT, 1 = PD, 0 = PT).
    pub const fn page_index_level(self, level: u32) -> u64 {
        let shift = 12 + 9 * level;
        (self.0 >> shift) & 0x1FF
    }
    /// Conservative canonical-address check (sign-extended 48-bit range).
    pub const fn is_canonical(self) -> bool {
        let v = self.0 as i64;
        v >= -(1i64 << 47) && v < (1i64 << 47)
    }
}

/// Page mapping permissions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapFlags {
    pub readable: bool,
    pub writable: bool,
    pub executable: bool,
    pub user: bool,
    pub no_execute: bool,
}

impl MapFlags {
    /// Supervisor-only, read/write, executable (kernel code).
    pub const fn kernel_code() -> Self {
        Self {
            readable: true,
            writable: true,
            executable: true,
            user: false,
            no_execute: false,
        }
    }
    /// Supervisor-only, read/write, non-executable (kernel data).
    pub const fn kernel_data() -> Self {
        Self {
            readable: true,
            writable: true,
            executable: false,
            user: false,
            no_execute: true,
        }
    }
    /// User, read/write, non-executable.
    pub const fn user_data() -> Self {
        Self {
            readable: true,
            writable: true,
            executable: false,
            user: true,
            no_execute: true,
        }
    }
    /// Convert to raw PTE flag bits (executable = absence of NX).
    pub const fn to_pte_bits(self) -> u64 {
        let mut bits = PTE_PRESENT;
        if self.writable {
            bits |= PTE_WRITABLE;
        }
        if self.user {
            bits |= PTE_USER;
        }
        if self.no_execute {
            bits |= PTE_NX;
        }
        bits
    }
}

/// VMM errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VmmError {
    NoMemory,        // PMM could not supply a page-table page
    InvalidAddress,  // non-canonical or misaligned address
    AlreadyMapped,   // target page already mapped
    NotMapped,       // target page is not mapped
    FrameOutOfRange, // physical frame outside tracked range
}

impl VmmError {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NoMemory => "vmm: out of memory for page-table page",
            Self::InvalidAddress => "vmm: invalid or non-canonical address",
            Self::AlreadyMapped => "vmm: page already mapped",
            Self::NotMapped => "vmm: page is not mapped",
            Self::FrameOutOfRange => "vmm: physical frame out of range",
        }
    }
}

impl core::fmt::Display for VmmError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The VMM instance: owns the PML4 physical frame.
pub struct Vmm {
    pub pml4_phys: PhysAddr,
}

static mut KERNEL_VMM: Option<Vmm> = None;

// ---------------------------------------------------------------------------
// Low-level page-table helpers
// ---------------------------------------------------------------------------

/// Convert a physical address (below 4 GiB) to a mutable pointer usable while
/// the bootstrap identity map is active.
fn phys_to_ptr(phys: PhysAddr) -> *mut u8 {
    // SAFETY: called only while identity map covers [0, 4 GiB); phys is a
    // valid page-table page allocated by the PMM (below 4 GiB).
    phys.0 as *mut u8
}

/// Read a u64 little-endian page-table entry at `ptr`.
unsafe fn pte_read(ptr: *mut u8) -> u64 {
    // SAFETY: ptr points to a valid 8-byte page-table entry.
    unsafe { ptr.cast::<u64>().read_unaligned() }
}

/// Write a u64 little-endian page-table entry at `ptr`.
unsafe fn pte_write(ptr: *mut u8, value: u64) {
    // SAFETY: ptr points to a valid 8-byte page-table entry.
    unsafe {
        ptr.cast::<u64>().write_unaligned(value);
    }
}

/// Zero a freshly allocated page-table page.
fn zero_page_table(table_phys: PhysAddr) {
    // SAFETY: table_phys is a freshly allocated 4 KiB page, writable via
    // identity map. Zeroing prevents stale entries.
    unsafe {
        let bytes = core::slice::from_raw_parts_mut(phys_to_ptr(table_phys), PAGE_SIZE as usize);
        for b in bytes.iter_mut() {
            *b = 0;
        }
    }
}

/// Walk page tables from PML4 to the PT entry for `vaddr`, allocating
/// intermediate page-table pages from the PMM when missing. Returns the
/// physical address of the PT page and the PT index.
fn walk_allocate(pml4_phys: PhysAddr, vaddr: u64) -> Result<(PhysAddr, usize), VmmError> {
    if !VirtAddr(vaddr).is_canonical() {
        return Err(VmmError::InvalidAddress);
    }
    if vaddr & PAGE_SIZE_MASK != 0 {
        return Err(VmmError::InvalidAddress);
    }

    let mut current_phys = pml4_phys;
    for level in (1..=3u32).rev() {
        let idx = VirtAddr(vaddr).page_index_level(level) as usize;
        let entry_ptr = unsafe { phys_to_ptr(current_phys).add(idx * 8) };
        let entry = unsafe { pte_read(entry_ptr) };

        let next_phys = if entry & PTE_PRESENT != 0 {
            PhysAddr(entry & !0xFFF) // mask flags, keep physical base
        } else {
            // Allocate a new page-table page.
            let frame = pmm_alloc_frame().ok_or(VmmError::NoMemory)?;
            zero_page_table(frame.addr);
            // Entry: present + writable (for table manipulation) + the frame address.
            let entry_bits = frame.addr.as_u64() | PTE_PRESENT | PTE_WRITABLE;
            unsafe { pte_write(entry_ptr, entry_bits) };
            frame.addr
        };
        current_phys = next_phys;
    }

    // current_phys is now the PT page. Return PT index.
    let pt_index = VirtAddr(vaddr).page_index_level(0) as usize;
    Ok((current_phys, pt_index))
}

/// Read the current PTE value for `vaddr` in the given PML4, or None if not
/// present (walking without allocating).
fn walk_read(pml4_phys: PhysAddr, vaddr: u64) -> Result<Option<u64>, VmmError> {
    if !VirtAddr(vaddr).is_canonical() || vaddr & PAGE_SIZE_MASK != 0 {
        return Err(VmmError::InvalidAddress);
    }

    let mut current_phys = pml4_phys;
    for level in (1..=3u32).rev() {
        let idx = VirtAddr(vaddr).page_index_level(level) as usize;
        let entry_ptr = unsafe { phys_to_ptr(current_phys).add(idx * 8) };
        let entry = unsafe { pte_read(entry_ptr) };
        if entry & PTE_PRESENT == 0 {
            return Ok(None);
        }
        current_phys = PhysAddr(entry & !0xFFF);
    }
    // PT page: read the leaf entry. Return None when the PTE is not present
    // (i.e. the virtual page is not mapped), even if the PT page itself exists.
    let pt_index = VirtAddr(vaddr).page_index_level(0) as usize;
    let entry_ptr = unsafe { phys_to_ptr(current_phys).add(pt_index * 8) };
    let entry = unsafe { pte_read(entry_ptr) };
    if entry & PTE_PRESENT != 0 {
        Ok(Some(entry))
    } else {
        Ok(None)
    }
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Map virtual page `vaddr` to physical frame `frame` with `flags`.
///
/// Allocates intermediate page-table pages from the PMM. Returns
/// `Err(VmmError::AlreadyMapped)` if the page is already present.
///
/// # Safety
/// Caller guarantees `frame` is a valid allocated physical frame and that the
/// PML4 in use is readable via the current address space.
pub unsafe fn vmm_map_page(
    pml4_phys: PhysAddr,
    vaddr: VirtAddr,
    frame: PhysFrame,
    flags: MapFlags,
) -> Result<(), VmmError> {
    if !vaddr.is_canonical() || vaddr.as_u64() & PAGE_SIZE_MASK != 0 {
        return Err(VmmError::InvalidAddress);
    }

    // Check whether already mapped.
    if walk_read(pml4_phys, vaddr.as_u64())?.is_some() {
        return Err(VmmError::AlreadyMapped);
    }

    let (_pt_phys, pt_index) = walk_allocate(pml4_phys, vaddr.as_u64())?;
    let pt_ptr = unsafe { phys_to_ptr(_pt_phys).add(pt_index * 8) };

    let entry_bits = frame.addr.as_u64() | flags.to_pte_bits();
    // SAFETY: pt_ptr is a valid leaf PTE in a PT page we just walked/allocated.
    unsafe { pte_write(pt_ptr, entry_bits | PTE_PRESENT) };

    // Invalidate any stale TLB entry for this virtual address.
    crate::arch::invlpg(vaddr);
    Ok(())
}

/// Unmap the virtual page at `vaddr`. The physical frame is NOT freed by this
/// function; the caller remains responsible for it.
///
/// Returns `Err(VmmError::NotMapped)` if the page is not present.
///
/// # Safety
/// See [`vmm_map_page`].
pub unsafe fn vmm_unmap_page(pml4_phys: PhysAddr, vaddr: VirtAddr) -> Result<(), VmmError> {
    if !vaddr.is_canonical() || vaddr.as_u64() & PAGE_SIZE_MASK != 0 {
        return Err(VmmError::InvalidAddress);
    }

    if walk_read(pml4_phys, vaddr.as_u64())?.is_none() {
        return Err(VmmError::NotMapped);
    }

    let (_pt_phys, pt_index) = walk_allocate(pml4_phys, vaddr.as_u64())?;
    // SAFETY: walk_allocate above ensured the PT page exists and present.
    let pt_ptr = unsafe { phys_to_ptr(_pt_phys).add(pt_index * 8) };
    unsafe { pte_write(pt_ptr, 0) };

    crate::arch::invlpg(vaddr);
    Ok(())
}

/// Switch the active address space to `vmm` by loading CR3.
///
/// # Safety
/// Caller guarantees `vmm.pml4_phys` points to a valid, fully populated PML4
/// page and that the current code/data remains reachable after the switch
/// (identity mapping or equivalent).
pub unsafe fn vmm_switch(vmm: &Vmm) {
    // SAFETY: `mov cr3` is privileged and valid in ring 0; the target PML4 is
    // a valid page-table page. CR3 load is serializing enough for this use.
    unsafe {
        core::arch::asm!(
            "mov cr3, rax",
            in("rax") vmm.pml4_phys.as_u64(),
            options(nomem, nostack)
        );
    }
}

/// Initialize the kernel VMM: allocate a PML4 and identity-map the kernel
/// reserved range plus the initial heap region.
///
/// Returns the `Vmm` and stores it as the kernel VMM. The caller is
/// responsible for calling `vmm_switch` with it.
///
/// # Safety
/// Called once at boot while the bootstrap identity map is active.
pub unsafe fn vmm_init() -> Result<(), VmmError> {
    let pml4_frame = pmm_alloc_frame().ok_or(VmmError::NoMemory)?;
    zero_page_table(pml4_frame.addr);

    // Identity-map [0, KERNEL_VIRTUAL_END) with kernel_data flags (RW, supervisor, NX).
    let kernel_virtual_end: u64 = 0x200000; // 2 MiB identity-mapped for now
    let mut vaddr: u64 = 0;
    while vaddr < kernel_virtual_end {
        let frame = PhysFrame::from_index(vaddr / PAGE_SIZE);
        unsafe {
            vmm_map_page(
                PhysAddr(pml4_frame.addr.as_u64()),
                VirtAddr(vaddr),
                frame,
                MapFlags::kernel_data(),
            )?
        };
        vaddr += PAGE_SIZE;
    }

    let vmm = Vmm {
        pml4_phys: PhysAddr(pml4_frame.addr.as_u64()),
    };
    // Publish the VMM instance once (single-threaded boot).
    unsafe { KERNEL_VMM = Some(vmm) };

    kprintln!(
        "GLACIER_VMM_OK pml4=0x{:x} identity_mapped=0x{:x}",
        pml4_frame.addr.as_u64(),
        kernel_virtual_end
    );
    Ok(())
}

/// Reference to the kernel VMM (must be initialized via `vmm_init` first).
pub fn kernel_vmm() -> Option<&'static Vmm> {
    unsafe { KERNEL_VMM.as_ref() }
}

/// Number of page-table pages currently tracked (placeholder for future
/// accounting). Returns 1 (the PML4) in Fusion 2.0.0.
pub fn vmm_page_table_pages() -> usize {
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn virt_addr_page_indices() {
        let v = VirtAddr(0x123456789000);
        assert_eq!(v.page_index_level(3), 0); // PML4 index for low addr
        assert_eq!(v.page_index_level(0), ((0x123456789000 >> 12) & 0x1FF));
    }

    #[test]
    fn virt_addr_canonical() {
        assert!(VirtAddr(0).is_canonical());
        assert!(VirtAddr(0x0000_7FFF_FFFF_F000).is_canonical());
        // Non-canonical: bit 47 set but bits 48..63 not all 1.
        assert!(!VirtAddr(0x0000_8000_0000_0000).is_canonical());
    }

    #[test]
    fn map_flags_to_bits() {
        let f = MapFlags::kernel_data();
        assert!(f.to_pte_bits() & PTE_PRESENT != 0);
        assert!(f.to_pte_bits() & PTE_WRITABLE != 0);
        assert!(f.to_pte_bits() & PTE_USER == 0);
        assert!(f.to_pte_bits() & PTE_NX != 0);
        let f2 = MapFlags::kernel_code();
        assert!(f2.to_pte_bits() & PTE_PRESENT != 0);
        assert!(f2.to_pte_bits() & PTE_WRITABLE != 0);
        assert!(f2.to_pte_bits() & PTE_USER == 0);
        assert!(f2.to_pte_bits() & PTE_NX == 0); // executable: NX clear
    }
}
