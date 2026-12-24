# Glacier Kernel

Glacier Kernel is the original, standalone kernel at the foundation of the future
**GlacierOS**. It is **not** Linux, not a Linux fork, and contains no Linux
code. Linux documentation is used only as a conceptual reference for subsystem
organization, device-model concepts, configuration and build organization.

> **Current status: Fusion 1.0.0 — Boot & CPU Foundation (INCOMPLETE).**
> The x86_64 Multiboot2 kernel image is implemented, builds cleanly and passes
> host-side ELF/Multiboot2 validation and unit tests (stages A-I: linker/ELF,
> Multiboot2 header, 32-to-64-bit trampoline, validated boot-info parser,
> serial/debugcon logging, panic, CPUID/GDT/TSS/IDT, exceptions, PIC/PIT and
> controlled idle). **No QEMU/GRUB boot has been executed**: `qemu-system-x86_64`,
> `grub-mkrescue`, `grub-file` and `xorriso` are not installed on the
> development host, so real boot validation is BLOCKED and Fusion 1.0.0 is not
> complete or released. There is no memory manager, heap, DMA, scheduler, SMP,
> user mode, syscall, driver or storage subsystem yet (planned for Fusion
> 2.0.0-5.0.0).

## What is in this repository today

| Component | Path | Status |
|---|---|---|
| Architecture docs, contracts, ADRs, roadmaps | `ARCHITECTURE.md`, `docs/`, `ROADMAP.md` | Updated for Fusion 1.0.0 scope/status |
| `glacier-kernel` crate (`#![no_std]`, target `x86_64-unknown-none`) | `core/kernel/` | **IMPLEMENTED + BUILT** — linked ELF64 Multiboot2 kernel with 32->64 entry, boot parser, serial/debugcon, panic, CPUID/GDT/TSS/IDT, PIC/PIT, controlled idle; **QEMU boot NOT validated** |
| Pure boot/CPU/ELF library (`#![no_std]`, no unsafe, host-tested) | `lib/glacier-boot/` | IMPLEMENTED + TESTED (27/27 host tests) |
| Host kernel image checker | `tools/glacier-imagecheck/` | IMPLEMENTED + TESTED (host CLI, run in `build`/`verify`) |
| Toolchain verifier (host tool + tests) | `tools/glacier-doctor/` | IMPLEMENTED, BUILT, TESTED (6/6 host tests) |
| Task runner and probes | `scripts/glacier.ps1`, `Makefile`, `tests/toolchain/` | IMPLEMENTED and verified (`verify` passes host-side) |
| Memory, scheduler, SMP, drivers, processes, storage | — | PLANNED for Fusion 2.0.0-5.0.0 — not present |
| GRUB config, ISO, QEMU scripts/profiles | — | BLOCKED — boot tooling absent; not created yet |

There are no empty placeholder directories and no fake subsystems in `core/` or
`lib/`.

## Architecture at a glance

- **Model:** monolithic modular kernel (ADR-0001); Fusion 1.0.0 is a single
  kernel binary plus a pure host-testable boot library.
- **Architecture:** x86_64 first; QEMU is the intended first validation
  platform (current host lacks QEMU/GRUB); physical hardware validation is a
  separate post-1.0.0 campaign.
- **Bootloader:** GNU GRUB 2 (external), **Multiboot2 v2.0**, i386
  protected-mode entry with an in-kernel long-mode trampoline (ADR-0003). UEFI
  amd64 path is deferred and not claimed as supported.
- **Languages (ADR-0002):** Rust `no_std` primary; C++20 freestanding only for
  justified specialized components via an explicit C ABI (no C++ component is
  linked into the kernel yet; toolchain probes validate the policy); x86_64
  assembly for CPU/ABI operations.
- **Toolchain:** pinned Rust `1.95.0` (`rust-toolchain.toml`) with
  `x86_64-unknown-none`, edition 2024; `clang++ --target=x86_64-unknown-none-elf`
  for freestanding C++ probes; no third-party crates.

See `ARCHITECTURE.md` and `docs/architecture/` for the full baseline, and
`docs/releases/FUSION_ROADMAP.md` for the Fusion plan.

## Requirements

- Rust via `rustup` (the repository pins `1.95.0` and target
  `x86_64-unknown-none`; rustup installs them on first use if missing).
- `clang` / `clang++` able to target `x86_64-unknown-none-elf` (LLVM-MinGW
  works; `g++` from LLVM-MinGW targets Windows PE/COFF and is not used).
- `readelf` (binutils or LLVM).
- Windows PowerShell 5.1+ (primary runner); GNU Make optional.
- **Required for boot validation, currently missing on the audit host:** QEMU
  (`qemu-system-x86_64`, `qemu-img`), `grub-mkrescue`, `grub-file`, `xorriso`
  (also absent: `mcopy`, `mformat`). They are not installed and no install was
  attempted (installation requires maintainer authorization).

