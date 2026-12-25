//! Driver module for Glacier Kernel Fusion 5.0.0

pub mod traits;
pub mod block;
pub mod console;

use crate::driver::traits::device_manager;
use crate::kprintln;

/// Initialize the driver subsystem (Fusion 5.0.0)
pub fn init() {
    static mut CONSOLE: Option<console::SerialConsole> = None;
    unsafe {
        CONSOLE = Some(console::SerialConsole::new("COM1", 0x3F8));
        // Get raw pointer to the Option<SerialConsole>
        let console_opt_ptr: *mut Option<console::SerialConsole> = &mut *&raw mut CONSOLE;
        // Dereference to get Option<SerialConsole>, then get inner reference
        if let Some(console_ref) = unsafe { (*console_opt_ptr).as_mut() } {
            let _ = device_manager().register(console_ref);
        }
    }
    kprintln!("GLACIER_DRIVER_INIT_OK");
}