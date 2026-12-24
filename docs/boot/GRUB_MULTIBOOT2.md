# GRUB 2 Boot Strategy and Firmware Matrix

- **Status:** IMPLEMENTED and QEMU/OVMF UEFI-VALIDATED for Fusion 1.0.0.
  Real UEFI boot validation has been executed and recorded in
  `docs/releases/FUSION_1.0.0.md` (serial/debugcon logs, `run.json`,
  ELF/ISO/ESP SHA-256 hashes, exact QEMU/OVMF versions and commands).
- **Releases:** Fusion 1.0.0 (kernel image + boot harness + QEMU/OVMF UEFI
  boot validation).
- **Related:** ADR-0003 (superseded in part by ADR-0005), `MULTIBOOT2.md`,
  `BOOT_HANDOFF_CONTRACT.md`, `docs/testing/TEST_MATRIX.md`,
  `docs/releases/FUSION_1.0.0.md`, `UPSTREAM_SOURCES.md`.

## 1. Bootloader decision

- **GRUB 2** is the official bootloader for this generation. No other
  bootloader is implemented or reused; legacy GBoot is neither present in this
  repository nor admitted.
- GRUB is an **external component**: its code is not copied into the Glacier
  repository. Provenance (version, package origin, license, files used) is
  recorded in `UPSTREAM_SOURCES.md`.

## 2. Firmware path selected by the directive

| Firmware path | Bootloader path | Status | Evidence |
|---|---|---|---|
| UEFI x86_64 (QEMU/OVMF/edk2) | GNU GRUB 2 EFI + Multiboot2 /boot/glacier-kernel.elf | **IMPLEMENTED + QEMU-VALIDATED** (Fusion 1.0.0) | `docs/releases/FUSION_1.0.0.md`; `build/qemu/qemu-minimal/<timestamp>/run.json`, `serial.log`, `debugcon.log` |
| Physical hardware UEFI | GRUB 2 EFI | Not tested; UEFI amd64 native path deferred by ADR-0005 | Not applicable |
| BIOS legacy | GRUB 2 + Multiboot2 i386 | Not pursued for Fusion 1.0.0 (ADR-0003 superseded by ADR-0005) | Not applicable |

The directive mandates UEFI + GNU GRUB 2 EFI + bootable ISO on QEMU with
OVMF/edk2; QEMU `-kernel` is forbidden as a substitute. The harness uses OVMF
pflash drives:

```
qemu-system-x86_64 -machine q35 -cpu qemu64 -smp 1 -m 256M -accel tcg \
    -drive if=pflash,format=raw,readonly=on,file=<edk2-x86_64-code.fd> \
    -drive if=pflash,format=raw,file=<writable edk2-i386-vars.fd copy> \
    -boot d -cdrom <glacier.iso> -display none -no-reboot -monitor none \
    -serial file:<run>/serial.log \
    -debugcon file:<run>/debugcon.log -global isa-debugcon.iobase=0xE9
```

