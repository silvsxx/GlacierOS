# Fusion 1.0.0 — Boot & CPU Foundation (Report)

**Status: ACCEPTED (complete, QEMU/OVMF UEFI + GRUB 2 EFI boot validated).**
All Fusion 1.0.0 stages A–I are implemented, built, host-tested and validated
by real UEFI + GRUB 2 EFI boot in QEMU with OVMF/edk2 firmware. Real serial and
debugcon boot logs were produced and validated by `tools/glacier-bootcheck`;
controlled fault-injection boots (exception/panic) were also validated.

- **Date:** 2026-12-23
- **Branch:** `aurora` (permanent development branch; no `main`)
- **Base commit:** `036822a` (audit base) — Fusion 1.0.0 completion committed
  on top, push verified
- **Workspace version:** `1.0.0`
- **Decision records:** ADR-0003 (superseded in part by ADR-0005), ADR-0005
  (UEFI + GNU GRUB 2 EFI boot path)
- **Protocol:** GNU GRUB 2 EFI + Multiboot2 2.0 i386 protected-mode handoff
  (architecture 0) with in-kernel 32->64 long-mode trampoline; firmware = OVMF/
  edk2 UEFI in QEMU; native EFI amd64 path (tags 7 + 9) explicitly deferred
  and unsupported
- **Boot validation:** QEMU emulator 11.2.0 + OVMF/edk2; real serial (COM1) and
  debugcon (port 0xE9) logs; QEMU results never count as physical-hardware
  validation

## 1. Objective

Deliver the Fusion 1.0.0 Boot & CPU Foundation as a real x86_64 freestanding
kernel image built from Rust `no_std`, C++20-freestanding-compatible toolchain
policy and x86_64 assembly, with stages A through I from the Fusion plan. This
release does **not** add a memory allocator, heap, DMA, scheduler, SMP, user
mode, syscalls, drivers or storage.

## 2. Stage status

| Stage | Deliverable | Status | Evidence |
|---|---|---|---|
| A | ELF64 linker script and loadable kernel image at 1 MiB | IMPLEMENTED + BUILT + host validated | `core/kernel/linker.ld`; ELF64 EXEC x86_64, entry `0x100018`, 4 PT_LOAD segments |
| B | Multiboot2 header in first 32 KiB, 8-byte aligned, arch 0 | IMPLEMENTED + BUILT + host validated | Header at file offset `0x1000`, length 24, magic `0xE85250D6`, arch 0, checksum valid, end tag; `glacier-imagecheck` OK |
| C | 32-bit protected-mode entry and long-mode trampoline | IMPLEMENTED + BUILT + QEMU validated | `core/kernel/src/asm.rs`; `_start32` validates magic/boot-info, clears `.bss`, own stack, 4 GiB identity map (2 MiB pages), PAE/LME/PG, far-jump to `entry64` |
| D | Validated Multiboot2 boot-info parser + host tests + memory-map normalization | TESTED (host) + QEMU exercised | `lib/glacier-boot` 27/27 tests; real boot info parsed at runtime (`total_size=6200`, `modules=0`, EFI tags reported) |
| E | Early serial (COM1) and QEMU debugcon (`0xE9`) logging | IMPLEMENTED + QEMU validated | `core/kernel/src/serial.rs`; real COM1 + debugcon mirror produced in QEMU |
| F | Minimal panic handler | IMPLEMENTED + QEMU validated (fault-panic boot) | `#[panic_handler]` prints `GLACIER_PANIC` and halts; fault-panic QEMU boot exercised it |
| G | CPUID policy, runtime GDT/TSS, IDT, exceptions | IMPLEMENTED + QEMU validated | `lib/glacier-boot/src/cpu.rs`, `core/kernel/src/arch.rs`/`asm.rs`; real `GLACIER_CPU_OK`, `GLACIER_GDT_OK`, `GLACIER_IDT_OK`; breakpoint self-test returned |
| H | Legacy 8259 PIC remap + PIT channel 0 baseline timer | IMPLEMENTED + QEMU validated | Real `GLACIER_PIC_OK`, `GLACIER_PIT_CONFIGURED`, `GLACIER_PIT_OK ticks=10 hz=100` |
| I | Distinguishable controlled idle driven by `hlt` and PIT ticks | IMPLEMENTED + QEMU validated | Real `GLACIER_IDLE_BEGIN`, advancing `GLACIER_HEARTBEAT ticks=110/210` |

