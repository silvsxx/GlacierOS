//! Block device driver base for Glacier Kernel Fusion 5.0.0

use crate::driver::traits::*;

#[derive(Debug, Clone, Copy, Default)]
pub struct BlockStats {
    pub reads: u64,
    pub writes: u64,
    pub read_bytes: u64,
    pub write_bytes: u64,
    pub errors: u64,
}

pub struct BlockDeviceBase {
    name: &'static str,
    block_size: u32,
    total_blocks: u64,
    state: DriverState,
    stats: BlockStats,
}

impl BlockDeviceBase {
    pub const fn new(name: &'static str, block_size: u32, total_blocks: u64) -> Self {
        BlockDeviceBase {
            name, block_size, total_blocks,
            state: DriverState::Uninitialized,
            stats: BlockStats { reads: 0, writes: 0, read_bytes: 0, write_bytes: 0, errors: 0 },
        }
    }
    pub const fn stats(&self) -> BlockStats { self.stats }
}

impl Driver for BlockDeviceBase {
    fn driver_type(&self) -> DriverType { DriverType::Block }
    fn name(&self) -> &str { self.name }
    fn version(&self) -> u32 { 1 }
    fn state(&self) -> DriverState { self.state }
    fn probe(&mut self) -> DriverResult<bool> { Ok(self.total_blocks > 0) }
    fn init(&mut self) -> DriverResult<()> {
        if self.state == DriverState::Uninitialized { self.state = DriverState::Initialized; }
        Ok(())
    }
    fn start(&mut self) -> DriverResult<()> {
        if self.state == DriverState::Initialized { self.state = DriverState::Active; }
        Ok(())
    }
    fn stop(&mut self) -> DriverResult<()> {
        if self.state == DriverState::Active { self.state = DriverState::Initialized; }
        Ok(())
    }
    fn shutdown(&mut self) -> DriverResult<()> {
        self.state = DriverState::Uninitialized; Ok(())
    }
}

impl BlockDevice for BlockDeviceBase {
    fn block_size(&self) -> u32 { self.block_size }
    fn total_blocks(&self) -> u64 { self.total_blocks }
    fn read_block(&mut self, block: u64, buf: &mut [u8]) -> DriverResult<()> {
        if block >= self.total_blocks { return Err(DriverError::InvalidParam); }
        if buf.len() < self.block_size as usize { return Err(DriverError::InvalidParam); }
        self.stats.reads += 1;
        self.stats.read_bytes += self.block_size as u64;
        Ok(())
    }
    fn write_block(&mut self, block: u64, buf: &[u8]) -> DriverResult<()> {
        if block >= self.total_blocks { return Err(DriverError::InvalidParam); }
        if buf.len() < self.block_size as usize { return Err(DriverError::InvalidParam); }
        self.stats.writes += 1;
        self.stats.write_bytes += self.block_size as u64;
        Ok(())
    }
    fn flush(&mut self) -> DriverResult<()> { Ok(()) }
}

pub struct RamDisk {
    base: BlockDeviceBase,
    data: [u8; 65536],
    size_bytes: usize,
}

impl RamDisk {
    pub fn new(name: &'static str, size_bytes: usize) -> Self {
        let block_size: u32 = 4096;
        let total_blocks = (size_bytes / block_size as usize) as u64;
        RamDisk {
            base: BlockDeviceBase::new(name, block_size, total_blocks),
            data: [0u8; 65536],
            size_bytes,
        }
    }
}

impl Driver for RamDisk {
    fn driver_type(&self) -> DriverType { DriverType::Block }
    fn name(&self) -> &str { self.base.name() }
    fn version(&self) -> u32 { 1 }
    fn state(&self) -> DriverState { self.base.state() }
    fn probe(&mut self) -> DriverResult<bool> { Ok(true) }
    fn init(&mut self) -> DriverResult<()> { self.base.init() }
    fn start(&mut self) -> DriverResult<()> { self.base.start() }
    fn stop(&mut self) -> DriverResult<()> { self.base.stop() }
    fn shutdown(&mut self) -> DriverResult<()> { self.base.shutdown() }
}

impl BlockDevice for RamDisk {
    fn block_size(&self) -> u32 { self.base.block_size() }
    fn total_blocks(&self) -> u64 { self.base.total_blocks() }
    fn read_block(&mut self, block: u64, buf: &mut [u8]) -> DriverResult<()> {
        if block >= self.total_blocks() { return Err(DriverError::InvalidParam); }
        if buf.len() < self.block_size() as usize { return Err(DriverError::InvalidParam); }
        let offset = block as usize * self.block_size() as usize;
        let bs = self.block_size() as usize;
        buf[..bs].copy_from_slice(&self.data[offset..offset + bs]);
        self.base.stats.reads += 1;
        self.base.stats.read_bytes += bs as u64;
        Ok(())
    }
    fn write_block(&mut self, block: u64, buf: &[u8]) -> DriverResult<()> {
        if block >= self.total_blocks() { return Err(DriverError::InvalidParam); }
        if buf.len() < self.block_size() as usize { return Err(DriverError::InvalidParam); }
        let offset = block as usize * self.block_size() as usize;
        let bs = self.block_size() as usize;
        self.data[offset..offset + bs].copy_from_slice(&buf[..bs]);
        self.base.stats.writes += 1;
        self.base.stats.write_bytes += bs as u64;
        Ok(())
    }
    fn flush(&mut self) -> DriverResult<()> { Ok(()) }
}