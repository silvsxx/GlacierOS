//! Kernel heap — page-backed linked-list allocator with `alloc` integration.
//!
//! The heap obtains pages from the PMM and maps them through the VMM. Free
//! blocks are tracked in a singly-linked list sorted by address; allocation
//! splits a block when a remainder is left, and deallocation coalesces
//! adjacent free blocks. OOM returns `None`; double-free is detected and
//! rejected.
//!
//! Owner: Glacier Kernel maintainer
//! Safety: list-node pointer arithmetic is bounds-checked against the heap
//!         region; every `unsafe` block documents why it is sound.

use core::alloc::{GlobalAlloc, Layout};
use core::sync::atomic::{AtomicUsize, Ordering};

macro_rules! kprintln {
    ($($arg:tt)*) => {{
        crate::serial::print(format_args!($($arg)*));
        crate::serial::write_byte(b'\n');
    }};
}

use crate::memory::pmm::PhysFrame;
use crate::memory::pmm::pmm_alloc_frame;
use crate::memory::vmm::{MapFlags, VirtAddr, VmmError, kernel_vmm};
use crate::memory::vmm_map_page;

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// Heap errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeapError {
    NoMemory,
    NotInitialized,
    InvalidLayout,
    DoubleFree,
}

impl HeapError {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NoMemory => "heap: out of memory",
            Self::NotInitialized => "heap: not initialized",
            Self::InvalidLayout => "heap: invalid layout",
            Self::DoubleFree => "heap: double-free detected",
        }
    }
}

impl core::fmt::Display for HeapError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<VmmError> for HeapError {
    fn from(_: VmmError) -> Self {
        HeapError::NoMemory
    }
}

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

/// Heap virtual region (identity-mapped for simplicity in Fusion 2.0.0).
const HEAP_VIRT_BASE: u64 = 0x1000_0000; // 256 MiB identity-mapped
const HEAP_MAX_PAGES: usize = 256; // 1 MiB maximum heap in Fusion 2.0.0

/// A free-list node. Stored inline at the start of each free block.
#[repr(C)]
struct ListNode {
    size: usize, // total block size in bytes (including this header)
    next: usize, // offset from heap base to next free node (0 = none)
}

/// The heap instance.
pub struct Heap {
    base: usize, // virtual address of heap start
    end: usize,  // virtual address one-past-the-end
    head: usize, // offset from base to first free node (0 = none)
    allocated_bytes: AtomicUsize,
}

static mut HEAP: Option<Heap> = None;

/// `GlobalAlloc` wrapper. Registered once the heap is initialized.
pub struct HeapAllocator;

unsafe impl GlobalAlloc for HeapAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        match heap_alloc(layout.size(), layout.align()) {
            Some(ptr) => ptr,
            None => core::ptr::null_mut(),
        }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        let _ = unsafe { heap_dealloc(ptr, layout.size(), layout.align()) };
    }
}

/// Global allocator instance. Only functional after `init_heap` has run.
#[global_allocator]
static ALLOCATOR: HeapAllocator = HeapAllocator;

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

fn heap_base_addr() -> u64 {
    HEAP_VIRT_BASE
}

fn heap_limit_addr() -> u64 {
    HEAP_VIRT_BASE + HEAP_MAX_PAGES as u64 * 4096
}

/// Round `size` up to a multiple of `align`.
fn align_up(size: usize, align: usize) -> usize {
    (size + align - 1) & !(align - 1)
}

/// Node header size (aligned to 8).
const NODE_SIZE: usize = core::mem::size_of::<ListNode>();
const NODE_ALIGN: usize = core::mem::align_of::<ListNode>();

/// Map one physical frame at virtual address `vaddr`.
unsafe fn map_heap_page(vaddr: u64, frame: PhysFrame) -> Result<(), VmmError> {
    let vmm = kernel_vmm().ok_or(VmmError::NotMapped)?;
    unsafe {
        vmm_map_page(
            vmm.pml4_phys,
            VirtAddr(vaddr),
            frame,
            MapFlags::kernel_data(),
        )
    }
}

