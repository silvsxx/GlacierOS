//! # Glacier Boot Library
//!
//! Module:
//! Purpose: pure, validated, host-testable knowledge shared by the Glacier
//!          Kernel (freestanding `x86_64-unknown-none`) and host-side tools.
//! Status: IMPLEMENTED and TESTED on the host for Fusion 1.0.0.
//! Public API: [`multiboot2`], [`cpu`], [`elf`]
//! Dependencies: `core` only; `#![forbid(unsafe_code)]`
//! Security Invariants: every byte-level structure is validated with bounded,
//!          overflow-checked arithmetic before extraction; no pointer dereference
//!          or allocation is performed here.
//! Known Limitations: memory-map normalization is a summary/normalization aid
//!          for Fusion 1.0.0, not an allocator (Fusion 2.0.0 owns the PMM/VMM).

#![no_std]
#![forbid(unsafe_code)]

#[cfg(test)]
extern crate std;

pub mod cpu;
pub mod elf;
pub mod multiboot2;
