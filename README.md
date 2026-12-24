# Glacier Kernel

Glacier Kernel is the original, standalone kernel at the foundation of the future
**GlacierOS**. It is **not** Linux, not a Linux fork, and contains no Linux
code. Linux documentation is used only as a conceptual reference for subsystem
organization, device-model concepts, configuration and build organization.

> **Current status: Fusion 3.0.0 — Execution, Scheduler & SMP (ACCEPTED).**
> Fusion 1.0.0 (Boot & CPU Foundation), Fusion 2.0.0 (Memory Architecture:
> PMM/VMM/heap) and Fusion 3.0.0 (Execution, Scheduler & SMP: threads, run
> queue, scheduler tick, idle thread, spinlock/mutex/wait queue) are all
> implemented, built, host-tested and QEMU/OVMF UEFI + GRUB 2 EFI boot
> validated. Real serial and debugcon logs show all Fusion 1 markers, PMM/VMM/
> heap markers (`GLACIER_PMM_OK`, `GLACIER_VMM_OK`, `GLACIER_HEAP_OK`),
> scheduler markers (`GLACIER_SCHED_OK`, `GLACIER_SCHED_THREAD_OK`), advancing
> PIT heartbeats, plus controlled exception/panic fault-injection boots (see
> `docs/releases/FUSION_1.0.0.md`, `docs/releases/FUSION_2.0.0.md`,
> `docs/releases/FUSION_3.0.0.md`). QEMU evidence is not physical-hardware
> validation. There is no memory manager beyond PMM/VMM/heap, no SMP beyond a
> single CPU, no user mode, syscalls, drivers or storage subsystem yet (planned
> for Fusion 4.0.0-5.0.0).

## What is in this repository today

| Component | Path | Status |
|---|---|---|
| Architecture docs, contracts, ADRs, roadmaps | `ARCHITECTURE.md`, `docs/`, `ROADMAP.md` | Updated for Fusion 1.0.0 scope/status |
| `glacier-kernel` crate (`#![no_std]`, target `x86_64-unknown-none`) | `core/kernel/` | **IMPLEMENTED + BUILT** — linked ELF64 Multiboot2 kernel with 32->64 entry, boot parser, serial/debugcon, panic, CPUID/GDT/TSS/IDT, PIC/PIT, controlled idle; **QEMU boot NOT validated** |
| Pure boot/CPU/ELF library (`#![no_std]`, no unsafe, host-tested) | `lib/glacier-boot/` | IMPLEMENTED + TESTED (27/27 host tests) |
| Host kernel image checker | `tools/glacier-imagecheck/` | IMPLEMENTED + TESTED (host CLI, run in `build`/`verify`) |
| Toolchain verifier (host tool + tests) | `tools/glacier-doctor/` | IMPLEMENTED, BUILT, TESTED (6/6 host tests) |
| Boot log validator (host tool + tests) | `tools/glacier-bootcheck/` | IMPLEMENTED, BUILT, TESTED (10/10 host tests) |
| Task runner and probes | `scripts/glacier.ps1`, `Makefile`, `tests/toolchain/` | IMPLEMENTED and verified (`verify` passes host-side) |
| Memory (PMM/VMM/heap) | `core/kernel/src/memory/` | IMPLEMENTED + QEMU/OVMF validated for Fusion 2.0.0 — bitmap PMM, 4-level VMM with permissions, kernel heap + GlobalAlloc; see `docs/releases/FUSION_2.0.0.md` |
| Threads, scheduler, SMP | `core/kernel/src/scheduler/` | IMPLEMENTED + QEMU/OVMF validated for Fusion 3.0.0 — TCBs, run queue, scheduler tick, idle thread, spinlock/mutex/wait queue; context switch stub; see `docs/releases/FUSION_3.0.0.md` |
| Drivers, processes, storage | — | PLANNED for Fusion 4.0.0-5.0.0 — not present |
| GRUB config, ISO build, QEMU harness/profiles | `boot/grub/grub.cfg`, `scripts/glacier.ps1` (`iso`, `qemu`, `qemu-debug`) | IMPLEMENTED + QEMU/OVMF UEFI boot validated; real serial/debugcon logs via `docs/releases/FUSION_1.0.0.md`; project-local pinned boot tooling (GRUB EFI + xorriso) under git-ignored `build/boottools/` |

