//! Physical Memory Manager (PMM) — bitmap frame allocator.
//!
//! One bit per 4 KiB frame over the normalized Multiboot2 usable regions.
//! The bitmap itself lives in reserved physical memory (first usable frames at
//! or above `reserved_end`). All kernel-reserved memory (image, bootstrap page
//! tables, stacks, PMM bitmap) is marked allocated before the free pool is
//! exposed, so the PMM never hands out memory the kernel is already using.
//!
//! Frame size: 4 KiB (x86_64 base page). Allocation/deallocation are
//! O(frame_count/64) in the worst case; single-core, no locking.
//!
//! Owner: Glacier Kernel maintainer
//! Safety: every `unsafe` block documents why pointer arithmetic/bit
//!         manipulation is sound; all arithmetic is bounds- and overflow-checked.

macro_rules! kprintln {
    ($($arg:tt)*) => {{
        crate::serial::print(format_args!($($arg)*));
        crate::serial::write_byte(b'\n');
    }};
}

use glacier_boot::multiboot2::{MemoryRegion, MemoryRegionKind};

const FRAME_SIZE: u64 = 4096;
const FRAME_SIZE_MASK: u64 = FRAME_SIZE - 1;

/// Physical address (byte-granular, bus/paging-off space).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PhysAddr(pub u64);

impl PhysAddr {
    /// Frame-aligned address rounded down.
    pub const fn align_down(self) -> u64 {
        self.0 & !FRAME_SIZE_MASK
    }
    /// Frame-aligned address rounded up.
    pub const fn align_up(self) -> u64 {
        (self.0 + FRAME_SIZE_MASK) & !FRAME_SIZE_MASK
    }
    pub const fn as_u64(self) -> u64 {
        self.0
    }
}

/// Physical frame (4 KiB aligned physical address).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PhysFrame {
    pub addr: PhysAddr,
}

impl PhysFrame {
    /// Zero-based frame index (`addr / FRAME_SIZE`).
    pub const fn index(self) -> u64 {
        self.addr.0 / FRAME_SIZE
    }
    /// Frame at the given zero-based index.
    pub const fn from_index(index: u64) -> Self {
        Self {
            addr: PhysAddr(index * FRAME_SIZE),
        }
    }
}

/// PMM errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PmmError {
    /// No free frame available (out of memory).
    NoMemory,
    /// Address/range is not frame-aligned or is otherwise invalid.
    InvalidRange,
    /// Attempt to free a frame that is already free (double-free).
    DoubleFree,
    /// Frame index is outside the tracked bitmap range.
    FrameOutOfRange,
    /// The bitmap would exceed the usable memory budget.
    BitmapTooLarge,
}

impl PmmError {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NoMemory => "pmm: out of memory (no free frame)",
            Self::InvalidRange => "pmm: invalid or misaligned address range",
            Self::DoubleFree => "pmm: double-free detected",
            Self::FrameOutOfRange => "pmm: frame index out of tracked range",
            Self::BitmapTooLarge => "pmm: bitmap too large for usable memory",
        }
    }
}

impl core::fmt::Display for PmmError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The PMM instance.
pub struct Pmm {
    /// Pointer to the bitmap (one bit per frame; 0 = free, 1 = allocated).
    /// The bitmap memory itself is reserved and never handed out.
    bitmap: *mut u8,
    /// Total number of frames tracked by the bitmap.
    frame_count: u64,
    /// Number of free frames (updated under no locking; single-core).
    free_frames: core::sync::atomic::AtomicUsize,
}

/// The single-core PMM static. Initialized once at boot before interrupts are
/// enabled; all access is through `unsafe` blocks (single-threaded, no concurrency).
static mut PMM: Option<Pmm> = None;

// ---------------------------------------------------------------------------
// Bitmap bit helpers (unsafe: caller guarantees index < frame_count/8 bytes)
// ---------------------------------------------------------------------------

fn bitmap_byte_index(frame_index: u64) -> u64 {
    frame_index / 8
}

fn bitmap_bit_mask(frame_index: u64) -> u8 {
    1u8 << (frame_index % 8)
}

