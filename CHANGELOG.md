# Changelog

All notable changes to Glacier Kernel are documented here. The format follows
the spirit of Keep a Changelog; versions follow the Fusion roadmap in
`docs/releases/FUSION_ROADMAP.md` (and the historic Epoch plan in `ROADMAP.md`).
This changelog starts fresh at the new-generation `0.0.0`; no prior generation
entries exist.

## [1.0.0] — UNRELEASED (INCOMPLETE; boot validation BLOCKED) — Fusion 1.0.0: Boot & CPU Foundation

> Not released, not tagged. Host-side implementation, build, ELF/Multiboot2
> validation, unit tests, GRUB config/ISO/QEMU harness and boot-log validator
> pass host-side checks; real ISO/QEMU boot validation is blocked because
> `grub-mkrescue`, `grub-file` and `xorriso` are missing. QEMU 11.2.0 exists off
> `PATH` at `C:\Program Files\qemu\`, but direct `-kernel` does not load the
> Multiboot2 ELF. See `docs/releases/FUSION_1.0.0.md`.

### Added

- Real freestanding x86_64 kernel binary `glacier-kernel` (`core/kernel`, target
  `x86_64-unknown-none`) with linker script `core/kernel/linker.ld` loading at
  1 MiB and keeping `.multiboot2` first.
- Multiboot2 header (magic `0xE85250D6`, architecture 0, valid checksum, end
  tag) and 32-bit protected-mode entry `_start32` in `core/kernel/src/asm.rs`.
- 32-to-64-bit trampoline: saves magic/boot-info, clears `.bss`, sets own
  stack, builds temporary 4 GiB identity map with 2 MiB pages, enables
  PAE/CR3/EFER.LME/CR0.PG+PE, far-jumps to 64-bit `entry64`.
- Runtime descriptor loaders, 48 exception/IRQ stubs with vector/error-code
  frame, `isr_stub_table`, bootstrap page tables, 32 KiB boot stack and 8 KiB
  double-fault IST1 stack.
- Early serial module `core/kernel/src/serial.rs`: polled COM1 115200 8N1 with
  bounded transmit spin plus QEMU debugcon (`0xE9`) mirror.
- Kernel entry `core/kernel/src/main.rs`: boot magic/pointer validation and
  bounded Multiboot2 parsing via `glacier-boot`, CPUID policy reporting,
  GDT/TSS/IDT/PIC/PIT setup, memory-map normalization summary, boot markers,
  `GLACIER_PANIC` panic handler, controlled `hlt` idle loop with PIT tick and
  heartbeat markers.
- `core/kernel/src/arch.rs`: CPUID capability collection, runtime GDT + TSS
  with IST1, 48-entry IDT (interrupt gates DPL 0), fatal exception diagnostics
  with CR2 for page faults, legacy 8259 PIC remap (`0x20`/`0x28`, IRQ0 + IRQ2
  unmasked), PIT channel 0 at 100 Hz and atomic tick counter.
- Pure `no_std` boot library `lib/glacier-boot` (`#![forbid(unsafe_code)]`) with
  validated Multiboot2 parser, memory-map normalization summary, CPU policy and
  ELF64/Multiboot2 header validation; 27 host unit tests.
- Host image checker `tools/glacier-imagecheck` validating the linked ELF64
  image, load segments and Multiboot2 header.
- Host boot-log validator `tools/glacier-bootcheck` (10 unit tests) checking
  banner, ordered Fusion 1.0.0 markers, fatal markers, PIT tick/rate and
  advancing heartbeats in serial/debugcon logs.
- Boot configuration and harness: `boot/grub/grub.cfg`; `scripts/glacier.ps1`
  commands `iso` (stages config/ELF, `grub-file --is-x86-multiboot2`,
  `grub-mkrescue`; fails honestly when tools are missing) and `qemu` /
  `qemu-debug` (profiles `qemu-minimal`/`qemu-debug`, timeout/classification,
  serial/debugcon capture, `run.json`). Makefile `iso`/`qemu` targets remain
  absent until boot tooling works.
- Workspace version `1.0.0`; new workspace members `lib/glacier-boot` and
  `tools/glacier-imagecheck`; `.cargo/config.toml` kernel target flags
  (`relocation-model=static`, `panic=abort`, frame pointers, linker script).
- Fusion release documentation: `docs/releases/FUSION_1.0.0.md`,
  `FUSION_ROADMAP.md`, `VERSIONING.md`, `PATCH_POLICY.md`; updated boot, test,
  traceability, build, architecture and provenance docs.
- `scripts/glacier.ps1` verification pipeline now includes the boot library and
  image-checker tests, kernel ELF build, `readelf` section/symbol/relocation
  audit and `glacier-imagecheck`; `glacier-doctor` messages updated for Fusion
  1.0.0.

### Verified (host-side only)

- `scripts/glacier.ps1 verify` passed (2026-12-23): doctor (8 required checks
  pass; 4 boot tools missing from `PATH`), fmt-check, check, clippy
  `-D warnings`, `glacier-boot` 27/27 tests, `glacier-doctor` 6/6 tests,
  `glacier-imagecheck` 0 tests, `glacier-bootcheck` 10/10 tests, release build
  of host tools and kernel ELF, ELF audit (ELF64 EXEC x86_64, entry `0x100018`,
  4 PT_LOAD, no undefined symbols, no relocations), `glacier-imagecheck` OK
  (34,184 bytes, SHA-256
  `947958B801E9F9FD8A5B5E4972781824927BE7B039D84772BFEB50A32ABB6FCE`), and
  C++20/asm toolchain probes.
- Expected-failure checks: `scripts/glacier.ps1 iso` exits 1 with missing
  `grub-mkrescue`/`grub-file`/`xorriso` and creates no ISO; direct QEMU 11.2.0
  `-kernel` exits 1 with `Error loading uncompressed kernel without PVH ELF
  Note` (not boot evidence).
- Disassembly inspection of entry/trampoline/ISR stubs/loaders recorded under
  `build/reports/` (not committed).

### Not included / not verified

- **No GRUB ISO, no `grub-file` validation, no QEMU boot, no serial/debugcon
  runtime log:** GRUB/xorriso missing; QEMU 11.2.0 present off `PATH` but not
  usable for Multiboot2 via `-kernel`; Fusion 1.0.0 is INCOMPLETE and no release
  or tag exists.
- No PMM, VMM, heap, DMA, scheduler, SMP, user mode, syscalls, drivers, storage
  or networking; only temporary bootstrap page tables exist.
- No UEFI path, no CI, no reproducibility comparison.
- License confirmation (`GPL-3.0-only`) and ADR-0003 boot-path confirmation
  remain pending with the maintainer.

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