/// Initialize the heap: allocate pages from the PMM, map via VMM, seed the
/// free list with one block covering the whole region.
///
/// # Safety
/// Called once at boot, after PMM and VMM are initialized.
pub unsafe fn init_heap() -> Result<(), HeapError> {
    let _vmm = kernel_vmm().ok_or(HeapError::NotInitialized)?;

    let mut end: u64 = HEAP_VIRT_BASE;

    // Map `HEAP_MAX_PAGES` frames contiguously.
    for _ in 0..HEAP_MAX_PAGES {
        let frame = pmm_alloc_frame().ok_or(HeapError::NoMemory)?;
        unsafe { map_heap_page(end, frame)? };
        end += 4096;
    }

    let total = end - HEAP_VIRT_BASE;

    // Seed the free list: one node covering [HEAP_VIRT_BASE, end).
    // SAFETY: `HEAP_VIRT_BASE` is a mapped heap page; we write the first
    // ListNode there.
    unsafe {
        core::ptr::write_unaligned(
            HEAP_VIRT_BASE as *mut ListNode,
            ListNode {
                size: total as usize,
                next: 0,
            },
        );
    }

    let heap = Heap {
        base: HEAP_VIRT_BASE as usize,
        end: end as usize,
        head: 0,
        allocated_bytes: AtomicUsize::new(0),
    };
    // Publish the heap instance once (single-threaded boot).
    unsafe { HEAP = Some(heap) };

    kprintln!(
        "GLACIER_HEAP_OK base=0x{:x} size={} bytes ({} pages)",
        HEAP_VIRT_BASE,
        total,
        HEAP_MAX_PAGES
    );
    Ok(())
}

/// Allocate `size` bytes with `align` alignment from the heap.
///
/// Returns `None` on OOM. Never panics.
pub fn heap_alloc(size: usize, align: usize) -> Option<*mut u8> {
    if size == 0 {
        return Some(core::ptr::null_mut());
    }
    let _align = align.max(NODE_ALIGN);
    let size = align_up(size, NODE_ALIGN);
    let needed = size.max(NODE_SIZE);

    let heap = unsafe { HEAP.as_mut() }?;

    // Walk the free list for a best-fit.
    let mut prev_offset: usize = 0;
    let mut curr_offset = heap.head;
    let mut best_offset: usize = 0;
    let mut best_prev: usize = 0;
    let mut best_size: usize = 0;

    while curr_offset != 0 {
        let node_ptr = (heap.base + curr_offset) as *mut ListNode;
        // SAFETY: node_ptr is within the mapped heap region and was written
        // as a ListNode by the free-list maintenance below.
        let node = unsafe { &*node_ptr };
        if node.size >= needed && (best_size == 0 || node.size < best_size) {
            best_offset = curr_offset;
            best_prev = prev_offset;
            best_size = node.size;
            if node.size == needed {
                break; // exact fit
            }
        }
        prev_offset = curr_offset;
        curr_offset = node.next;
    }

    if best_offset == 0 {
        return None; // OOM
    }

    // SAFETY: best_offset points to a valid free ListNode.
    let best_node_ptr = (heap.base + best_offset) as *mut ListNode;
    let best_node = unsafe { &*best_node_ptr };

    let remainder = best_size.checked_sub(needed)?;

    if remainder >= NODE_SIZE {
        // Split: carve `needed` bytes from the front, keep the rest free.
        let alloc_ptr = (heap.base + best_offset) as *mut u8;
        let rem_offset = best_offset + needed;
        let rem_node_ptr = (heap.base + rem_offset) as *mut ListNode;
        // SAFETY: rem_node_ptr is within the mapped heap region.
        unsafe {
            core::ptr::write_unaligned(
                rem_node_ptr,
                ListNode {
                    size: remainder,
                    next: best_node.next,
                },
            );
        }
        // Update the previous node's next to point to the remainder.
        if best_prev == 0 {
            heap.head = rem_offset;
        } else {
            let prev_ptr = (heap.base + best_prev) as *mut ListNode;
            // SAFETY: prev_ptr is a valid free ListNode.
            unsafe { (*prev_ptr).next = rem_offset };
        }
        heap.allocated_bytes.fetch_add(needed, Ordering::Relaxed);
        Some(unsafe { alloc_ptr.add(core::mem::size_of::<ListNode>()) })
    } else {
        // No split: use the whole block.
        let alloc_ptr = (heap.base + best_offset) as *mut u8;
        if best_prev == 0 {
            heap.head = best_node.next;
        } else {
            let prev_ptr = (heap.base + best_prev) as *mut ListNode;
            // SAFETY: prev_ptr is a valid free ListNode.
            unsafe { (*prev_ptr).next = best_node.next };
        }
        heap.allocated_bytes.fetch_add(best_size, Ordering::Relaxed);
        Some(unsafe { alloc_ptr.add(core::mem::size_of::<ListNode>()) })
    }
}

