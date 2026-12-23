# GRUB 2 Boot Strategy and Firmware Matrix

- **Status:** DESIGNED for Epoch 0.1.0; no GRUB configuration or ISO exists yet
- **Epoch:** 0.0.0 (strategy) / 0.1.0 (implementation)
- **Related:** ADR-0003, `MULTIBOOT2.md`, `BOOT_HANDOFF_CONTRACT.md`,
  `docs/testing/TEST_STRATEGY.md`

## 1. Bootloader decision

- **GRUB 2** is the official bootloader for this generation. No other
  bootloader is implemented or reused; legacy GBoot is neither present in this
  repository nor admitted.
- GRUB is an **external component**: its code is not copied into the Glacier
  repository. When installed for Epoch 0.1.0, record in `UPSTREAM_SOURCES.md`:
  version, package origin (distro/MSYS2/WSL/upstream build), installation
  method, license (GNU GPL-3.0-or-later) and files used (config/ISO tooling
  only).
- **Current host status:** `grub-mkrescue`, `grub-file`, `xorriso` and
  `qemu-system-x86_64` are **not installed** (see `REWRITE_AUDIT.md` §5). Epoch
  0.1.0 is blocked on this tooling; no GRUB or QEMU command has been executed
  in Epoch 0.0.0.

## 2. Firmware matrix (honest status)

| Firmware path | Bootloader path | Status | Evidence |
|---|---|---|---|
| BIOS legacy (QEMU) | GRUB 2 + Multiboot2 i386 protected mode + kernel trampoline | **Not tested** (planned first, Epoch 0.1.0) | — |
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

## 3. Planned GRUB configuration (Epoch 0.1.0, not yet created)

Illustrative content to be placed under `boot/grub/` when implemented:

```text
set timeout=0
set default=0

menuentry "Glacier Kernel (serial console)" {
    multiboot2 /boot/glacier-kernel.elf
    boot
}
```

- The kernel ELF is installed as `/boot/glacier-kernel.elf` in the ISO tree.
- Debug entry variant may forward extra command-line tokens (e.g.
  `glacier.log=debug`) once the parser exists; the command line is optional at
  boot and defaults must be documented.
- Timeout 0 and default entry keep automated QEMU runs deterministic; any menu
  interaction is not required for the smoke test.
- GRUB's own license and origin are recorded externally (not copied into this
  repo).

## 4. Planned test ISO layout and commands (Epoch 0.1.0)

```text
build/iso/root/
  boot/grub/grub.cfg
  boot/glacier-kernel.elf
```

- `grub-mkrescue -o build/iso/glacier.iso build/iso/root` (requires
  `xorriso`/GRUB modules; exact invocation recorded with the installed
  version).
- QEMU smoke run (planned; version recorded at execution time):

  ```text
  qemu-system-x86_64 -cdrom build/iso/glacier.iso -m 256M -smp 1 \
      -serial file:build/qemu/serial.log \
      -debugcon file:build/qemu/debugcon.log -global isa-debugcon.iobase=0xE9 \
      -display none -no-reboot
  ```

  `-no-reboot` ensures triple faults do not silently loop; a timeout is
  classified as a failure/timeout, never as success. Expected success evidence
  is a serial/debugcon log showing validated boot info and the controlled idle
  marker, not merely a running QEMU process.

## 5. Verification artifacts and checks

Before any QEMU run, the build pipeline must inspect the kernel ELF:

- `readelf -h/-l/-S` — ELF64, x86-64, entry point matches entry section,
  sections/segments within allowed load zones, `.bss` NOBITS handling;
- `objdump -d` — disassembly of the 32-bit entry and 64-bit entry sections to
  confirm they are assembled for the intended modes (no mixed-mode ambiguity);
- Multiboot2 header check — presence within first 32768 bytes, 64-bit aligned,
  magic `0xE85250D6`, architecture `0`, checksum zero, end tag;
- `grub-file --is-x86-multiboot2 build/.../glacier-kernel.elf` when available;
- unresolved-symbol audit of the linked ELF (`readelf -s` UND symbols must be
  explained; no hosted runtime symbols).

All of the above are **planned** for Epoch 0.1.0; only the generic ELF/C++
toolchain probes exist today (see `EPOCH_0.0.0.md`).

## 6. QEMU profiles (planned)

| Profile | Machine | CPU | vCPUs | RAM | Firmware | Boot | Notes |
|---|---|---|---|---|---|---|---|
| `qemu-minimal` | q35 default (final fixed at 0.1.0) | `qemu64` | 1 | 256 MiB | SeaBIOS (default) | ISO via `-cdrom` | first smoke test |
| `qemu-memory-small` | same | same | 1 | minimal supported (defined in 0.4.0) | BIOS | ISO | memory exhaustion paths |
| `qemu-memory-large` | same | same | 1 | 2 GiB | BIOS | ISO | large map handling |
| `qemu-smp` | same | same | 2+ | 512 MiB | BIOS | ISO | from Epoch 0.7.0 |
| `qemu-uefi` | same | same | 1 | 256 MiB | OVMF | ISO | deferred (unsupported path) |
| `qemu-debug` | same as minimal | same | 1 | 256 MiB | BIOS | ISO | `-s -S` friendly, debug symbols kept |

Each run must record: full command, QEMU version, profile, ELF/ISO SHA-256,
serial log, debugcon log, exit code, timeout value, result classification.

## 7. Logging channel

- Primary early log: serial COM1 (I/O port `0x3F8`) and/or QEMU `debugcon`
  (`0xE9`). The Epoch 0.1.0 implementation will choose one primary and may
  mirror to the other; exact format is defined in the early log module.
- A blank graphical window is never evidence of success.
- Log format target: `[level] subsystem: message` with optional CPU id once
  SMP exists; timestamps only when a timer source exists (Epoch 0.3.0).

## 8. Blockers for Epoch 0.1.0

1. Install/provide QEMU (`qemu-system-x86_64`), GRUB 2 ISO tooling
   (`grub-mkrescue`, `grub-file`), and `xorriso`; verify with
   `scripts/glacier.ps1 doctor -Boot`.
2. Confirm the license policy (`GPL-3.0-only`) and boot-path decision
   (ADR-0003) during maintainer review.
3. No boot claim will be made until an actual QEMU run produces serial/debugcon
   evidence.