## 3. QEMU/OVMF UEFI boot validation (real evidence)

All runs executed 2026-12-23 with the repository harness
`scripts/glacier.ps1 iso` + `scripts/glacier.ps1 qemu`; boot logs validated
by `tools/glacier-bootcheck` (`cargo test -p glacier-bootcheck`: 16 passed).

**Environment:**
- QEMU: `C:\Program Files\qemu\qemu-system-x86_64.exe`, version 11.2.0
  (`QEMU emulator version 11.2.0 (v11.2.0-12142-g6a538989ad)`)
- OVMF code: `C:\Program Files\qemu\share\edk2-x86_64-code.fd`, SHA-256
  `3C50FF1F61152D1D859C091714B2EB491FCABA53AEFDB6449714DE12CC31DFAE`
- OVMF vars: `C:\Program Files\qemu\share\edk2-i386-vars.fd`, SHA-256
  `5D2AC383371B408398ACCEE7EC27C8C09EA5B74A0DE0CEEA6513388B15BE5D1E`
  (per-run writable copy under the run directory)
- Machine: `q35`, CPU `qemu64`, 1 vCPU, 256 MiB, TCG acceleration
- Boot tooling (project-local, git-ignored `build/boottools/`, SHA-256 verified):
  - Ubuntu `grub-efi-amd64-bin_2.12-1ubuntu7_amd64.deb`, SHA-256
    `07EF0179D3CFA36ADC9F75F7710984AA5693CB587B319B2C7F48FCDA939BE703`
    (`https://archive.ubuntu.com/ubuntu/pool/main/g/grub2-unsigned/...`)
    → monolithic `grubx64.efi` + `x86_64-efi` modules + dependency lists
  - MSYS2 `xorriso` 1.5.8.pl02 + runtime DLLs
    (`https://repo.msys2.org/msys/x86_64/`)
- Kernel ELF SHA-256: `AC01CD35FD3A2B547042A94CBEA2B027BCF4C210C54CBDAB4EF917CE7AAF5BB1`
  (40,672 bytes, release build)

### 3.1 Normal boot (`boot_mode: normal`) — PASS

Run dir: `build/qemu/qemu-minimal/20261223-230434/`
- ISO: `build/iso/glacier.iso`, 14,413,824 bytes, SHA-256
  `CA8A9B3DCB403750AA1030D05D98461F1911CB06E4E4EB2E0EE9BD59B28BB2EB`
- ESP image SHA-256: `95FAF14D2A58E69D9BDDC8B5967675A9A811EE6AC833CF8FFE6BDD3E26E48EB5`
- QEMU `run.json` records full command, versions and hashes.

Real serial log (markers in order):

```
Glacier Kernel 1.0.0 (Fusion 1.0.0, x86_64, Multiboot2)
GLACIER_CPU max_basic_leaf=0xd max_extended_leaf=0x8000000a
GLACIER_CPU_VENDOR AuthenticAMD
GLACIER_CPU_BRAND QEMU Virtual CPU version 2.5+
GLACIER_CPU_FEATURES required=long-mode optional=fpu,tsc,pae,apic,sse,sse2,pge,nx
GLACIER_CPU_OK
GLACIER_GDT_OK code=0x08 data=0x10 tss=0x18 ist1=double-fault
GLACIER_IDT_OK vectors=0..47 double_fault_ist=1
GLACIER_SELFTEST_EXCEPTION_OK vector=3 name=breakpoint error=0x0 rip=0x101468 cs=0x8 rflags=0x200002
GLACIER_SELFTEST_EXCEPTION_RETURNED vector=3
GLACIER_PIC_OK remap=0x20/0x28 mask=0xfa/0xff
GLACIER_PIT_CONFIGURED hz=100 divisor=11931
GLACIER_BOOT_MAGIC_OK magic=0x36d76289 bootinfo=0x00006000 total_size=6200
GLACIER_BOOTLOADER=GRUB 2.12-1ubuntu7
GLACIER_CMDLINE=
GLACIER_BOOTINFO_OK modules=0 framebuffer=true acpi_rsdp_v1=true acpi_rsdp_v2=true efi_sys_i386=false efi_sys_amd64=true efi_mmap=true efi_bs_not_terminated=false unknown_tags_ignored=0
GLACIER_MEMMAP_OK entries=23 zero_length=0 normalized=21 usable_bytes=0xf9cb000 reserved_bytes=0x3107c6000 acpi_bytes=0x12000 total_bytes=0x3203a0000
GLACIER_BOOT_OK
GLACIER_IDLE_BEGIN
GLACIER_PIT_OK ticks=10 hz=100
GLACIER_HEARTBEAT ticks=110
GLACIER_HEARTBEAT ticks=210
```

