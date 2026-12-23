# Glacier Kernel — Requirements and Traceability Matrix

- **Status:** Active. Requirement IDs follow `GLK-<SUBSYSTEM>-<NUMBER>` and are
  preserved if moved between documents.
- **Rule:** a requirement with no test is marked unverified; a test without a
  requirement must state its justification; references to non-existent files are
  documentation errors; evidence must identify the exact version tested; QEMU
  evidence never counts as physical-hardware validation; build success is never
  behavioral evidence.

## Status key

`PLANNED`, `DESIGNED`, `SCAFFOLDED`, `IMPLEMENTED`, `BUILT`, `TESTED`,
`QEMU-VALIDATED`, `HARDWARE-VALIDATED`, `BLOCKED`, `DEFERRED` (see
`ROADMAP.md`). Where a requirement spans layers, the status notes which layer
is proven (e.g. "TESTED (host)").

## Requirements matrix

| Requirement ID | Requirement | Type | Epoch | Component | Source (implementation) | Test ID | Evidence | Status | Open risk |
|---|---|---|---|---|---|---|---|---|---|
| GLK-BUILD-001 | Rust toolchain and freestanding target are pinned for the workspace | MAINTAINABILITY | 0.0.0 | Build | `rust-toolchain.toml`, `Cargo.toml` | QA-001, QA-002, QA-003 | `docs/releases/EPOCH_0.0.0.md`; `build/reports/verify.log` | BUILT + TESTED (host) | Host default `stable` is broken; pinned 1.95.0 must be available (rustup downloads once) |
| GLK-BUILD-002 | `glacier-kernel` compiles as `#![no_std]` for `x86_64-unknown-none` with no `std`/external crates | PORTABILITY | 0.0.0 | Kernel crate | `core/kernel/Cargo.toml`, `core/kernel/src/lib.rs`, `scripts/glacier.ps1` | QA-002, QA-004 | `docs/releases/EPOCH_0.0.0.md`; `build/cargo/x86_64-unknown-none/release/libglacier_kernel.rlib` | BUILT (rlib; not linked, not bootable) | No linker script/ELF until Epoch 0.1.0 |
| GLK-BUILD-003 | C++20 freestanding compile policy is configured and verified to emit self-contained ELF64 x86-64 objects | MAINTAINABILITY / SAFETY | 0.0.0 | Build | `scripts/glacier.ps1`, `tests/toolchain/cpp_probe.cpp`, `docs/architecture/BUILD_SYSTEM.md` | QA-005 | `docs/releases/EPOCH_0.0.0.md`; `build/probe/cpp_probe.o` | TESTED (toolchain probe) | Host `g++` is PE/COFF; compilers with different behaviour must be re-validated |
| GLK-BUILD-004 | x86_64 Assembly toolchain is configured for bare-metal ELF output | MAINTAINABILITY | 0.0.0 | Build | `scripts/glacier.ps1`, `tests/toolchain/asm_probe.S` | QA-005 | `docs/releases/EPOCH_0.0.0.md`; `build/probe/asm_probe.o` | TESTED (toolchain probe) | No real entry/stub asm exists yet |
| GLK-BUILD-005 | Host tool verifies required tools and freestanding Rust target with explicit missing-tool reporting | OBSERVABILITY | 0.0.0 | Tooling | `tools/glacier-doctor/src/lib.rs`, `tools/glacier-doctor/src/main.rs` | QA-003 | `docs/releases/EPOCH_0.0.0.md`; 6/6 host unit tests | IMPLEMENTED + BUILT + TESTED (host) | Does not validate QEMU runtime behavior; boot tools missing |
| GLK-BUILD-006 | Single-source task runner provides working fmt/check/clippy/test/build/probes/verify/clean tasks; Makefile delegates | MAINTAINABILITY | 0.0.0 | Build | `scripts/glacier.ps1`, `Makefile` | QA-001, QA-002, QA-003, QA-004, QA-005 | `docs/releases/EPOCH_0.0.0.md`; `build/reports/verify.log` | TESTED (host) | Windows PS 5.1 ASCII-only constraint; `iso`/`qemu` targets intentionally absent |
| GLK-BUILD-007 | Build outputs are separated from source and reproducible policy is recorded | MAINTAINABILITY | 0.0.0 | Build | `.cargo/config.toml`, `.gitignore`, `Cargo.lock`, `docs/architecture/BUILD_SYSTEM.md` | QA-009, QA-012 | `docs/releases/EPOCH_0.0.0.md` | IMPLEMENTED; reproducibility comparison NOT RUN | No clean double-build comparison yet; no CI |
| GLK-BUILD-008 | GlacierConfig model documented; no configurator implemented in 0.0.0 | MAINTAINABILITY | 0.0.0 (doc) | Build/config | `docs/architecture/BUILD_SYSTEM.md` §5 | — (no test; doc requirement) | `docs/architecture/BUILD_SYSTEM.md` | DESIGNED | Format undecided; ADR required before implementation |
| GLK-DOC-001 | Required Epoch 0.0.0 documents and ADRs exist with real decisions and limitations | MAINTAINABILITY | 0.0.0 | Documentation | `README.md`, `ARCHITECTURE.md`, `ROADMAP.md`, `CHANGELOG.md`, `CONTRIBUTING.md`, `SECURITY.md`, `UPSTREAM_SOURCES.md`, `REWRITE_AUDIT.md`, `docs/` | QA-014 | `docs/releases/EPOCH_0.0.0.md` §Files Added | IMPLEMENTED (documents written) | Docs may drift from future code; review each Epoch |
| GLK-LIC-001 | Canonical GPL-3.0 license text present; third-party provenance recorded | COMPATIBILITY | 0.0.0 | Legal/provenance | `LICENSE`, `UPSTREAM_SOURCES.md`, package manifests | QA-009 | `UPSTREAM_SOURCES.md` UP-001; `REWRITE_AUDIT.md` §3 | IMPLEMENTED (text added); maintainer confirmation PENDING | `GPL-3.0-only` identifier not explicitly confirmed by maintainer yet |
| GLK-SEC-001 | No secrets committed; host tooling forbids unsafe code; `unsafe` policy documented | SAFETY | 0.0.0 | Security | `tools/glacier-doctor/src/*.rs` (`#![forbid(unsafe_code)]`), `core/kernel/src/lib.rs` (`#![no_std]`, no unsafe), `SECURITY.md`, `docs/architecture/ABI.md` §7 | QA-011 | `docs/releases/EPOCH_0.0.0.md` §Security Notes | IMPLEMENTED + TESTED (host); greenfield no secrets | Future `unsafe` requires the documented audit discipline |
| GLK-ARCH-001 | Kernel model is monolithic modular with documented layer/dependency direction | PORTABILITY | 0.0.0 | Architecture | `ARCHITECTURE.md`, `docs/decisions/ADR-0001-kernel-model.md` | — (doc requirement) | ADR-0001; ARCHITECTURE.md | DESIGNED (accepted ADR) | Doc-only; no runtime code yet to enforce layering |
| GLK-ARCH-002 | Language boundaries and C ABI contract are documented; no shared symbol exists yet | MAINTAINABILITY / SAFETY | 0.0.0 | Architecture/ABI | `docs/decisions/ADR-0002-language-boundaries.md`, `docs/architecture/ABI.md` | QA-003 (tooling side only) | ADR-0002; ABI.md | DESIGNED (accepted ADR) | First shared symbol (Epoch 0.1.0) will need compile-time layout assertions |
| GLK-DEV-001 | Device/Bus/Driver/Class/Resource model, lifecycle, matching and ownership are specified | SAFETY | 0.0.0 (design) / 0.6.0 (impl) | Device model | `docs/architecture/DRIVER_MODEL.md` | DEV-001..DEV-015 (planned) | DRIVER_MODEL.md | DESIGNED | No implementation or tests yet; design may evolve via ADR |
| GLK-MM-001 | Memory terminology, layers, mapping contract and invariants are specified | SAFETY | 0.0.0 (design) / 0.4.0 (impl) | Memory | `docs/architecture/MEMORY_MODEL.md` | MM-001..MM-024 (planned) | MEMORY_MODEL.md | DESIGNED | PMM/heap algorithm choice still open (ADR due in 0.4.0) |
| GLK-BOOT-001 | Boot handoff contract for Multiboot2 i386 protected-mode path is specified, including entry state, validation and rejection behavior | SAFETY / COMPATIBILITY | 0.0.0 (design) / 0.1.0 (impl) | Boot | `docs/decisions/ADR-0003-boot-protocol.md`, `docs/architecture/BOOT_HANDOFF_CONTRACT.md`, `docs/boot/MULTIBOOT2.md`, `docs/boot/GRUB_MULTIBOOT2.md` | BOOT-001..BOOT-020 (planned) | ADR-0003; BOOT_HANDOFF_CONTRACT.md | DESIGNED; implementation BLOCKED on missing GRUB/QEMU tooling | Entry trampoline complexity; BIOS-only first path; UEFI deferred; tooling absent |
| GLK-BOOT-002 | Bootloader choice (GRUB 2, external) and firmware matrix with honest Not tested statuses are recorded | COMPATIBILITY / MAINTAINABILITY | 0.0.0 | Boot | `docs/boot/GRUB_MULTIBOOT2.md`, `docs/decisions/ADR-0003-boot-protocol.md` | — (doc requirement) | GRUB_MULTIBOOT2.md §2 | DESIGNED | GRUB/QEMU origin/version must be recorded when installed |
| GLK-TEST-001 | Test strategy and layered matrix with unexecuted tests marked NOT RUN exist | MAINTAINABILITY | 0.0.0 | Testing | `docs/testing/TEST_STRATEGY.md`, `docs/testing/TEST_MATRIX.md` | QA-001..QA-015 | EPOCH_0.0.0 report §Tests Executed | IMPLEMENTED (docs); QA-001..005,009..011,014 TESTED | QA-006..008,012 blocked/not run; CI absent |
| GLK-REV-001 | Epoch 0.0.0 report records objective, implemented work, build/test results, limitations, artifacts and Git state truthfully | OBSERVABILITY | 0.0.0 | Process | `docs/releases/EPOCH_0.0.0.md`, `REWRITE_AUDIT.md` | — (report itself) | `docs/releases/EPOCH_0.0.0.md` | IMPLEMENTED | Commit hash cross-reference recorded in report |

