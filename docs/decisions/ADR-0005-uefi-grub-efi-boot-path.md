# ADR-0005: UEFI + GNU GRUB 2 EFI Boot Path (supersedes ADR-0003 boot path)

- **Status:** Accepted (Fusion 1.0.0)
- **Date:** 2026-12-23
- **Branch:** `aurora` (permanent development branch)
- **Supersedes:** ADR-0003 (boot protocol: BIOS-first i386 protected-mode entry path). ADR-0003 remains in the repository as historical context; this record documents why it no longer governs Fusion 1.0.0.

## Context

The Master Development & Release Directive mandates **UEFI firmware + GNU GRUB 2 EFI + a bootable ISO on QEMU with OVMF/edk2** for Fusion 1.0.0 boot validation, and explicitly forbids QEMU `-kernel` as a substitute. ADR-0003 selected a "BIOS/legacy first" path and deferred the UEFI amd64 path; its firmware matrix and the repository's BIOS-only harness (`grub-mkrescue` + SeaBIOS `-cdrom`) conflict with the directive.

The directive's real-GRUB-protocol contract requires: the bootloader must be the actual GRUB 2 EFI binary; the firmware path is OVMF/edk2; the validation target is a bootable ISO; QEMU is the first validation machine (never physical hardware validation). This ADR documents the actual contract and the remaining deliberately-unsupported native-EFI path, so ADR-0003 is reconciled explicitly rather than silently ignored.

## Decision

1. **Firmware path (Fusion 1.0.0 and the accepted Fusion series):** OVMF/edk2 x86_64 UEFI in QEMU (`-drive if=pflash,format=raw,readonly=on,file=<edk2-x86_64-code.fd>` plus a per-run writable copy of `edk2-i386-vars.fd`), machine `q35`, CPU `qemu64`, TCG acceleration, El Torito EFI boot ISO (`-cdrom <iso> -boot d`).

2. **Bootloader:** GNU GRUB 2 EFI, external dependency kept out of the source tree. Project-local pinned tooling under `build/boottools/`:
   - Ubuntu `grub-efi-amd64-bin_2.12-1ubuntu7_amd64.deb`, extracted into `build/boottools/grub/`: monolithic `grubx64.efi` (built-in prefix `/EFI/ubuntu`) plus the `x86_64-efi` module set (`multiboot2`, `relocator`, `boot`, `elf`, `linux`, `mmap`, `net`, `video`, `acpi`) and dependency lists.
   - MSYS2 `xorriso` 1.5.8.pl02 plus runtime DLLs, extracted into `build/boottools/xorriso/`.
   - Provenance: versions, official URLs, SHA-256 hashes and licenses are recorded in `UPSTREAM_SOURCES.md`. No third-party binary is committed; archives are downloaded/verified into git-ignored `build/toolcache` and extracted to git-ignored `build/boottools`. No global install, PATH change, admin rights or machine config change.

3. **ESP image:** Deterministic FAT16 ESP image (8 MiB, sectors-per-cluster 2, fixed timestamps) produced by the tracked Rust host tool `tools/glacier-mkesp` (unit tested). Contents: `/EFI/BOOT/BOOTX64.EFI`, `/EFI/ubuntu/grubx64.efi`, `/EFI/ubuntu/grub.cfg`, `/EFI/ubuntu/x86_64-efi/*.mod`, dependency lists (`command.lst`/`moddep.lst`/`fs.lst`/`partmap.lst`), and `/boot/glacier-kernel.elf`. ISO built via project-local `xorriso -as mkisofs -R -J -V GLACIER --efi-boot boot/efi.img`; the ISO root also carries the ESP tree so GRUB's FAT/ISO drivers can resolve `/EFI/ubuntu` and `/boot/glacier-kernel.elf`.

4. **GRUB config:** `boot/grub/grub.cfg` installed as `/EFI/ubuntu/grub.cfg` inside the ESP, ASCII-only, timeout 0:

```text
set timeout=0
set default=0
insmod multiboot2

menuentry "Glacier Kernel 1.0.0 (UEFI + GRUB 2 EFI)" {
    multiboot2 /boot/glacier-kernel.elf
    boot
}
```

Boot modes append the fault parameter to the `multiboot2` line: `multiboot2 /boot/glacier-kernel.elf glacier.selftest=exception` or `glacier.selftest=panic`.