debugcon mirror present and identical. bootcheck: serial OK
(heartbeats=2, pit_ticks=10, first=110, last=210), debugcon OK,
`BOOT LOG CHECK: PASSED`.

### 3.2 Fault-injection boot: exception (`glacier.selftest=exception`) — PASS

Run dir: `build/qemu/qemu-minimal/20261223-225810/`
- ISO: `build/iso/glacier-fault-exception.iso`, SHA-256
  `5FBDEB6F29805BBC21AB36E753AD57F70F056147B9B0100C9702D646A5360F34`
- All base markers through `GLACIER_BOOT_OK` present, then
  `GLACIER_SELFTEST_FAULT mode=exception` followed by
  `GLACIER_EXCEPTION vector=6 name=invalid-opcode error=0x0 rip=0x... cs=0x8 rflags=0x2 cr2=0x0`.
- No `GLACIER_IDLE_BEGIN`, `GLACIER_PIT_OK` or `GLACIER_HEARTBEAT` after the fault
  (fault boot halted as expected). bootcheck PASSED with `--mode fault-exception`.

### 3.3 Fault-injection boot: panic (`glacier.selftest=panic`) — PASS

Run dir: `build/qemu/qemu-minimal/20261223-225902/`
- ISO: `build/iso/glacier-fault-panic.iso`, SHA-256
  `52ED14F255915CFD4AEEFEBC030D096D4320784D2914ACD91888C6AD2C5C9631`
- All base markers through `GLACIER_BOOT_OK` present, then
  `GLACIER_SELFTEST_FAULT mode=panic` followed by
  `GLACIER_PANIC panicked at core\kernel\src\main.rs:278:13: glacier panic selftest`.
- No idle/timer output after the panic. bootcheck PASSED with `--mode fault-panic`.

## 4. Tests executed

Host environment: Windows, PowerShell 5.1, Rust 1.95.0 pinned
(`rustc 1.95.0 (59807616e 2026-04-14)`, `cargo 1.95.0`), LLVM-MinGW clang
23.1.4, GNU Make 4.4.1, Git 2.55.0.windows.3. QEMU 11.2.0 selected via
`-QemuPath` (off `PATH`); no global install, no PATH change.

| Check | Command | Result |
|---|---|---|
| Toolchain doctor | `scripts/glacier.ps1 doctor` | PASS |
| Format check | `cargo fmt --all -- --check` | PASS |
| Check | `cargo check` (boot lib, host tools, kernel target) | PASS |
| Clippy | `cargo clippy -D warnings` (all targets) | PASS |
| Boot library unit tests | `cargo test -p glacier-boot` | PASS — 27/27 |
| Doctor unit tests | `cargo test -p glacier-doctor` | PASS — 6/6 |
| Image checker | `cargo test -p glacier-imagecheck` | PASS — 0 tests (CLI exercised) |
| Boot log validator tests | `cargo test -p glacier-bootcheck` | PASS — 16/16 |
| mkesp unit tests | `cargo test -p glacier-mkesp` | PASS — 8/8 |
| Kernel release build | `cargo build -p glacier-kernel --target x86_64-unknown-none --release` | PASS, no warnings |
| ELF/symbol/relocation audit | `readelf -h/-SW/-lW/-sW/-rW` in `verify` | PASS — ELF64 EXEC x86_64, no UND symbols, no relocations |
| Image validation | `cargo run -p glacier-imagecheck -- <ELF>` | PASS — `IMAGE CHECK: OK` |
| Toolchain probes | `scripts/glacier.ps1 probes` | PASS — ELF64 self-contained C++20 + asm objects |
| Full host verification | `scripts/glacier.ps1 verify` | **PASSED (host-side)** |
| Boot tool bootstrap | `scripts/glacier.ps1 boottools` | PASS — SHA-256 verified GRUB EFI + xorriso |
| ISO build (normal) | `scripts/glacier.ps1 iso` | PASS — `glacier.iso` built |
| QEMU normal boot | `scripts/glacier.ps1 qemu -QemuPath ... -TimeoutSeconds 30` | **PASS** — `classification: PASS` |
| QEMU fault-exception | `scripts/glacier.ps1 qemu -BootMode fault-exception ...` | **PASS** — expected exception path |
| QEMU fault-panic | `scripts/glacier.ps1 qemu -BootMode fault-panic ...` | **PASS** — expected panic path |

