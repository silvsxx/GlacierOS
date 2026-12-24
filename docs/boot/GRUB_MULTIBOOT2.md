# GRUB 2 Boot Strategy and Firmware Matrix

- **Status:** PARTIAL for Fusion 1.0.0 — the kernel ELF passes host-side image
  checks, and the GRUB config, ISO build command, QEMU harness and boot-log
  validator are implemented and host-tested. Real ISO/Boot validation remains
  **BLOCKED** because `grub-mkrescue`, `grub-file` and `xorriso` are not
  installed/on `PATH`. QEMU 11.2.0 is installed at
  `C:\Program Files\qemu\qemu-system-x86_64.exe` but is not on `PATH`.
- **Releases:** 0.0.0 (strategy) / Fusion 1.0.0 (kernel image + boot harness;
  runtime validation blocked)
- **Related:** ADR-0003, `MULTIBOOT2.md`, `BOOT_HANDOFF_CONTRACT.md`,
  `docs/testing/TEST_STRATEGY.md`, `docs/releases/FUSION_1.0.0.md`

## 1. Bootloader decision

- **GRUB 2** is the official bootloader for this generation. No other
  bootloader is implemented or reused; legacy GBoot is neither present in this
  repository nor admitted.
- GRUB is an **external component**: its code is not copied into the Glacier
  repository. When installed for Fusion 1.0.0, record in `UPSTREAM_SOURCES.md`:
  version, package origin (distro/MSYS2/WSL/upstream build), installation
  method, license (GNU GPL-3.0-or-later) and files used (config/ISO tooling
  only).
- **Host status after the 2026-12-23 audit:**
  - **QEMU present but off `PATH`:** `qemu-system-x86_64` and `qemu-img`
    version 11.2.0 exist at `C:\Program Files\qemu\`. `glacier-doctor` reports
    `qemu-system-x86_64` missing because it checks `PATH` only; the harness
    accepts `-QemuPath <path>` or the `GLACIER_QEMU` environment variable.
  - **GRUB/xorriso missing:** `grub-mkrescue`, `grub-file` and `xorriso` are
    not installed and not on `PATH`; `mcopy`/`mformat` (mtools) are absent as
    well. MSYS2's package repository lists `msys/xorriso` 1.5.8.2-1 as
    available (not installed) and `mtools` in mingw/ucrt/clang repositories,
    but has **no GRUB package** in the audited repositories.
  - **WSL unavailable:** Ubuntu 24.04 is registered, but WSL cannot start
    because virtualization is not enabled on this host (`ERROR_INVALID_HANDLE` /
    WSL2 virtualization error). Enabling it requires administrator privileges
    and a reboot; this was not attempted.
  - **No software was installed and no machine-wide configuration (including
    `PATH`) was changed**, because installation/configuration requires explicit
    maintainer authorization.
- **Direct `-kernel` attempt (not boot validation):** running QEMU 11.2.0 with
  `-kernel build/cargo/x86_64-unknown-none/release/glacier-kernel` exited with
  code 1 and the error `Error loading uncompressed kernel without PVH ELF
  Note`. QEMU's x86 `-kernel` loader supports Linux bzImage, Multiboot1 and
  PVH, not the Multiboot2 ELF header used by Glacier Kernel. No serial or
  debugcon output was produced; this attempt is not boot evidence, and the
  GRUB 2 path remains required.
- The host-side `build`/`verify` pipeline validates the kernel ELF and its
  Multiboot2 header with `readelf` and `glacier-imagecheck` only.

## 2. Firmware matrix (honest status)

| Firmware path | Bootloader path | Status | Evidence |
|---|---|---|---|
| BIOS legacy (QEMU) | GRUB 2 + Multiboot2 i386 protected mode + kernel trampoline | **Kernel + config/ISO/QEMU harness implemented and host-validated; NOT TESTED at runtime** (GRUB/xorriso missing; QEMU present off PATH) | `FUSION_1.0.0.md` §4; serial log NOT RUN |
| UEFI x86_64 (OVMF/QEMU) | GRUB 2 + Multiboot2 EFI amd64 path (tag 7 + tag 9) | **Not implemented, not tested** (deferred) | — |
| Physical hardware (BIOS) | GRUB 2 USB/ISO | Not tested (separate campaign after 1.0.0) | — |
| Physical hardware (UEFI) | GRUB 2 | Not tested; UEFI path out of scope until implemented | — |

Rules:

- Never convert "Not tested" into "Supported".
- Only one firmware path is pursued first: **BIOS/legacy GRUB 2 → Multiboot2
  i386 protected mode**, per ADR-0003.
- An "EFI boot services not terminated" tag (type 18) is unexpected on the
  selected path; if present, it is logged and treated as an unsupported path
  condition.

## 3. GRUB configuration (created; not yet executed)

The GRUB config is tracked at `boot/grub/grub.cfg`:

```text
set timeout=0
set default=0

