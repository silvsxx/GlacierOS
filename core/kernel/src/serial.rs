//! Early serial (COM1) and debug-console (port 0xE9) output for Fusion 1.0.0.
//!
//! Module:
//! Purpose: polled UART 16550 output at 115200 8N1 plus QEMU debugcon byte
//!          writes, used before any interrupt-driven console exists.
//! Status: IMPLEMENTED; boot validation pending QEMU.
//! Dependencies: [`crate::arch::outb`], [`crate::arch::inb`]
//! Logging: this module *is* the early log sink; interrupts are not used.
//! Security Invariants: bounded spin on LSR.THRE, so a missing UART cannot
//!          hang the boot path forever; output is byte-oriented only.

use core::fmt::{self, Write};

use crate::arch::{inb, outb};

const COM1: u16 = 0x3F8;
const DEBUGCON: u16 = 0xE9;

/// Writers always operate on the same stateless port pair.
pub struct SerialWriter;

/// Initialize COM1: 115200 baud, 8N1, FIFO enabled, polled mode.
pub fn init() {
    outb(COM1 + 1, 0x00); // disable UART interrupts
    outb(COM1 + 3, 0x80); // enable DLAB
    outb(COM1, 0x01); // divisor low = 1 (115200 baud)
    outb(COM1 + 1, 0x00); // divisor high = 0
    outb(COM1 + 3, 0x03); // 8 bits, no parity, 1 stop bit
    outb(COM1 + 2, 0xC7); // enable + clear FIFOs, 14-byte threshold
    outb(COM1 + 4, 0x0B); // DTR + RTS + OUT2
    // Drain any stale bytes so the first line is clean.
    for _ in 0..16 {
        if inb(COM1 + 5) & 0x01 == 0 {
            break;
        }
        let _ = inb(COM1);
    }
}

/// Wait (bounded) for the transmit holding register to become empty.
fn wait_tx_ready() {
    for _ in 0..100_000 {
        if inb(COM1 + 5) & 0x20 != 0 {
            return;
        }
    }
}

/// Write one byte to both COM1 and the QEMU debug console.
pub fn write_byte(byte: u8) {
    wait_tx_ready();
    outb(COM1, byte);
    outb(DEBUGCON, byte);
}

/// Write a single formatted message without a trailing newline.
pub fn print(args: fmt::Arguments<'_>) {
    let mut writer = SerialWriter;
    let _ = writer.write_fmt(args);
}

impl Write for SerialWriter {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        for byte in text.bytes() {
            write_byte(byte);
        }
        Ok(())
    }
}