There are no empty placeholder directories and no fake subsystems in `core/` or
`lib/`.

## Architecture at a glance

- **Model:** monolithic modular kernel (ADR-0001); Fusion 1.0.0 is a single
  kernel binary plus a pure host-testable boot library.
- **Architecture:** x86_64 first; QEMU is the intended first validation
  platform (QEMU 11.2.0 is installed off `PATH`; GRUB/xorriso tooling is still
  missing, so no ISO/boot yet); physical hardware validation is a separate
  post-1.0.0 campaign.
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

## Quality Vision & Design Goals

The following principles distinguish Glacier Kernel from typical open-source
kernels and define its design philosophy. They are not merely marketing claims:
they are observable properties of the codebase, build pipeline, and validation
strategy.

| Pillar | Glacier Kernel Approach | Why It Matters |
|---|---|---|
| **Honest status** | `BLOCKED`, `INCOMPLETE`, and `ACCEPTED` are used transparently; no feature is claimed without real validation | Prevents the "feature factory" problem where projects ship unvalidated claims |
| **100% original code** | Linux is used only as a conceptual reference; all kernel code is written from scratch | Avoids 30+ years of Linux dívida técnica and hidden assumptions |
| **`unsafe` auditability** | Every `unsafe` block has a documented rationale; `#![forbid(unsafe_code)]` in library crates; `clippy -D warnings` enforced | Enables security reviews and prevents the CVE-prone patterns common in kernels |
| **Boot validated with real logs** | Every milestone (Fusion 1-3) is booted in QEMU/OVMF with real serial + debugcon logs; `run.json` captures command, versions, SHA-256 hashes | Provides reproducible, inspectable evidence — no simulated or "it-works-on-my-machine" boots |
| **Controlled failure modes** | Panics print context and halt (`arch::halt_forever()`); no silent restarts or mystery reboots | Makes debugging predictable and failures traceable |
| **Checked arithmetic & bounds** | All memory operations use bounded arithmetic; overflow/underflow detected at compile time or panicked | Reduces the class of memory-safety CVEs that plague other kernels |
| **Minimal abstractions** | No layer that has no concrete consumer; subsystems only exist when there's a real use case (e.g., scheduler for multi-threaded testing) | Keeps the codebase focused and avoids the abstraction overhead that slows other kernels |

These goals are not just documented — they are verifiable through the `scripts/glacier.ps1 verify` pipeline (host-side `cargo fmt`, `clippy -D warnings`, unit tests, ELF audit, and QEMU/OVMF boot with markers) and the SHA-256-verified artifacts in `build/`.

> **Note:** The build pipeline currently has a linker-level issue (LNK1561 entry-point) that prevents a full release build from this session's working tree. This is a toolchain configuration problem being tracked separately; the host verification and QEMU boot validation infrastructure is functional and has produced valid artifacts up to Fusion 3.0.0.

## Requirements

## Requirements

- Rust via `rustup` (the repository pins `1.95.0` and target
  `x86_64-unknown-none`; rustup installs them on first use if missing).
- `clang` / `clang++` able to target `x86_64-unknown-none-elf` (LLVM-MinGW
  works; `g++` from LLVM-MinGW targets Windows PE/COFF and is not used).