menuentry "Glacier Kernel 1.0.0 (serial console)" {
    multiboot2 /boot/glacier-kernel.elf
    boot
}
```

- The kernel ELF is staged as `/boot/glacier-kernel.elf` in the ISO tree and
  installed as `/boot/grub/grub.cfg`.
- No command-line tokens are used in Fusion 1.0.0; the command line is optional
  and defaults are documented.
- Timeout 0 and the default entry keep automated QEMU runs deterministic; no
  menu interaction is required for the smoke test.
- GRUB's own license and origin are recorded externally (not copied into this
  repo).

## 4. Test ISO layout, build and QEMU harness

Staged layout (all under git-ignored `build/`):

```text
build/iso/root/
  boot/grub/grub.cfg
  boot/glacier-kernel.elf
build/iso/glacier.iso
```

Commands in `scripts/glacier.ps1` (Makefile targets remain absent per
ADR-0004 until boot tooling actually works):

- `scripts/glacier.ps1 iso`:
  1. checks for `grub-mkrescue`, `grub-file` and `xorriso`; if any is missing
     it fails with exit code 1, lists the missing tools and creates no ISO;
  2. runs the host `build` pipeline (release kernel ELF + ELF/Multiboot2
     validation);
  3. stages `boot/grub/grub.cfg` and the kernel ELF under `build/iso/root/`;
  4. runs `grub-file --is-x86-multiboot2 <kernel-elf>` (must pass);
  5. runs `grub-mkrescue -o <iso> <root>` (default output
     `build/iso/glacier.iso`, overridable with `-IsoPath`) and records the ISO
     size/SHA-256.
- `scripts/glacier.ps1 qemu [-Profile qemu-minimal|qemu-debug] [-IsoPath path]`
  `[-QemuPath path] [-TimeoutSeconds seconds]`:
  1. resolves QEMU from `PATH`, `-QemuPath` or `GLACIER_QEMU` and requires an
     existing ISO;
  2. runs QEMU with the selected profile (default `qemu-minimal`, timeout 20 s)
     and captures files under `build/qemu/<profile>/<timestamp>/`;
  3. waits for either two `GLACIER_HEARTBEAT ticks=` lines (evidence that the
     PIT ISR and controlled idle loop are progressing), a fatal marker
     (`GLACIER_BOOT_FAIL`, `GLACIER_PANIC`, `GLACIER_EXCEPTION`,
     `GLACIER_MEMMAP_ERROR`), process exit, or timeout;
  4. stops QEMU only after evidence was collected; a timeout kill before
     evidence is classified `TIMEOUT` (failure), never success;
  5. runs `glacier-bootcheck` on the serial and debugcon logs;
  6. writes `serial.log`, `debugcon.log`, `bootcheck.log` and `run.json`
     (command, QEMU path/version, profile, ELF/ISO SHA-256, timeout, exit code,
     classification, pass flag).

`qemu-minimal` command shape:

```text
qemu-system-x86_64 -machine q35 -cpu qemu64 -smp 1 -m 256M -accel tcg \
    -boot d -cdrom build/iso/glacier.iso -display none -no-reboot \
    -monitor none -serial file:<run>/serial.log \
    -debugcon file:<run>/debugcon.log -global isa-debugcon.iobase=0xE9
