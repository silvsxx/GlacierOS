# Changelog

All notable changes to Glacier Kernel are documented here. The format follows
the spirit of Keep a Changelog; versions follow the Epoch roadmap in
`ROADMAP.md`. This changelog starts fresh at the new-generation `0.0.0`; no
prior generation entries exist.

## [0.0.0] — 2026-12-23 — Epoch 0.0.0: Foundation & Architecture Reset

### Added

- Repository/environment audit: `REWRITE_AUDIT.md` (empty greenfield workspace,
  no prior Git history or license; host toolchain findings and risks).
- Architecture and governance baseline: `ARCHITECTURE.md`, `ROADMAP.md`,
  `CONTRIBUTING.md`, `SECURITY.md`, `UPSTREAM_SOURCES.md`, `README.md`.
- Decision records: `docs/decisions/ADR-0001-kernel-model.md`,
  `ADR-0002-language-boundaries.md`, `ADR-0003-boot-protocol.md`,
  `ADR-0004-repository-build-foundation.md`.
- Contracts and designs: `docs/architecture/ABI.md`,
  `docs/architecture/DRIVER_MODEL.md`, `docs/architecture/MEMORY_MODEL.md`,
  `docs/architecture/BUILD_SYSTEM.md`,
  `docs/architecture/BOOT_HANDOFF_CONTRACT.md`.
- Boot planning: `docs/boot/GRUB_MULTIBOOT2.md`, `docs/boot/MULTIBOOT2.md`.
- Testing and traceability: `docs/testing/TEST_STRATEGY.md`,
  `docs/testing/TEST_MATRIX.md`, `docs/requirements/TRACEABILITY.md`.
- Epoch report: `docs/releases/EPOCH_0.0.0.md`.
- License: `LICENSE` (verbatim GNU GPL v3 text, GPL-3.0-only direction).
- Cargo workspace: root `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`
  (pins Rust 1.95.0, edition 2024, target `x86_64-unknown-none`),
  `.cargo/config.toml` (`target-dir = build/cargo`), `.gitignore`.
- Freestanding kernel crate scaffold: `core/kernel/` (`glacier-kernel`,
  `#![no_std]`, rlib, compiles for `x86_64-unknown-none`; **not bootable**).
- Host toolchain verifier: `tools/glacier-doctor/` with 6 unit tests.
- Task runner: `scripts/glacier.ps1` (single source of truth; ASCII-only for
  PowerShell 5.1) and delegating `Makefile`; commands: help, doctor, fmt,
  fmt-check, check, clippy, test, probes, build, verify, clean.
- Freestanding toolchain probes: `tests/toolchain/cpp_probe.cpp` and
  `tests/toolchain/asm_probe.S` (compile + ELF inspection; never linked into a
  kernel).

### Verified

- `scripts/glacier.ps1 verify` passed on the audit host (2026-12-23): toolchain
  doctor, `cargo fmt --check`, `cargo check` (host tool + kernel
  `x86_64-unknown-none`), `cargo clippy -D warnings`, 6 host unit tests,
  release builds, C++20/assembly ELF64 probes with no undefined symbols or
  static-initialization sections. Log: `build/reports/verify.log`; details in
  `docs/releases/EPOCH_0.0.0.md`.

### Not included (by scope)

- No bootable kernel, Multiboot2 header/parser, entry trampoline, linker
  script, panic handler, serial logging, CPU/exception/interrupt/memory/HAL/
  device/driver/scheduler/SMP/process/syscall/block code.
- No QEMU/GRUB execution (tooling absent; Epoch 0.1.0 blocked on it).
- No UEFI support claim; no VFS, network stack, GLFS, desktop or userland.
- No CI configuration, remote, release tag or push.