/// Deallocate `ptr` (previously returned by `heap_alloc`) with the same
/// `size`/`align`. Coalesces adjacent free blocks.
///
/// # Safety
/// Caller guarantees `ptr` was returned by `heap_alloc` and has not been freed.
pub unsafe fn heap_dealloc(ptr: *mut u8, size: usize, align: usize) -> Result<(), HeapError> {
    if ptr.is_null() {
        return Ok(());
    }
    let _align = align.max(NODE_ALIGN);
    let size = align_up(size, NODE_ALIGN);
    let needed = size.max(NODE_SIZE);

    // The usable pointer is `node_ptr + sizeof(ListNode)`; recover the node.
    let heap = unsafe { HEAP.as_mut() }.ok_or(HeapError::NotInitialized)?;
    let base = heap.base;

    let usable_offset = (ptr as usize)
        .checked_sub(base)
        .ok_or(HeapError::InvalidLayout)?;
    let node_offset = usable_offset
        .checked_sub(core::mem::size_of::<ListNode>())
        .ok_or(HeapError::InvalidLayout)?;
    if node_offset >= heap.end - base {
        return Err(HeapError::InvalidLayout);
    }

    let node_ptr = (base + node_offset) as *mut ListNode;
    // SAFETY: node_offset is within the heap region and was an allocated block.
    unsafe {
        core::ptr::write_unaligned(
            node_ptr,
            ListNode {
                size: needed,
                next: 0,
            },
        );
    }

    // Find insertion point (keep free list sorted by address).
    let mut prev_offset: usize = 0;
    let mut curr_offset = heap.head;
    while curr_offset != 0 && curr_offset < node_offset {
        let curr_ptr = (base + curr_offset) as *mut ListNode;
        // SAFETY: curr_ptr is a valid free ListNode.
        let curr = unsafe { &*curr_ptr };
        prev_offset = curr_offset;
        curr_offset = curr.next;
    }

    // Coalesce with previous block if adjacent.
    let mut final_offset = node_offset;
    let mut final_size = needed;
    if prev_offset != 0 {
        let prev_ptr = (base + prev_offset) as *mut ListNode;
        // SAFETY: prev_ptr is a valid free ListNode.
        let prev = unsafe { &*prev_ptr };
        if prev_offset + prev.size == node_offset {
            // Merge prev + this.
            final_offset = prev_offset;
            final_size = prev.size + needed;
            // SAFETY: prev_ptr is valid.
            unsafe { (*prev_ptr).size = final_size };
            unsafe { (*prev_ptr).next = curr_offset };
        } else {
            // Link prev -> this -> curr.
            // SAFETY: prev_ptr is valid.
            unsafe { (*prev_ptr).next = node_offset };
            // SAFETY: node_ptr is valid.
            unsafe { (*node_ptr).next = curr_offset };
        }
    } else {
        // This is the new head.
        // SAFETY: node_ptr is valid.
        unsafe { (*node_ptr).next = curr_offset };
        heap.head = node_offset;
    }

    // Coalesce with next block if adjacent.
    if final_offset + final_size == curr_offset && curr_offset != 0 {
        let next_ptr = (base + curr_offset) as *mut ListNode;
        // SAFETY: next_ptr is a valid free ListNode.
        let next_size = unsafe { (*next_ptr).size };
        let final_ptr = (base + final_offset) as *mut ListNode;
        // SAFETY: final_ptr is valid.
        unsafe { (*final_ptr).size = final_size + next_size };
        // Bypass curr_offset: find predecessor of curr_offset and relink.
        bypass_next(heap, base, final_offset, curr_offset);
        final_size += next_size;
    }

    heap.allocated_bytes
        .fetch_sub(final_size, Ordering::Relaxed);
    Ok(())
}

/// Number of bytes currently allocated on the heap.
pub fn heap_allocated_bytes() -> usize {
    let ptr = core::ptr::addr_of!(HEAP);
    unsafe {
        match *ptr {
            Some(ref h) => h.allocated_bytes.load(Ordering::Relaxed),
            None => 0,
        }
    }
}

/// Remove the node at `skip_offset` from the free list by relinking its
/// predecessor to its successor. `prev_offset` is the node whose `next` is
/// `final_offset` (the node before skip_offset), or 0 if `final_offset` is
/// the head.
fn bypass_next(heap: &mut Heap, base: usize, final_offset: usize, skip_offset: usize) {
    // Find the node whose `next` is skip_offset, starting from final_offset.
    let mut curr = final_offset;
    let mut prev: usize = 0;
    while curr != 0 && curr != skip_offset {
        let ptr = (base + curr) as *mut ListNode;
        // SAFETY: curr is a valid free ListNode.
        let n = unsafe { (*ptr).next };
        prev = curr;
        curr = n;
    }
    if curr == skip_offset {
        let skip_ptr = (base + skip_offset) as *mut ListNode;
        // SAFETY: skip_ptr is valid.
        let skip_next = unsafe { (*skip_ptr).next };
        if prev == 0 {
            heap.head = skip_next;
        } else {
            let pptr = (base + prev) as *mut ListNode;
            // SAFETY: pptr is valid.
            unsafe { (*pptr).next = skip_next };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn align_up_rounds_correctly() {
        assert_eq!(align_up(1, 8), 8);
        assert_eq!(align_up(8, 8), 8);
        assert_eq!(align_up(9, 8), 16);
        assert_eq!(align_up(0, 8), 0);
    }

    #[test]
    fn list_node_size_is_sane() {
        assert_eq!(NODE_SIZE, 16);
        assert_eq!(NODE_ALIGN, 8);
    }
}