## Planned requirement groups (not yet specified in detail)

The following groups will get concrete requirement rows in the Epoch that
implements them, each with source, test and evidence: `GLK-CPU-*` (0.2.0),
`GLK-IRQ-*` / `GLK-TIME-*` (0.3.0), `GLK-MM-*` implementation rows (0.4.0),
`GLK-HAL-*` / `GLK-ACPI-*` / `GLK-PCI-*` (0.5.0), `GLK-DEV-*` implementation
rows (0.6.0), `GLK-SCH-*` / `GLK-SMP-*` / `GLK-SYNC-*` (0.7.0), `GLK-PROC-*` /
`GLK-SYS-*` / `GLK-ELF-*` (0.8.0), `GLK-BLK-*` (0.9.0).

They are listed here by name only; they are not requirements until written with
real sources/tests/evidence. No placeholder files are referenced.

## Traceability rules

1. Every requirement row must reference existing source files or explicitly say
   `— (doc requirement)`; a reference to a non-existent file is an error.
2. Requirements with planned tests only are marked `DESIGNED`/`PLANNED` and
   remain unverified.
3. When a test result changes, update `TEST_MATRIX.md` and the Evidence column
   here in the same change; preserve earlier evidence for prior versions.
4. `DOCUMENTED` or `BUILT` is never substituted for `TESTED`/`QEMU-VALIDATED`/
   `HARDWARE-VALIDATED`; QEMU evidence never satisfies hardware validation.
