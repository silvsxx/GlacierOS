//! Console device driver base for Glacier Kernel Fusion 5.0.0

use crate::driver::traits::*;

pub struct ConsoleDeviceBase {
    name: &'static str,
    state: DriverState,
    chars_written: u64,
    chars_read: u64,
}

impl ConsoleDeviceBase {
    pub const fn new(name: &'static str) -> Self {
        ConsoleDeviceBase {
            name, state: DriverState::Uninitialized,
            chars_written: 0, chars_read: 0,
        }
    }
    pub const fn chars_written(&self) -> u64 { self.chars_written }
    pub const fn chars_read(&self) -> u64 { self.chars_read }
}

impl Driver for ConsoleDeviceBase {
    fn driver_type(&self) -> DriverType { DriverType::Console }
    fn name(&self) -> &str { self.name }
    fn version(&self) -> u32 { 1 }
    fn state(&self) -> DriverState { self.state }
    fn probe(&mut self) -> DriverResult<bool> { Ok(true) }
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

impl ConsoleDevice for ConsoleDeviceBase {
    fn putchar(&mut self, _ch: u8) -> DriverResult<()> {
        self.chars_written += 1; Ok(())
    }
    fn write(&mut self, buf: &[u8]) -> DriverResult<usize> {
        for &ch in buf { self.putchar(ch)?; }
        self.chars_written += buf.len() as u64;
        Ok(buf.len())
    }
    fn getchar(&mut self) -> DriverResult<Option<u8>> { Ok(None) }
    fn clear(&mut self) -> DriverResult<()> { Ok(()) }
}

pub struct SerialConsole {
    base: ConsoleDeviceBase,
    port: u16,
}

impl SerialConsole {
    pub fn new(name: &'static str, port: u16) -> Self {
        SerialConsole {
            base: ConsoleDeviceBase::new(name), port,
        }
    }
    pub const fn port(&self) -> u16 { self.port }
}

impl Driver for SerialConsole {
    fn driver_type(&self) -> DriverType { DriverType::Console }
    fn name(&self) -> &str { self.base.name() }
    fn version(&self) -> u32 { 1 }
    fn state(&self) -> DriverState { self.base.state() }
    fn probe(&mut self) -> DriverResult<bool> { Ok(true) }
    fn init(&mut self) -> DriverResult<()> { self.base.init() }
    fn start(&mut self) -> DriverResult<()> { self.base.start() }
    fn stop(&mut self) -> DriverResult<()> { self.base.stop() }
    fn shutdown(&mut self) -> DriverResult<()> { self.base.shutdown() }
}

impl ConsoleDevice for SerialConsole {
    fn putchar(&mut self, ch: u8) -> DriverResult<()> {
        unsafe { core::arch::asm!("out dx, al", in("dx") self.port, in("al") ch, options(nomem, nostack)); }
        self.base.chars_written += 1; Ok(())
    }
    fn write(&mut self, buf: &[u8]) -> DriverResult<usize> {
        for &ch in buf { self.putchar(ch)?; }
        self.base.chars_written += buf.len() as u64;
        Ok(buf.len())
    }
    fn getchar(&mut self) -> DriverResult<Option<u8>> {
        let data: u8;
        unsafe { core::arch::asm!("in al, dx", in("dx") self.port, out("al") data, options(nomem, nostack)); }
        self.base.chars_read += 1; Ok(Some(data))
    }
    fn clear(&mut self) -> DriverResult<()> {
        self.write(b"\x1b[2J\x1b[H")?; Ok(())
    }
}