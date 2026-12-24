//! # Glacier Kernel — freestanding core crate (Epoch 0.0.0 scaffold)
//!
//! Module:
//! Purpose: anchor crate for the freestanding (`x86_64-unknown-none`) build of
//!          the Glacier Kernel.
//! Epoch: 0.0.0
//! Status: SCAFFOLDED — proves that the pinned toolchain can compile a
//!         `#![no_std]` crate for the freestanding kernel target. It contains
//!         no boot entry, no CPU setup, no memory management and no drivers.
//! Owner: Glacier Kernel maintainer
//! Public API: [`KERNEL_VERSION`]
//! Internal API: none
//! Dependencies: `core` only (no `alloc`, no `std`, no external crates)
//! Initialization Order: none (not bootable in Epoch 0.0.0)
//! Execution Context: not applicable
//! Concurrency Model: not applicable
//! Memory Ownership: not applicable
//! Error Model: not applicable
//! Logging: not available yet (planned for Epoch 0.1.0 early boot serial log)
//! Security Invariants: none yet — no code executes
//! Tests: build verification through scripts/glacier.ps1 (target
//!        `x86_64-unknown-none`); no runtime tests exist yet
//! Known Limitations: not linked, not bootable, no panic handler, no linker
//!                    script, no allocator
//! Future Work: Epoch 0.1.0 adds the Multiboot2 entry path, linker script,
//!              early serial logging and a minimal panic handler.
//!
//! No subsystem modules are declared here on purpose: empty modules would
//! suggest functionality that does not exist yet.

#![no_std]

/// Kernel semantic version, taken from the workspace package version.
pub const KERNEL_VERSION: &str = env!("CARGO_PKG_VERSION");