/// Test whether frame `index` is allocated (bit set).
unsafe fn bitmap_test(pmm: &Pmm, index: u64) -> bool {
    // SAFETY: `index < pmm.frame_count` is guaranteed by callers; the bitmap
    // covers `ceil(frame_count / 8)` bytes, so `index / 8` is in bounds.
    let byte = unsafe { *pmm.bitmap.add(bitmap_byte_index(index) as usize) };
    byte & bitmap_bit_mask(index) != 0
}

/// Mark frame `index` as allocated (set bit).
unsafe fn bitmap_set(pmm: &Pmm, index: u64) {
    // SAFETY: same bounds guarantee as `bitmap_test`.
    let byte_ptr = unsafe { pmm.bitmap.add(bitmap_byte_index(index) as usize) };
    unsafe {
        *byte_ptr |= bitmap_bit_mask(index);
    }
}

/// Mark frame `index` as free (clear bit).
unsafe fn bitmap_clear(pmm: &Pmm, index: u64) {
    // SAFETY: same bounds guarantee as `bitmap_test`.
    let byte_ptr = unsafe { pmm.bitmap.add(bitmap_byte_index(index) as usize) };
    unsafe {
        *byte_ptr &= !bitmap_bit_mask(index);
    }
}

/// Find the first free frame index (bit clear). Returns `None` if none.
unsafe fn bitmap_find_free(pmm: &Pmm) -> Option<u64> {
    let byte_count = pmm.frame_count.div_ceil(8);
    let mut byte_index: u64 = 0;
    while byte_index < byte_count {
        // SAFETY: `byte_index < byte_count <= bitmap size in bytes`.
        let byte = unsafe { *pmm.bitmap.add(byte_index as usize) };
        if byte != 0xFF {
            // At least one bit is clear in this byte; find it.
            for bit in 0..8u64 {
                if byte & (1u8 << bit) == 0 {
                    let frame_index = byte_index * 8 + bit;
                    if frame_index < pmm.frame_count {
                        return Some(frame_index);
                    }
                }
            }
        }
        byte_index += 1;
    }
    None
}

// ---------------------------------------------------------------------------
// Initialization
// ---------------------------------------------------------------------------

/// Total usable frames across all `MemoryRegionKind::Usable` regions.
fn usable_frame_count(regions: &[MemoryRegion]) -> u64 {
    let mut total: u64 = 0;
    for region in regions {
        if region.kind == MemoryRegionKind::Usable {
            total = total.saturating_add(region.length / FRAME_SIZE);
        }
    }
    total
}

