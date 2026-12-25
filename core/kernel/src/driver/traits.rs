//! Driver traits for Glacier Kernel Fusion 5.0.0

#![allow(static_mut_refs)]

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum DriverType {
    Unknown = 0, Block = 1, Character = 2, Console = 3, Network = 4, Storage = 5,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum DriverState {
    Uninitialized = 0, Probed = 1, Initialized = 2, Active = 3, Error = 4, Removed = 5,
}

pub type DriverResult<T> = Result<T, DriverError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum DriverError {
    Success = 0, NotFound = 1, Busy = 2, InvalidParam = 3, IoError = 4,
    NotSupported = 5, Timeout = 6, NoMemory = 7, DeviceError = 8,
}

pub trait Driver: Send + Sync {
    fn driver_type(&self) -> DriverType;
    fn name(&self) -> &str;
    fn version(&self) -> u32;
    fn state(&self) -> DriverState;
    fn probe(&mut self) -> DriverResult<bool>;
    fn init(&mut self) -> DriverResult<()>;
    fn start(&mut self) -> DriverResult<()>;
    fn stop(&mut self) -> DriverResult<()>;
    fn shutdown(&mut self) -> DriverResult<()>;
}

pub trait BlockDevice: Driver {
    fn block_size(&self) -> u32;
    fn total_blocks(&self) -> u64;
    fn read_block(&mut self, block: u64, buf: &mut [u8]) -> DriverResult<()>;
    fn write_block(&mut self, block: u64, buf: &[u8]) -> DriverResult<()>;
    fn flush(&mut self) -> DriverResult<()>;
}

pub trait ConsoleDevice: Driver {
    fn putchar(&mut self, ch: u8) -> DriverResult<()>;
    fn write(&mut self, buf: &[u8]) -> DriverResult<usize>;
    fn getchar(&mut self) -> DriverResult<Option<u8>>;
    fn clear(&mut self) -> DriverResult<()>;
}

pub struct DeviceManager {
    drivers: [Option<&'static dyn Driver>; 64],
    driver_count: usize,
}

impl DeviceManager {
    pub const fn new() -> Self {
        DeviceManager { drivers: [None; 64], driver_count: 0 }
    }
    pub fn register(&mut self, driver: &'static dyn Driver) -> DriverResult<()> {
        if self.driver_count >= 64 { return Err(DriverError::NoMemory); }
        self.drivers[self.driver_count] = Some(driver);
        self.driver_count += 1;
        Ok(())
    }
    pub fn get(&self, index: usize) -> Option<&'static dyn Driver> {
        if index < self.driver_count { self.drivers[index] } else { None }
    }
    pub const fn count(&self) -> usize { self.driver_count }
    pub fn find_by_name(&self, name: &str) -> Option<&'static dyn Driver> {
        for i in 0..self.driver_count {
            if let Some(d) = self.drivers[i] { if d.name() == name { return Some(d); } }
        }
        None
    }
}

impl Default for DeviceManager {
    fn default() -> Self { Self::new() }
}

static mut DEVICE_MANAGER: DeviceManager = DeviceManager::new();
pub unsafe fn device_manager() -> &'static mut DeviceManager {
    unsafe { &mut *&raw mut DEVICE_MANAGER }
}