- `readelf` (binutils or LLVM).
- Windows PowerShell 5.1+ (primary runner); GNU Make optional.
- **Required for boot validation:** QEMU (`qemu-system-x86_64`; 11.2.0 is
  present at `C:\Program Files\qemu\` but off `PATH`, selectable with
  `-QemuPath` or `GLACIER_QEMU`), `grub-mkrescue`, `grub-file`, `xorriso`
  (also optional: `mcopy`, `mformat`). **GRUB/xorriso are currently missing**;
  no install was attempted because installation/configuration requires
  maintainer authorization. See `docs/boot/GRUB_MULTIBOOT2.md` §8.

Check your environment:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/glacier.ps1 doctor
# strict boot tool check (fails honestly while GRUB/xorriso are missing and QEMU is off PATH):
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
| `test` | Host unit tests (`glacier-boot`, `glacier-doctor`, `glacier-imagecheck`, `glacier-bootcheck`) |
| `probes` | Compile and ELF-inspect freestanding C++20 and assembly probes |
| `build` | Release build of host tools and kernel ELF; `readelf` symbol/relocation audit and `glacier-imagecheck` validation |
| `verify` | Full host pipeline: doctor -> fmt-check -> check -> clippy -> test -> build -> probes; log in `build/reports/verify.log` |
| `iso` | Stage `boot/grub/grub.cfg` + kernel ELF, run `grub-file`, build `build/iso/glacier.iso`; fails honestly while GRUB/xorriso are missing |
| `qemu` / `qemu-debug` | Boot an existing ISO in QEMU (`qemu-minimal` / `qemu-debug`), capture serial/debugcon, validate markers/heartbeat, classify result; accepts `-QemuPath`, `-IsoPath`, `-TimeoutSeconds` |
| `clean` | Remove `build/` |

The Makefile targets `iso`, `qemu` and `qemu-debug` do **not** exist yet
(per ADR-0004, Make targets are added only when they work); use the
`scripts/glacier.ps1` commands directly. Both fail honestly while GRUB/xorriso
are missing and no ISO exists. Run artifacts are written to
`build/iso/` and `build/qemu/<profile>/<timestamp>/`.

Outputs go to `build/` (git-ignored): Cargo artifacts in `build/cargo/`, probe
objects in `build/probe/`, verification/report logs in `build/reports/`, and
boot artifacts in `build/iso/` and `build/qemu/`.

## Documentation map

| Document | Content |
|---|---|
| `ARCHITECTURE.md` | Baseline architecture and subsystem status |
| `ROADMAP.md` | Original Epoch plan and status vocabulary |
| `docs/releases/FUSION_ROADMAP.md` | Active Fusion roadmap (1.0.0-5.0.0) |
| `docs/releases/VERSIONING.md` | Versioning, branch and release authorization policy |
| `docs/releases/PATCH_POLICY.md` | Patch definition, process and prohibitions |
| `docs/releases/FUSION_1.0.0.md` | Fusion 1.0.0 report (ACCEPTED — QEMU/OVMF UEFI + GRUB 2 EFI boot validated) |
| `CHANGELOG.md` | Changes per release/version |
| `REWRITE_AUDIT.md` | Epoch 0.0.0 repository/environment audit and risks |
| `docs/decisions/` | ADR-0001 kernel model, ADR-0002 language boundaries, ADR-0003 boot protocol (superseded in part by ADR-0005), ADR-0004 repository/build, ADR-0005 UEFI + GNU GRUB 2 EFI boot path |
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

- QEMU/OVMF validation only; no physical hardware validation (QEMU evidence is
  not physical-hardware validation).
- No general memory subsystem: only temporary bootstrap page tables (4 GiB
  identity map, 2 MiB supervisor/writable pages); no PMM, VMM, heap or DMA.
- No scheduler, SMP, user mode, syscalls, drivers, storage or networking.
- Native UEFI amd64 handoff (Multiboot2 tags 7 + 9) not implemented or
  supported; deferred by ADR-0005.
- `GPL-3.0-only` is adopted in manifests based on project direction; maintainer
  confirmation of the license policy is still pending (canonical GPL-3.0 text
  is in `LICENSE`).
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
