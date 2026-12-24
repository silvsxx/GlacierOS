# Glacier Kernel

Glacier Kernel is the original, standalone kernel at the foundation of the future
**GlacierOS**. It is **not** Linux, not a Linux fork, and contains no Linux
code. Linux documentation is used only as a conceptual reference for subsystem
organization, device-model concepts, configuration and build organization.

> **Current status: Epoch 0.0.0 — Foundation & Architecture Reset.**
> The kernel is **not bootable yet** and no kernel subsystem (boot entry, CPU,
> memory, drivers, scheduler, processes) is implemented. Epoch 0.0.0 delivers the
> architecture baseline, decisions, contracts, a minimal Cargo workspace, a
> toolchain verifier and a working check/build/test pipeline. The first boot is
> planned for **Epoch 0.1.0** (GRUB 2 + Multiboot2).

## What is in this repository today

| Component | Path | Status |
|---|---|---|
| Architecture docs, contracts, ADRs, roadmap | `ARCHITECTURE.md`, `docs/`, `ROADMAP.md` | Written for Epoch 0.0.0 |
| `glacier-kernel` crate (`#![no_std]`, target `x86_64-unknown-none`) | `core/kernel/` | SCAFFOLDED — compiles as rlib, not linked, not bootable |
| Toolchain verifier (host tool + tests) | `tools/glacier-doctor/` | IMPLEMENTED, BUILT, TESTED (host) |
| Task runner and probes | `scripts/glacier.ps1`, `Makefile`, `tests/toolchain/` | IMPLEMENTED and verified |
| Boot (GRUB 2/Multiboot2), CPU, memory, drivers, scheduler | — | PLANNED for later Epochs — not present |

There are no empty placeholder directories and no fake subsystems in `core/`.

## Architecture at a glance

- **Model:** monolithic modular kernel (ADR-0001).
- **Architecture:** x86_64 first (Epoch 0.1.0+); QEMU is the first validation
  platform; physical hardware validation is a separate post-1.0.0 campaign.
- **Bootloader:** GNU GRUB 2 (external), **Multiboot2 v2.0**, i386
  protected-mode entry with an in-kernel long-mode trampoline (ADR-0003). UEFI
  amd64 path is deferred and not claimed as supported.
- **Languages (ADR-0002):** Rust `no_std` primary; C++20 freestanding only for
  justified specialized components via an explicit C ABI; x86_64 assembly for
  CPU/ABI operations only.
- **Toolchain:** pinned Rust `1.95.0` (`rust-toolchain.toml`) with
  `x86_64-unknown-none`, edition 2024; `clang++ --target=x86_64-unknown-none-elf`
  for freestanding C++ probes; no third-party crates.

See `ARCHITECTURE.md` and `docs/architecture/` for the full baseline.

## Requirements

- Rust via `rustup` (the repository pins `1.95.0` and target
  `x86_64-unknown-none`; rustup installs them on first use if missing).
- `clang` / `clang++` able to target `x86_64-unknown-none-elf` (LLVM-MinGW
  works; `g++` from LLVM-MinGW targets Windows PE/COFF and is not used).
- `readelf` (binutils or LLVM).
- Windows PowerShell 5.1+ (primary runner); GNU Make optional.
- **Not needed yet** (required from Epoch 0.1.0): QEMU, `grub-mkrescue`,
  `grub-file`, `xorriso`. They are currently **missing on the audit host**.

Check your environment:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/glacier.ps1 doctor
# or: make doctor
```

## Build, check and test

All logic lives in `scripts/glacier.ps1`; `Makefile` targets delegate to it.

| Command (`scripts/glacier.ps1 ...` / `make ...`) | Purpose |
|---|---|
| `doctor` | Verify required tools and `x86_64-unknown-none` target (`-Boot` also demands GRUB/QEMU tools) |
| `fmt` / `fmt-check` | Format / verify formatting |
| `check` | `cargo check` for host tool and kernel crate (`x86_64-unknown-none`) |
| `clippy` | Lint with `-D warnings` |
| `test` | Host unit tests (`glacier-doctor`) |
| `probes` | Compile and ELF-inspect freestanding C++20 and assembly probes |
| `build` | Release build of host tool and `x86_64-unknown-none` kernel crate (rlib only) |
| `verify` | Full pipeline: doctor → fmt-check → check → clippy → test → build → probes; log in `build/reports/verify.log` |
| `clean` | Remove `build/` |

`iso`, `qemu` and `qemu-debug` targets do **not** exist yet — they arrive in
Epoch 0.1.0 once the kernel is bootable and the tooling is available.

Outputs go to `build/` (git-ignored): Cargo artifacts in `build/cargo/`, probe
objects in `build/probe/`, reports in `build/reports/`.

## Documentation map

| Document | Content |
|---|---|
| `ARCHITECTURE.md` | Baseline architecture and subsystem status |
| `ROADMAP.md` | Epochs 0.0.0 → 1.0.0 and status vocabulary |
| `CHANGELOG.md` | Changes per Epoch |
| `REWRITE_AUDIT.md` | Epoch 0.0.0 repository/environment audit and risks |
| `docs/decisions/` | ADR-0001 kernel model, ADR-0002 language boundaries, ADR-0003 boot protocol, ADR-0004 repository/build |
| `docs/architecture/ABI.md` | Rust/C++/assembly C ABI contract |
| `docs/architecture/DRIVER_MODEL.md` | Device/Bus/Driver/Class/Resource model (DESIGNED) |
| `docs/architecture/MEMORY_MODEL.md` | Memory terminology, layers and mapping contract (DESIGNED) |
| `docs/architecture/BUILD_SYSTEM.md` | Toolchain, flags, commands, outputs, GlacierConfig model |
| `docs/architecture/BOOT_HANDOFF_CONTRACT.md` | Multiboot2 entry-state contract (DESIGNED) |
| `docs/boot/GRUB_MULTIBOOT2.md` | GRUB 2 strategy, firmware matrix, planned QEMU profiles |
| `docs/boot/MULTIBOOT2.md` | Protocol details and parser validation requirements |
| `docs/testing/TEST_STRATEGY.md` | Test layers, evidence and status rules |
| `docs/testing/TEST_MATRIX.md` | Test case matrix with current statuses |
| `docs/requirements/TRACEABILITY.md` | Requirement → implementation → test → evidence matrix |
| `docs/releases/EPOCH_0.0.0.md` | Epoch 0.0.0 report |
| `UPSTREAM_SOURCES.md` | Third-party provenance (only GPL-3.0 text so far) |
| `CONTRIBUTING.md`, `SECURITY.md` | Contribution and vulnerability-reporting policy |

## Limitations (Epoch 0.0.0)

- No bootable kernel, no Multiboot2 header/parser, no linker script, no panic
  handler, no serial logging, no CPU/memory/driver/scheduler/process code.
- No QEMU or GRUB validation has been performed; GRUB/QEMU tooling is missing
  on the audit host, blocking Epoch 0.1.0 until installed.
- No CI configuration and no remote repository exist yet.
- `GPL-3.0-only` is adopted in manifests based on project direction; the
  maintainer must confirm the license policy (the canonical GPL-3.0 text is in
  `LICENSE`).
- `GlacierConfig` is documented only; no configurator exists.

## Contributing and security

Read `CONTRIBUTING.md` before contributing and `SECURITY.md` before reporting a
vulnerability. Do not open public issues containing exploit details or secrets.

## License

Glacier Kernel is distributed under `GPL-3.0-only`; the full license text is in
[`LICENSE`](LICENSE). Third-party provenance is tracked in
`UPSTREAM_SOURCES.md`.