`glacier-imagecheck` result:

```
IMAGE CHECK: OK - 40672 bytes, ELF64 EXEC x86_64
entry=0x0000000000100018
load_segments=4 executable_load_segments=1 writable_segments=2
load_range=0x0000000000100000..0x00000000001170c0
multiboot2_offset=0x1000 multiboot2_length=24 (within first 32768 bytes, 8-byte aligned)
segment_flags: R=4 W=2 X=1
```

## 5. Acceptance criteria

- [x] Stage A–I all implemented, built and host-tested.
- [x] Real UEFI + GRUB 2 EFI boot in QEMU/OVMF with serial/debugcon logs.
- [x] Kernel entry correct (magic/boot-info validated, long-mode trampoline,
  `.bss` cleared, own stack, 4 GiB identity map).
- [x] Serial/debug logs produced; debugcon mirror present.
- [x] Valid CPU init (CPUID policy, GDT/TSS/IDT installed).
- [x] Exception handling: real breakpoint self-test returned through IDT.
- [x] Timer progression: real PIT ticks at 100 Hz, advancing heartbeats.
- [x] Controlled idle: `GLACIER_IDLE_BEGIN` + periodic heartbeats.
- [x] Reproducible boot artifacts: deterministic FAT16 ESP (`tools/glacier-mkesp`,
  fixed timestamps), pinned boot tooling with SHA-256, exact `run.json`.
- [x] Controlled fault-injection paths validated (exception + panic).
- [x] `docs/releases/FUSION_1.0.0.md` written with exact commands, versions,
  hashes, log paths and real vs synthetic distinction (all real QEMU evidence).
- [x] ADR-0005 written reconciling UEFI+GRUB EFI with ADR-0003.
- [x] `docs/boot/GRUB_MULTIBOOT2.md`, `BOOT_HANDOFF_CONTRACT.md`,
  `UPSTREAM_SOURCES.md`, `ARCHITECTURE.md`, `README.md`, `ROADMAP.md`,
  `CHANGELOG.md`, `FUSION_ROADMAP.md`, `TEST_MATRIX.md`, `TRACEABILITY.md`,
  `MASTER_COMPLETION_AUDIT.md` updated.
- [x] Committed on `aurora` and pushed with verification. No tag/release.

Fusion 1.0.0 is **complete and accepted**. QEMU evidence is not physical-hardware
validation; physical hardware remains a separate post-1.0.0 campaign.

## 6. Known limitations (Fusion 1.0.0)

- QEMU/OVMF validation only; no physical hardware validation.
- Native UEFI amd64 handoff (Multiboot2 tags 7 + 9) not implemented or
  supported (deferred by ADR-0005).
- Bootstrap identity map is fixed 4 GiB, supervisor/writable/executable,
  no NX/permission separation; replaced in Fusion 2.0.0.
- No PMM, VMM, heap, DMA, scheduler, SMP, user mode, syscalls, drivers or
  storage; only temporary bootstrap page tables exist.
- `static mut` descriptor tables (GDT/IDT/TSS) initialized through `addr_of_mut!`
  — safe only because boot is single-threaded and initialization precedes
  interrupts; needs encapsulation/review (technical debt recorded in
  `MASTER_COMPLETION_AUDIT.md`).
- `GPL-3.0-only` license confirmation remains pending from the maintainer
  (release blocker for Glacier Kernel 1.0.0, not for Fusion 1.0.0).
- No CI configuration; no reproducible double-build comparison yet.

## 7. Next step

Proceed sequentially to Fusion 2.0.0 (Memory): write the memory ADR/algorithms,
implement PMM/VMM/permissions/guard pages/heap/DMA foundations, add host and
real QEMU memory tests, report, commit/push, gate acceptance before Fusion 3.