5. **Handoff state (honest contract):** GRUB 2 EFI loads the ELF64 kernel via `multiboot2` and hands off in **Multiboot2 i386 protected-mode state** (architecture `0`, section 3.3): 32-bit protected mode, paging disabled, `EAX = 0x36D76289`, `EBX` = physical address of the boot information structure, interrupts disabled, ESP undefined, GDTR possibly invalid. The kernel's existing 32-bit entry `_start32` validates magic/boot-info, clears `.bss`, sets its own stack, builds a temporary 4 GiB identity map (2 MiB pages), enables PAE/LME/PG and far-jumps to 64-bit `entry64`, which calls `glacier_kernel_main`. The kernel never relies on values observed in one QEMU version.

6. **UEFI amd64 native path (explicitly deferred):** The Multiboot2 tags 7 (EFI boot services) + 9 (EFI amd64 entry address) path is **not implemented and not supported** in Fusion 1.0.0. It requires its own ADR, Boot Services termination handling (tag 18), boot-info below 4 GiB and tag parsing; adopting it prematurely would overclaim support. It remains a future, separately-validated option.

7. **Acceptance evidence:** real QEMU/OVMF boot logs (serial COM1 + debugcon port `0xE9`) validated by `tools/glacier-bootcheck`, with exact command, QEMU/OVMF versions, ELF/ISO/ESP SHA-256 hashes, `run.json` and bootcheck markers recorded in `docs/releases/FUSION_1.0.0.md`. QEMU results never count as physical-hardware validation.

## Alternatives considered

1. **Keep ADR-0003 BIOS-first path (rejected):** conflicts with the directive's UEFI+GRUB EFI mandate; the harness/docs would remain unvalidated against real firmware; GRUB/xorriso ISO tooling absent on host.

2. **Native EFI amd64 handoff first (tags 7 + 9):** no 32-bit trampoline, starts in long mode, but requires Boot Services termination and all firmware data copying; more moving parts for the first boot; rejected for Fusion 1.0.0; explicitly deferred by item 6.

3. **Own bootloader / legacy GBoot / direct `-kernel`:** rejected by project direction (GRUB 2 is official; no legacy code reused; `-kernel` cannot load the Multiboot2 ELF and is forbidden as a substitute by the directive).

## Consequences

### Positive

- Satisfies the directive's real UEFI + GRUB 2 EFI contract for Fusion 1.0.0.
- Project-local, pinned, SHA-256-verified boot tooling: no global installs, no admin rights, reproducible offline after first fetch.
- Existing Multiboot2 arch-0 kernel image, 32->64 trampoline and `glacier-boot` parser are reused with no new unsafe surface.
- Normal boot plus controlled fault-injection boots (exception/panic) are all validated in QEMU/OVMF with real serial/debugcon logs.

### Negative / risks

- The boot image still enters in i386 protected mode and performs an in-kernel long-mode transition under UEFI firmware; this is honest but different from a "native UEFI amd64" path.
- Monolithic GRUB EFI uses hard-coded prefix `/EFI/ubuntu`; the ESP/ISO layout must keep `/EFI/ubuntu/grub.cfg` and `/boot/glacier-kernel.elf` at fixed paths.
- Physical hardware UEFI boot is not validated; QEMU/OVMF is the first validation machine only.
- License `GPL-3.0-only` confirmation remains pending from the maintainer (not a code blocker, a release blocker for Glacier Kernel 1.0.0).

## References

- Multiboot2 Specification 2.0 (GNU GRUB), sections 3.1, 3.3, 3.4, 3.5, 3.6: <https://www.gnu.org/software/grub/manual/multiboot2/multiboot.html>
- GRUB Manual: <https://www.gnu.org/software/grub/manual/grub/grub.html>
- `docs/decisions/ADR-0003-boot-protocol.md` (superseded in part by this record)
- `docs/architecture/BOOT_HANDOFF_CONTRACT.md` (updated)
- `docs/boot/GRUB_MULTIBOOT2.md` (updated)
- `UPSTREAM_SOURCES.md` (pinned boot-tool provenance)
- `docs/releases/FUSION_1.0.0.md` (QEMU/OVMF boot evidence)
- `scripts/glacier.ps1` (`iso`/`qemu` UEFI harness), `tools/glacier-mkesp`, `boot/grub/grub.cfg`