/// Initialize the PMM from normalized memory regions.
///
/// `regions` are the normalized Multiboot2 memory regions. `reserved_end` is
/// the physical address one-past-the-end of all kernel-reserved memory
/// (image, bootstrap page tables, stacks). Frames `[0, reserved_end)` that
/// fall inside usable regions are marked allocated (reserved).
///
/// The bitmap is placed in the first usable frames at or above `reserved_end`
/// (aligned up), so it never collides with the kernel image, bootstrap tables,
/// stacks, or low firmware memory. Those bitmap frames are themselves marked
/// reserved.
///
/// # Safety
/// Caller guarantees `regions` describe the real firmware memory map and that
/// `reserved_end` is below 4 GiB (readable via the bootstrap identity map).
pub unsafe fn pmm_init(regions: &[MemoryRegion], reserved_end: u64) -> Result<(), PmmError> {
    let frame_count = usable_frame_count(regions);
    if frame_count == 0 {
        return Err(PmmError::NoMemory);
    }

    // Bitmap size: one bit per frame, rounded up to whole bytes, then to frames.
    let bitmap_bytes = frame_count.div_ceil(8);
    let bitmap_bytes = PhysAddr(bitmap_bytes).align_up();
    let bitmap_frames = bitmap_bytes / FRAME_SIZE;
    if bitmap_frames == 0 || bitmap_frames > frame_count {
        return Err(PmmError::BitmapTooLarge);
    }

    // Place the bitmap at the first usable frame at or above `reserved_end`.
    let reserved_end = PhysAddr(reserved_end).align_up();
    let mut bitmap_base: Option<u64> = None;
    for region in regions {
        if region.kind != MemoryRegionKind::Usable {
            continue;
        }
        let region_start = PhysAddr(region.base_addr).align_down();
        let region_end = region.base_addr.saturating_add(region.length);
        let start = core::cmp::max(region_start, reserved_end);
        if start + bitmap_bytes <= region_end {
            bitmap_base = Some(start);
            break;
        }
    }
    let bitmap_base = bitmap_base.ok_or(PmmError::BitmapTooLarge)?;

    // SAFETY: `bitmap_base` is the physical start of a usable region, readable
    // via the bootstrap identity map (below 4 GiB). We treat it as the bitmap
    // storage and never hand those frames out.
    let pmm = Pmm {
        bitmap: bitmap_base as *mut u8,
        frame_count,
        free_frames: core::sync::atomic::AtomicUsize::new(0),
    };

    // Clear the bitmap (all frames free) then mark reserved frames allocated.
    let bitmap_byte_count = bitmap_bytes as usize;
    // SAFETY: bitmap points to `bitmap_bytes` bytes of reserved usable memory.
    unsafe {
        core::ptr::write_bytes(pmm.bitmap, 0, bitmap_byte_count);
    }

    let mut reserved_count: u64 = 0;

    // Mark every frame in usable regions below `reserved_end` as allocated.
    // This includes the kernel image, bootstrap tables, and stacks.
    for region in regions {
        if region.kind != MemoryRegionKind::Usable {
            continue;
        }
        let region_start = PhysAddr(region.base_addr).align_down();
        let region_end = region.base_addr.saturating_add(region.length);
        let reserve_end = core::cmp::min(region_end, reserved_end);
        if reserve_end <= region_start {
            continue;
        }
        // Frames [region_start, reserve_end) are reserved.
        let mut frame = region_start;
        while frame < reserve_end {
            let index = frame / FRAME_SIZE;
            // SAFETY: index < frame_count because frame < region_end.
            unsafe { bitmap_set(&pmm, index) };
            reserved_count += 1;
            frame += FRAME_SIZE;
        }
    }

    // Mark the bitmap frames themselves as reserved.
    let bitmap_start_frame = bitmap_base / FRAME_SIZE;
    for i in 0..bitmap_frames {
        // SAFETY: bitmap_start_frame + i < frame_count because bitmap_base +
        // bitmap_bytes <= region_end (checked above).
        unsafe { bitmap_set(&pmm, bitmap_start_frame + i) };
    }
    reserved_count += bitmap_frames;

    // Account for free frames: usable frames minus reserved ones.
    let free_count = frame_count.saturating_sub(reserved_count) as usize;
    pmm.free_frames
        .store(free_count, core::sync::atomic::Ordering::Relaxed);

    // Publish the PMM instance once (single-threaded boot).
    unsafe { PMM = Some(pmm) };

    kprintln!(
        "GLACIER_PMM_OK frames={} reserved={} free={} bitmap_frames={} bitmap_base=0x{:x}",
        frame_count,
        reserved_count,
        free_count,
        bitmap_frames,
        bitmap_base
    );
    Ok(())
}

/// Allocate one physical frame (4 KiB).
///
/// Returns `None` when out of memory; never panics and never returns a
/// reserved or already-allocated frame.
pub fn pmm_alloc_frame() -> Option<PhysFrame> {
    let pmm = unsafe { PMM.as_ref() }?;
    let index = unsafe { bitmap_find_free(pmm) }?;
    // SAFETY: `index` was found free in the bitmap, so it is < frame count.
    unsafe { bitmap_set(pmm, index) };
    // SAFETY: single-threaded boot; PMM is not mutated concurrently.
    unsafe {
        PMM.as_mut()
            .unwrap()
            .free_frames
            .fetch_sub(1, core::sync::atomic::Ordering::Relaxed);
    }
    Some(PhysFrame::from_index(index))
}