Check your environment:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/glacier.ps1 doctor
# strict boot tool check (fails honestly while GRUB/QEMU are missing):
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/glacier.ps1 doctor -Boot
# or: make doctor
```

## Build, check and test

All logic lives in `scripts/glacier.ps1`; `Makefile` targets delegate to it.

| Command (`scripts/glacier.ps1 ...` / `make ...`) | Purpose |
|---|---|
| `doctor` | Verify required tools and `x86_64-unknown-none` target (`-Boot` also demands GRUB/QEMU tools) |
| `fmt` / `fmt-check` | Format / verify formatting |
| `check` | `cargo check` for boot library, host tools and kernel target |
| `clippy` | Lint with `-D warnings` |
| `test` | Host unit tests (`glacier-boot`, `glacier-doctor`, `glacier-imagecheck`) |
| `probes` | Compile and ELF-inspect freestanding C++20 and assembly probes |
| `build` | Release build of host tools and kernel ELF; `readelf` symbol/relocation audit and `glacier-imagecheck` validation |
| `verify` | Full host pipeline: doctor -> fmt-check -> check -> clippy -> test -> build -> probes; log in `build/reports/verify.log` |
| `clean` | Remove `build/` |

`iso`, `qemu` and `qemu-debug` targets do **not** exist yet — they cannot work
until QEMU/GRUB/xorriso are available and a GRUB config/ISO pipeline is added.

Outputs go to `build/` (git-ignored): Cargo artifacts in `build/cargo/`, probe
objects in `build/probe/`, verification/report logs in `build/reports/`.

## Documentation map

| Document | Content |
|---|---|
| `ARCHITECTURE.md` | Baseline architecture and subsystem status |
| `ROADMAP.md` | Original Epoch plan and status vocabulary |
| `docs/releases/FUSION_ROADMAP.md` | Active Fusion roadmap (1.0.0-5.0.0) |
| `docs/releases/VERSIONING.md` | Versioning, branch and release authorization policy |
| `docs/releases/PATCH_POLICY.md` | Patch definition, process and prohibitions |
| `docs/releases/FUSION_1.0.0.md` | Fusion 1.0.0 report (INCOMPLETE / boot validation BLOCKED) |
| `CHANGELOG.md` | Changes per release/version |
| `REWRITE_AUDIT.md` | Epoch 0.0.0 repository/environment audit and risks |
| `docs/decisions/` | ADR-0001 kernel model, ADR-0002 language boundaries, ADR-0003 boot protocol, ADR-0004 repository/build |
| `docs/architecture/ABI.md` | Rust/C++/assembly C ABI contract |
| `docs/architecture/DRIVER_MODEL.md` | Device/Bus/Driver/Class/Resource model (DESIGNED) |
| `docs/architecture/MEMORY_MODEL.md` | Memory terminology, layers and mapping contract (DESIGNED) |
| `docs/architecture/BUILD_SYSTEM.md` | Toolchain, flags, commands, outputs, GlacierConfig model |
| `docs/architecture/BOOT_HANDOFF_CONTRACT.md` | Multiboot2 entry-state contract and implementation status |
| `docs/boot/GRUB_MULTIBOOT2.md` | GRUB 2 strategy, firmware matrix, QEMU profiles, blockers |
| `docs/boot/MULTIBOOT2.md` | Protocol details, parser validation and implementation status |
| `docs/testing/TEST_STRATEGY.md` | Test layers, evidence and status rules |
| `docs/testing/TEST_MATRIX.md` | Test case matrix with current Fusion statuses |
| `docs/requirements/TRACEABILITY.md` | Requirement -> implementation -> test -> evidence matrix |
| `docs/releases/EPOCH_0.0.0.md` | Epoch 0.0.0 report |
| `UPSTREAM_SOURCES.md` | Third-party provenance (only GPL-3.0 text so far) |
| `CONTRIBUTING.md`, `SECURITY.md` | Contribution and vulnerability-reporting policy |

## Limitations (Fusion 1.0.0)

- **No boot validation:** no GRUB/QEMU run has been performed; serial/debugcon
  markers and idle loop are untested at runtime.
- No general memory subsystem: only temporary bootstrap page tables (4 GiB
  identity map, 2 MiB supervisor/writable pages); no PMM, VMM, heap or DMA.
- No scheduler, SMP, user mode, syscalls, drivers, storage or networking.
- No `grub.cfg`, ISO build script or QEMU test harness exists yet.
- UEFI/OVMF boot path is not implemented; no UEFI claim is made.
- `GPL-3.0-only` is adopted in manifests based on project direction; maintainer
  confirmation of the license policy is still pending (canonical GPL-3.0 text
  is in `LICENSE`).
- ADR-0003 boot path (BIOS/i386 first, UEFI deferred) still awaits maintainer
  confirmation per the Epoch 0.0.0 report.
- `GlacierConfig` is documented only; no configurator exists.
- No reproducibility comparison (two clean builds) has been executed; no CI
  configuration exists.

## Contributing and security

Read `CONTRIBUTING.md` before contributing and `SECURITY.md` before reporting a
vulnerability. Do not open public issues containing exploit details or secrets.
Development stays on `aurora`; see `docs/releases/VERSIONING.md` and
`docs/releases/PATCH_POLICY.md`.

## License

Glacier Kernel is distributed under `GPL-3.0-only`; the full license text is in
[`LICENSE`](LICENSE). Third-party provenance is tracked in
`UPSTREAM_SOURCES.md`.
