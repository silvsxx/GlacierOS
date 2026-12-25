//! Process module for Glacier Kernel Fusion 5.0.0
//!
//! Provides process management, user address spaces, and process scheduling.

pub mod user;

pub use user::*;

use crate::kprintln;

/// Initialize the process manager (Fusion 5.0.0)
pub fn init() {
    kprintln!("GLACIER_PROCESS_INIT_START");
    kprintln!("GLACIER_PROCESS_INIT_OK");
}