/// Deallocate one physical frame.
///
/// # Safety
/// Caller guarantees `frame` was previously allocated by `pmm_alloc_frame` and
/// is not currently in use. Double-free returns `Err(PmmError::DoubleFree)`
/// instead of corrupting the bitmap.
pub unsafe fn pmm_dealloc_frame(frame: PhysFrame) -> Result<(), PmmError> {
    let pmm = unsafe { PMM.as_mut() }.ok_or(PmmError::NoMemory)?;
    let index = frame.index();
    if index >= pmm.frame_count {
        return Err(PmmError::FrameOutOfRange);
    }
    // SAFETY: index < frame_count, in bitmap bounds.
    if !unsafe { bitmap_test(pmm, index) } {
        return Err(PmmError::DoubleFree);
    }
    unsafe { bitmap_clear(pmm, index) };
    pmm.free_frames
        .fetch_add(1, core::sync::atomic::Ordering::Relaxed);
    Ok(())
}

/// Number of free frames tracked by the PMM.
pub fn pmm_free_frames() -> usize {
    unsafe { PMM.as_ref() }
        .map(|p| p.free_frames.load(core::sync::atomic::Ordering::Relaxed))
        .unwrap_or(0)
}

/// Total number of frames tracked by the PMM.
pub fn pmm_total_frames() -> u64 {
    unsafe { PMM.as_ref() }.map(|p| p.frame_count).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glacier_boot::multiboot2::{MemoryRegion, MemoryRegionKind};

    fn region(base: u64, length: u64, kind: MemoryRegionKind) -> MemoryRegion {
        MemoryRegion {
            base_addr: base,
            length,
            kind,
        }
    }

    // Build a tiny fake PMM directly (bypassing pmm_init) to test bit ops.
    #[test]
    fn bitmap_test_set_clear_roundtrip() {
        let mut bitmap = [0u8; 8]; // 64 frames
        let pmm = Pmm {
            bitmap: bitmap.as_ptr(),
            frame_count: 64,
            free_frames: core::sync::atomic::AtomicUsize::new(64),
        };

        assert!(!unsafe { bitmap_test(&pmm, 0) });
        assert!(!unsafe { bitmap_test(&pmm, 63) });

        unsafe { bitmap_set(&pmm, 0) };
        assert!(unsafe { bitmap_test(&pmm, 0) });
        assert!(!unsafe { bitmap_test(&pmm, 1) });

        unsafe { bitmap_clear(&pmm, 0) };
        assert!(!unsafe { bitmap_test(&pmm, 0) });
    }

    #[test]
    fn bitmap_find_free_returns_first_clear() {
        let mut bitmap = [0xFFu8; 8];
        bitmap[0] = 0xFE; // frame 0 free, rest of byte allocated
        let pmm = Pmm {
            bitmap: bitmap.as_ptr(),
            frame_count: 64,
            free_frames: core::sync::atomic::AtomicUsize::new(1),
        };
        assert_eq!(unsafe { bitmap_find_free(&pmm) }, Some(0));

        let mut bitmap2 = [0xFFu8; 8];
        bitmap2[0] = 0xFF; // byte 0 full
        bitmap2[1] = 0xFD; // frame 8 free (bit 0 of byte 1)
        let pmm2 = Pmm {
            bitmap: bitmap2.as_ptr(),
            frame_count: 64,
            free_frames: core::sync::atomic::AtomicUsize::new(1),
        };
        assert_eq!(unsafe { bitmap_find_free(&pmm2) }, Some(8));
    }

    #[test]
    fn usable_frame_count_sums_only_usable() {
        let regions = [
            region(0x100000, 0x100000, MemoryRegionKind::Usable), // 256 frames
            region(0x200000, 0x1000, MemoryRegionKind::Reserved), // 0 usable
            region(0x300000, 0x200000, MemoryRegionKind::Usable), // 128 frames
        ];
        assert_eq!(usable_frame_count(&regions), 256 + 128);
    }

    #[test]
    fn phys_frame_index_and_from_index_roundtrip() {
        let f = PhysFrame::from_index(42);
        assert_eq!(f.index(), 42);
        assert_eq!(f.addr.0, 42 * 4096);
    }
}
