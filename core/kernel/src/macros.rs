//! Shared macros for Glacier Kernel
//!
//! Provides kprint! and kprintln! macros usable across all kernel modules.

/// Print to serial without newline.
#[macro_export]
macro_rules! kprint {
    ($($arg:tt)*) => {
        $crate::serial::print(format_args!($($arg)*))
    };
}

/// Print to serial with newline.
#[macro_export]
macro_rules! kprintln {
    ($($arg:tt)*) => {{
        $crate::serial::print(format_args!($($arg)*));
        $crate::serial::write_byte(b'\n');
    }};
}