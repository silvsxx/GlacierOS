//! Block manager for GLFS
//! Manages bitmap-based block allocation for the filesystem.

use crate::driver::traits::BlockDevice;

/// Block manager for GLFS filesystem
pub struct BlockManager {
    total_blocks: u64,
    bitmap: [u8; 8192], // 65536 bits = 8192 bytes = covers 65536 blocks
    allocated: u64,
}

impl BlockManager {
    /// Create a new block manager
    pub fn new(total_blocks: u64) -> Self {
        BlockManager {
            total_blocks,
            bitmap: [0u8; 8192],
            allocated: 0,
        }
    }

    /// Allocate a block
    pub fn alloc(&mut self) -> Option<u64> {
        if self.allocated >= self.total_blocks {
            return None;
        }
        for i in 0..self.total_blocks {
            let byte_idx = (i / 8) as usize;
            let bit_idx = i % 8;
            if self.byte_get(byte_idx) & (1 << bit_idx) == 0 {
                self.byte_set(byte_idx, self.byte_get(byte_idx) | (1 << bit_idx));
                self.allocated += 1;
                return Some(i);
            }
        }
        None
    }

    /// Free a block
    pub fn free(&mut self, block: u64) {
        if block >= self.total_blocks {
            return;
        }
        let byte_idx = (block / 8) as usize;
        let bit_idx = block % 8;
        self.byte_set(byte_idx, self.byte_get(byte_idx) & !(1 << bit_idx));
        if self.allocated > 0 {
            self.allocated -= 1;
        }
    }

    /// Check if block is allocated
    pub fn is_allocated(&self, block: u64) -> bool {
        if block >= self.total_blocks {
            return false;
        }
        let byte_idx = (block / 8) as usize;
        let bit_idx = block % 8;
        self.byte_get(byte_idx) & (1 << bit_idx) != 0
    }

    /// Get number of allocated blocks
    pub const fn allocated_count(&self) -> u64 {
        self.allocated
    }

    /// Get total blocks
    pub const fn total_blocks(&self) -> u64 {
        self.total_blocks
    }

    fn byte_get(&self, idx: usize) -> u8 {
        if idx < self.bitmap.len() {
            self.bitmap[idx]
        } else {
            0
        }
    }

    fn byte_set(&mut self, idx: usize, val: u8) {
        if idx < self.bitmap.len() {
            self.bitmap[idx] = val;
        }
    }
}

impl Default for BlockManager {
    fn default() -> Self {
        Self::new(0)
    }
}