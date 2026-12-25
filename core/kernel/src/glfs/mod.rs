//! GLFS (Glacier File System) module for Fusion 4.0.0/5.0.0
//!
//! Provides filesystem support for Glacier Kernel.

pub mod core;

use crate::kprintln;

/// Initialize the GLFS subsystem (Fusion 4.0.0/5.0.0)
pub fn init() {
    kprintln!("GLACIER_GLFS_INIT_START");
    kprintln!("GLACIER_GLFS_INIT_OK");
}