# GRUB 2 Boot Strategy and Firmware Matrix

- **Status:** PARTIAL for Fusion 1.0.0 — the kernel ELF with a validated
  Multiboot2 header exists and passes host-side image checks; GRUB
  configuration/ISO and QEMU boot remain **BLOCKED** because `grub-mkrescue`,
  `grub-file`, `xorriso` and `qemu-system-x86_64` are not installed.
- **Releases:** 0.0.0 (strategy) / Fusion 1.0.0 (kernel image; boot tooling
  pending)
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
- **Current host status:** `grub-mkrescue`, `grub-file`, `xorriso` and
  `qemu-system-x86_64` are **not installed** (see `REWRITE_AUDIT.md` §5 and
  `docs/releases/FUSION_1.0.0.md` §5). Fusion 1.0.0 boot validation is
  **BLOCKED** on this tooling; no GRUB or QEMU command has been executed so
  far. The host-side `build`/`verify` pipeline validates the kernel ELF and its
  Multiboot2 header with `readelf` and `glacier-imagecheck` only.

## 2. Firmware matrix (honest status)

| Firmware path | Bootloader path | Status | Evidence |
|---|---|---|---|
| BIOS legacy (QEMU) | GRUB 2 + Multiboot2 i386 protected mode + kernel trampoline | **Implemented, built, host-validated; NOT TESTED at runtime** (QEMU/GRUB missing) | `FUSION_1.0.0.md` §4; serial log NOT RUN |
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

## 3. Planned GRUB configuration (Fusion 1.0.0, not yet created)

No `grub.cfg` exists yet because the ISO/boot tooling is unavailable and the
runtime path has not been validated. Intended content under `boot/grub/` when
implemented:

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

## 4. Planned test ISO layout and commands (blocked on tooling)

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
  is a serial/debugcon log showing the Fusion 1.0.0 markers
  (`GLACIER_BOOT_MAGIC_OK`, `GLACIER_BOOTINFO_OK`, `GLACIER_CPU_OK`,
  `GLACIER_GDT_OK`, `GLACIER_IDT_OK`, `GLACIER_PIC_OK`,
  `GLACIER_PIT_CONFIGURED`, `GLACIER_BOOT_OK`, `GLACIER_IDLE_BEGIN`,
  `GLACIER_PIT_OK`, `GLACIER_HEARTBEAT`), not merely a running QEMU process.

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
  no UND symbols; `readelf -rW` reports no relocations) — **PASS (host)**.

Host-side checks pass for the Fusion 1.0.0 image; runtime boot checks remain
**NOT RUN / BLOCKED** (see `docs/releases/FUSION_1.0.0.md`).

## 6. QEMU profiles (planned; none executed yet)

| Profile | Machine | CPU | vCPUs | RAM | Firmware | Boot | Notes |
|---|---|---|---|---|---|---|---|
| `qemu-minimal` | q35 default (final fixed at Fusion 1.0.0 validation) | `qemu64` | 1 | 256 MiB | SeaBIOS (default) | ISO via `-cdrom` | first smoke test |
| `qemu-memory-small` | same | same | 1 | minimal supported (defined in 0.4.0) | BIOS | ISO | memory exhaustion paths |
| `qemu-memory-large` | same | same | 1 | 2 GiB | BIOS | ISO | large map handling |
| `qemu-smp` | same | same | 2+ | 512 MiB | BIOS | ISO | from Epoch 0.7.0 |
| `qemu-uefi` | same | same | 1 | 256 MiB | OVMF | ISO | deferred (unsupported path) |
| `qemu-debug` | same as minimal | same | 1 | 256 MiB | BIOS | ISO | `-s -S` friendly, debug symbols kept |

Each run must record: full command, QEMU version, profile, ELF/ISO SHA-256,
serial log, debugcon log, exit code, timeout value, result classification.

## 7. Logging channel

- Implemented in `core/kernel/src/serial.rs`: polled COM1 (I/O port `0x3F8`,
  115200 8N1, FIFO enabled) with every byte mirrored to QEMU `debugcon`
  (`0xE9`). The transmit wait is bounded so a missing UART cannot hang the
  boot path forever.
- Current log format is line-oriented diagnostic markers (for example
  `GLACIER_CPU_OK`, `GLACIER_BOOT_OK`, `GLACIER_IDLE_BEGIN`) produced by
  `core/kernel/src/main.rs`; IRQ context only increments an atomic tick counter
  and never writes serial.
- A blank graphical window is never evidence of success.
- Future structured `[level] subsystem: message` formatting with CPU id and
  timestamps can be introduced once SMP/timer infrastructure exists; the
  current format is fixed for Fusion 1.0.0 tests.

## 8. Blockers for Fusion 1.0.0 boot validation

1. Install/provide QEMU (`qemu-system-x86_64`), GRUB 2 ISO tooling
   (`grub-mkrescue`, `grub-file`), and `xorriso`; verify with
   `scripts/glacier.ps1 doctor -Boot`. This is **not yet done**; installation
   requires maintainer authorization.
2. Confirm the license policy (`GPL-3.0-only`) and boot-path decision
   (ADR-0003) during maintainer review (still pending).
3. No boot claim will be made until an actual QEMU run produces serial/debugcon
   evidence and is recorded in `docs/releases/FUSION_1.0.0.md`.
