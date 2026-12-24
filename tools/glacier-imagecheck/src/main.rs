//! Host-side validator for the Glacier Kernel boot image.
//!
//! Usage: glacier-imagecheck <path-to-kernel.elf>
//!
//! Exits 0 only when the file is a valid ELF64 x86_64 executable with a valid
//! Multiboot2 header in the first 32768 bytes and an entry point inside an
//! executable PT_LOAD segment. This tool is a host utility; it is never linked
//! into the freestanding kernel.

use std::env;
use std::fs;
use std::process::ExitCode;

use glacier_boot::elf::{PF_R, PF_W, PF_X, validate_executable};

fn main() -> ExitCode {
    let mut args = env::args_os();
    let _program = args.next();
    let path = match args.next() {
        Some(path) => path,
        None => {
            eprintln!("usage: glacier-imagecheck <path-to-kernel.elf>");
            return ExitCode::from(2);
        }
    };
    if args.next().is_some() {
        eprintln!("usage: glacier-imagecheck <path-to-kernel.elf>");
        return ExitCode::from(2);
    }

    let image = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!(
                "IMAGE CHECK: FAILED - cannot read {}: {error}",
                path.to_string_lossy()
            );
            return ExitCode::from(1);
        }
    };

    match validate_executable(&image) {
        Ok(validation) => {
            let header = validation.header;
            println!("IMAGE CHECK: OK - {} bytes, ELF64 EXEC x86_64", image.len());
            println!("entry=0x{:016x}", header.entry);
            println!(
                "load_segments={} executable_load_segments={} writable_segments={}",
                validation.load_segments,
                validation.executable_load_segments,
                validation.writable_segments
            );
            println!(
                "load_range=0x{:016x}..0x{:016x}",
                validation.lowest_load_address, validation.highest_load_address
            );
            println!(
                "multiboot2_offset=0x{:x} multiboot2_length={} (within first 32768 bytes, 8-byte aligned)",
                validation.multiboot2_offset, validation.multiboot2_length
            );
            println!("segment_flags: R={} W={} X={}", PF_R, PF_W, PF_X);
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("IMAGE CHECK: FAILED - {}: {error}", path.to_string_lossy());
            ExitCode::from(1)
        }
    }
}