```

Result classifications: `PASS`, `TIMEOUT`, `EARLY_EXIT`, `KERNEL_FAILURE`
(fatal marker before evidence), `BOOTCHECK_FAILED`. Only `PASS` is success, and
only when the boot-log validator confirms all required ordered markers, valid
PIT ticks (`>= 10`, `hz=100`), and advancing heartbeats (`>= 100` ticks) in the
serial log and (when captured) the debugcon mirror. A blank window, a running
QEMU process, a timeout, a panic or an early exit is never success.

## 5. Verification artifacts and checks

Before any QEMU run, the build pipeline inspects the kernel ELF (implemented
in `scripts/glacier.ps1 build` / `verify`):

- `readelf -h/-l/-S` — ELF64, x86-64, entry point matches entry section,
  sections/segments within allowed load zones, `.bss` NOBITS handling;
- disassembly (`llvm-objdump -d`, including the 32-bit entry section with
  `--triple=i386-unknown-none-elf`) — confirms the 32-bit entry, trampoline,
  ISR stubs and loaders are assembled for the intended modes; saved under
  `build/reports/` (not committed);
- Multiboot2 header check (`glacier-imagecheck` + `glacier-boot::elf`) —
  presence within first 32768 bytes, 8-byte aligned, magic `0xE85250D6`,
  architecture `0`, checksum zero, end tag;
- `grub-file --is-x86-multiboot2 build/.../glacier-kernel.elf` when available —
  **BLOCKED** (`grub-file` not installed);
- unresolved-symbol and relocation audit of the linked ELF (`readelf -sW` has
  no UND symbols; `readelf -rW` reports no relocations) — **PASS (host)**;
- `glacier-bootcheck` host unit tests — **PASS (host): 10/10 tests**; the CLI
  was also exercised with synthetic logs (valid log exit 0; incomplete log
  exit 1) to verify the executable wrapper. Real kernel logs do not exist yet.

Executed expected-failure check (2026-12-23): `scripts/glacier.ps1 iso` exited
with code 1 and reported `ISO build BLOCKED: missing boot tool(s):
grub-mkrescue, grub-file, xorriso. No ISO was created.`; `scripts/glacier.ps1
qemu` exited with code 1 reporting `test ISO not found` and did not start QEMU.
No ISO, serial log or debugcon log exists. Host-side checks pass for the Fusion
1.0.0 image; runtime boot checks remain **NOT RUN / BLOCKED** (see
`docs/releases/FUSION_1.0.0.md`).

## 6. QEMU profiles

| Profile | State | Machine | CPU | vCPUs | RAM | Firmware | Boot | Notes |
|---|---|---|---|---|---|---|---|---|
| `qemu-minimal` | **Implemented in harness; not yet executed** | `q35` | `qemu64` | 1 | 256 MiB | SeaBIOS (default) | ISO via `-cdrom`, `-boot d` | TCG acceleration; first smoke test |
| `qemu-debug` | **Implemented in harness; not yet executed** | `q35` | `qemu64` | 1 | 256 MiB | SeaBIOS | ISO | Same as minimal plus `-s` GDB stub; does not pass `-S` so the harness can boot and validate logs |
| `qemu-memory-small` | Planned (not implemented) | — | — | 1 | defined in Fusion 2.0.0 | BIOS | ISO | memory exhaustion paths |
| `qemu-memory-large` | Planned (not implemented) | — | — | 1 | 2 GiB | BIOS | ISO | large map handling |
| `qemu-smp` | Planned (Fusion 3.0.0) | — | — | 2+ | 512 MiB | BIOS | ISO | SMP |
| `qemu-uefi` | Planned/deferred | — | — | 1 | 256 MiB | OVMF | ISO | unsupported path |

Each run must record: full command, QEMU version, profile, ELF/ISO SHA-256,
serial log, debugcon log, exit code, timeout value, result classification
(`run.json`).

## 7. Logging channel

- Implemented in `core/kernel/src/serial.rs`: polled COM1 (I/O port `0x3F8`,
  115200 8N1, FIFO enabled) with every byte mirrored to QEMU `debugcon`
  (`0xE9`). The transmit wait is bounded so a missing UART cannot hang the
  boot path forever.
- Current log format is line-oriented diagnostic markers (for example
  `GLACIER_CPU_OK`, `GLACIER_BOOT_OK`, `GLACIER_IDLE_BEGIN`) produced by
  `core/kernel/src/main.rs`; IRQ context only increments an atomic tick counter
  and never writes serial.
- `glacier-bootcheck` validates the banner, all required markers in boot order,
  absence of fatal markers, PIT tick/rate semantics and heartbeat progression.
- A blank graphical window is never evidence of success.
- Future structured `[level] subsystem: message` formatting with CPU id and
  timestamps can be introduced once SMP/timer infrastructure exists; the
  current format is fixed for Fusion 1.0.0 tests.

## 8. Reproducible setup instructions (not executed; requires authorization)

Minimum required tools to unblock Fusion 1.0.0 validation:

- `qemu-system-x86_64` — **already present** (11.2.0 at
  `C:\Program Files\qemu\qemu-system-x86_64.exe`; not on `PATH`);
- `grub-mkrescue`, `grub-file` — **missing**;
- `xorriso` — **missing**;
- optional: `mcopy`/`mformat` (mtools) for GRUB/hybrid ISO tooling.

After installation, all four must be resolvable via `PATH` for
`scripts/glacier.ps1 doctor -Boot` to pass (the harness additionally accepts
`-QemuPath`/`GLACIER_QEMU` for QEMU). The following setup routes were
identified but **not executed** because they install software or modify host
configuration:

1. **Linux environment (e.g. Ubuntu 24.04 WSL or a Linux VM/host):**
   - On this Windows host WSL cannot start until virtualization is enabled
     (administrator privileges + reboot required; not authorized/performed).
   - On an Ubuntu host/WSL:
     `sudo apt-get update && sudo apt-get install -y grub-pc-bin grub-common xorriso mtools qemu-system-x86`
     (verify package names/versions on the chosen distro and record them in
     `UPSTREAM_SOURCES.md`).
   - Build the ISO from the staged tree with
     `grub-file --is-x86-multiboot2 <kernel-elf>` and
     `grub-mkrescue -o build/iso/glacier.iso build/iso/root`, or copy the ISO
     back to Windows and run `scripts/glacier.ps1 qemu -IsoPath <iso>
     -QemuPath "C:\Program Files\qemu\qemu-system-x86_64.exe"`.
2. **Windows-native tooling (MSYS2 + GRUB 2 binaries):**
   - QEMU 11.2.0 is already installed; add `C:\Program Files\qemu` to `PATH`
     or pass `-QemuPath`/set `GLACIER_QEMU`.
   - MSYS2 has `msys/xorriso` 1.5.8.2-1 and `mtools` packages available via
     `pacman -S`; installing them requires authorization.
   - MSYS2's audited repositories do not package GRUB 2. Providing
     `grub-mkrescue`/`grub-file` on Windows requires building GNU GRUB 2 from
     upstream source under a suitable environment or supplying trusted
     distribution binaries, then making them callable from PowerShell and on
     `PATH`. This path was not validated during the audit; record version,
     origin, license and files used in `UPSTREAM_SOURCES.md`.

Verification sequence once tooling is available:

```powershell
scripts/glacier.ps1 doctor -Boot
scripts/glacier.ps1 iso
scripts/glacier.ps1 qemu -QemuPath "C:\Program Files\qemu\qemu-system-x86_64.exe"
```

Expected evidence: exit 0 with `classification: PASS`, `serial.log` and
`debugcon.log` containing the ordered Fusion 1.0.0 markers plus PIT/heartbeat
progression, and `run.json` recording hashes/version/command. Only then may
`docs/releases/FUSION_1.0.0.md`, `TEST_MATRIX.md` and `TRACEABILITY.md` be
updated with QEMU validation evidence; physical hardware remains untested.

## 9. Blockers for Fusion 1.0.0 boot validation

1. Install/provide GRUB 2 ISO tooling (`grub-mkrescue`, `grub-file`) and
   `xorriso` (and optionally mtools); QEMU is present but off `PATH`. This is
   **not yet done**; installation/configuration requires maintainer
   authorization.
2. Confirm the license policy (`GPL-3.0-only`) and boot-path decision
   (ADR-0003) during maintainer review (still pending).
3. No boot claim will be made until an actual QEMU run produces serial/debugcon
   evidence and is recorded in `docs/releases/FUSION_1.0.0.md`.