QEMU is selected via `-QemuPath`, `GLACIER_QEMU` or PATH (no hidden Program
Files fallback). OVMF code/vars default to `share\` under the selected QEMU
directory and are overridable via `-OvmfCode/-OvmfVars` or
`GLACIER_OVMF_CODE/VARS`.

Rules:

- Never convert "Not tested" into "Supported".
- UEFI amd64 native handoff (Multiboot2 tags 7 + 9) is explicitly deferred by
  ADR-0005; not implemented and not supported in Fusion 1.0.0.
- An "EFI boot services not terminated" tag (type 18) is unexpected on the
  selected path; if present, it is logged and treated as an unsupported path
  condition.

## 3. ESP / ISO layout

The deterministic FAT16 ESP image (8 MiB, `spc=2`, fixed timestamps) is built
by the tracked Rust host tool `tools/glacier-mkesp` and contains:

```text
EFI/BOOT/BOOTX64.EFI          (GRUB monolithic EFI, fallback boot path)
EFI/ubuntu/grubx64.efi        (GRUB monolithic EFI, built-in prefix /EFI/ubuntu)
EFI/ubuntu/grub.cfg           (GRUB config, installed from boot/grub/grub.cfg)
EFI/ubuntu/x86_64-efi/*.mod   (multiboot2 relocator boot elf linux mmap net video acpi)
EFI/ubuntu/command.lst
EFI/ubuntu/moddep.lst
EFI/ubuntu/fs.lst
EFI/ubuntu/partmap.lst
boot/efi.img                  (the ESP image itself, for El Torito)
boot/glacier-kernel.elf       (the Multiboot2 kernel ELF)
```

The ISO is built with project-local `xorriso`:

```text
xorriso -as mkisofs -R -J -V GLACIER --efi-boot boot/efi.img
```

The ISO root also carries the ESP tree (`EFI/` + `boot/`) so GRUB's FAT/ISO
drivers resolve `/EFI/ubuntu/grub.cfg` and `/boot/glacier-kernel.elf` from the
CD filesystem. `glacier-mkesp` writes fixed timestamps for reproducibility.

## 4. GRUB configuration

Tracked at `boot/grub/grub.cfg`, installed as `/EFI/ubuntu/grub.cfg` inside the
ESP:

```text
set timeout=0
set default=0
insmod multiboot2

menuentry "Glacier Kernel 1.0.0 (UEFI + GRUB 2 EFI)" {
    multiboot2 /boot/glacier-kernel.elf
    boot
}
```

- Timeout 0 and default entry keep automated QEMU runs deterministic.
- Fault boot modes append `glacier.selftest=exception` or
  `glacier.selftest=panic` to the `multiboot2` line (handled by
  `scripts/glacier.ps1 iso/qemu -BootMode ...`); normal boots pass no
  parameter.
- GRUB's own license and origin are recorded externally (not copied into this
  repo): see `UPSTREAM_SOURCES.md`.

## 5. ISO build and QEMU harness

Commands in `scripts/glacier.ps1`:

- `scripts/glacier.ps1 boottools` — download and SHA-256-verify pinned boot
  tooling (Ubuntu GRUB EFI `.deb`, MSYS2 xorriso + runtime DLLs) into
  git-ignored `build/toolcache`, extract into `build/boottools`.
- `scripts/glacier.ps1 iso [-BootMode normal|fault-exception|fault-panic]` —
  host build (`verify`), stage ESP+ISO tree, build GRUB config per boot mode,
  produce `build/iso/glacier.iso` (or `-BootMode` variant) and record
  ELF/ESP/ISO SHA-256.
- `scripts/glacier.ps1 qemu [-Profile qemu-minimal|qemu-debug] [-BootMode ...]
  [-QemuPath path] [-OvmfCode path] [-OvmfVars path] [-TimeoutSeconds n]` —
  boot the ISO in QEMU/OVMF UEFI, capture serial+debugcon, validate with
  `glacier-bootcheck`, write `run.json` (command, versions, hashes,
  classification) under `build/qemu/<profile>/<timestamp>/`.
- Classifications: `PASS`, `TIMEOUT`, `EARLY_EXIT`, `KERNEL_FAILURE`,
  `BOOTCHECK_FAILED`. Only `PASS` is success; normal boot requires the ordered
  markers plus advancing PIT heartbeats; fault boots require the expected fatal
  exception/panic path and never idle output.

`qemu-minimal`: q35, `qemu64`, 1 vCPU, 256 MiB, TCG, serial+debugcon files.
`qemu-debug`: same plus `-s` GDB stub (no `-S`).

## 6. Logging channel

Implemented in `core/kernel/src/serial.rs`: polled COM1 (I/O port `0x3F8`,
115200 8N1, FIFO enabled) with every byte mirrored to QEMU `debugcon`
(`0xE9`). The transmit wait is bounded so a missing UART cannot hang the boot
path forever.

Log format is line-oriented diagnostic markers (for example
`GLACIER_CPU_OK`, `GLACIER_BOOT_OK`, `GLACIER_IDLE_BEGIN`) produced by
`core/kernel/src/main.rs`; IRQ context only increments an atomic tick counter
and never writes serial. `glacier-bootcheck` validates the banner, all
required markers in boot order, absence of fatal markers, PIT tick/rate
semantics and heartbeat progression.

A blank graphical window is never evidence of success.

## 7. Reproducible setup (project-local, no global install)

All boot tooling is fetched/extracted into git-ignored `build/toolcache` and
`build/boottools` by `scripts/glacier.ps1 boottools` with SHA-256 verification:

- `grub-efi-amd64-bin_2.12-1ubuntu7_amd64.deb` from
  `https://archive.ubuntu.com/ubuntu/pool/main/g/grub2-unsigned/` (SHA-256
  `07EF0179...`, pinned in `scripts/glacier.ps1`).
- MSYS2 `xorriso` 1.5.8.2-1 + runtime DLLs from
  `https://repo.msys2.org/msys/x86_64/` (hashes pinned in `scripts/glacier.ps1`).
- QEMU 11.2.0 selected explicitly via `-QemuPath`/`GLACIER_QEMU` (already on
  the development host at `C:\Program Files\qemu\qemu-system-x86_64.exe`); OVMF
  firmware from the same `share\` directory.

No software is installed globally, no PATH or machine config is changed, and no
admin rights are required.

Verification sequence:

```powershell
scripts/glacier.ps1 boottools
scripts/glacier.ps1 verify
scripts/glacier.ps1 iso
scripts/glacier.ps1 qemu -QemuPath "C:\Program Files\qemu\qemu-system-x86_64.exe"
```

Expected evidence: exit 0 with `classification: PASS`, `serial.log` and
`debugcon.log` containing the ordered Fusion 1.0.0 markers plus PIT/heartbeat
progression, and `run.json` recording hashes/version/command. Physical hardware
remains untested.

## 8. Boot validation status (recorded)

QEMU/OVMF UEFI boot validation for Fusion 1.0.0 was executed on 2026-12-23:

- `scripts/glacier.ps1 verify` (host pipeline): PASSED.
- Normal boot: `classification: PASS`, serial/debugcon markers through
  `GLACIER_BOOT_OK`, `GLACIER_IDLE_BEGIN`, `GLACIER_PIT_OK ticks=10 hz=100`,
  advancing `GLACIER_HEARTBEAT ticks=110/210`.
- Fault-exception boot (`glacier.selftest=exception`): `classification: PASS`,
  expected `GLACIER_EXCEPTION vector=6 name=invalid-opcode` path, no idle.
- Fault-panic boot (`glacier.selftest=panic`): `classification: PASS`,
  expected `GLACIER_PANIC` path, no idle.

See `docs/releases/FUSION_1.0.0.md` for exact run directories, hashes and
`run.json` paths. QEMU evidence never counts as physical-hardware validation.
