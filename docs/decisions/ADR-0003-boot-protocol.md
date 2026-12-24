# ADR-0003: Boot Protocol — GRUB 2 + Multiboot2 i386 Protected-Mode Path

- **Status:** Accepted (entry path recommendation; maintainer review pending per REWRITE_AUDIT D-02)
- **Date:** 2026-12-23
- **Epoch:** 0.0.0 (decision); implementation begins in Epoch 0.1.0

## Context

GRUB 2 is the official bootloader for this generation. Multiboot2 (specification
version 2.0) defines three distinct x86 handoff states relevant here:

1. **i386 machine state** (section 3.3): 32-bit protected mode, paging disabled,
   A20 enabled, interrupts disabled, `EAX = 0x36d76289`, `EBX` = 32-bit physical
   address of the boot information structure, `GDTR` possibly invalid, `ESP`
   undefined. This is the path GRUB uses for a BIOS/legacy boot of an ELF64
   image whose header declares architecture `0` (i386).
2. **EFI i386 with boot services** (section 3.4): only when the image header
   contains both the EFI boot services tag (type 7) and the EFI i386 entry
   address tag (type 8).
3. **EFI amd64 with boot services** (section 3.5): only when the image header
   contains the EFI boot services tag (type 7) and the EFI amd64 entry address
   tag (type 9); paging enabled with UEFI-map memory identity-mapped, boot
   information below 4 GiB, entry register state per UEFI spec.

The official Multiboot2 spec must be checked directly for each handoff state;
the project must not assume that Multiboot2 always enters in long mode.

The development environment currently has **no** QEMU, GRUB or ISO tooling
installed (see `REWRITE_AUDIT.md`), and the UEFI/OVMF path cannot be validated
here yet.

## Decision

1. **Bootloader:** GNU GRUB 2, external dependency, kept out of the source tree.
   Its version, package origin and license (GPL-3.0-or-later) will be recorded in
   `UPSTREAM_SOURCES.md` when installed for Epoch 0.1.0.
2. **Protocol:** Multiboot2 v2.0 with an ELF64 x86_64 kernel image carrying a
   Multiboot2 header (magic `0xE85250D6`, architecture `0` = i386 protected
   mode) in the first 32768 bytes of the image.
3. **Primary entry path for Epoch 0.1.0: i386 protected-mode handoff (section
   3.3) with an in-kernel 32→64-bit trampoline.**
   - The kernel entry code validates `EAX` magic and `EBX` boot-info pointer
     before using them.
   - It sets up a temporary GDT (the Multiboot2 GDTR may be invalid),
     establishes page tables, enables PAE/long mode as required by x86_64,
     transitions to 64-bit code in a separate section, sets a 16-byte-aligned
     stack, and calls the Rust entry with the boot information physical address.
   - Interrupts stay disabled until a valid IDT exists.
4. **EFI amd64 entry path (section 3.5) is deferred.** It is not implemented
   and not claimed as supported until a separate ADR and a validated OVMF/QEMU
   test exist.
5. **Firmware matrix (honest status):**

   | Firmware path | Bootloader path | Status | Evidence |
   |---|---|---|---|
   | BIOS legacy | GRUB 2 + Multiboot2 i386 path | Not tested (planned Epoch 0.1.0) | — |
   | UEFI x86_64 | GRUB 2 + EFI amd64 Multiboot2 path | Not implemented / Not tested | — |
   | OVMF (QEMU UEFI) | — | Not tested | — |
   | Physical hardware UEFI | — | Not tested | — |

6. **Boot information lifetime:** the memory holding the Multiboot2 boot
   information and its tags is valid only until the kernel reuses it; the kernel
   must parse/validate and copy or normalize what it needs before that point.
7. **First logging channel:** serial (COM1) and/or QEMU `debugcon` (port
   `0xE9`); a black screen is never treated as boot evidence.

## Alternatives considered

1. **EFI amd64 path first** (tag 7 + tag 9).
   - Pros: no 32-bit trampoline; starts in long mode.
   - Cons: requires UEFI/OVMF tooling and understanding of Boot Services
     lifetime; the spec requires handling tag 18 ("boot services not
     terminated") and copying all needed firmware data; the development host
     lacks GRUB/UEFI tooling. More moving parts for the first boot.
   - Deferred.
2. **Both BIOS and UEFI paths in Epoch 0.1.0.**
   - Pros: wider coverage sooner.
   - Cons: doubles validation matrix before any path is verified; violates
     "one small verifiable increment" and the rule not to claim both without
     testing both.
   - Rejected for 0.1.0; UEFI enters via a later ADR/epoch.
3. **Own bootloader or old GBoot.**
   - Rejected by project direction: GRUB 2 is the official bootloader; legacy
     boot code is not reused.
4. **Multiboot2 address/entry address header tags.**
   - Not required for an ELF image; GRUB uses the ELF program headers and entry
     point. If ever added, they must be used by every loader per spec, so they
     are omitted by default.

## Consequences

### Positive

- Uses the well-documented common Multiboot2 path that GRUB 2 supports on
  BIOS/QEMU without firmware services.
- Keeps Epoch 0.1.0 scope small and verifiable with serial logs.
- Makes the CPU-mode transition explicit and testable.
- No claim of UEFI support until actually tested.

### Negative / risks

- Requires a careful, well-documented assembly trampoline (temporary GDT, page
  tables, mode switch, 64-bit far jump, stack setup).
- Early log output depends on serial/debugcon availability; QEMU command lines
  must expose one of them.
- Epoch 0.1.0 is **blocked** until QEMU, GRUB 2 and ISO tools are available on
  the build/test host.
- BIOS-only first path means UEFI-only machines are out of scope for 1.0.0
  until the deferred path is implemented and validated.

## References

- Multiboot2 Specification 2.0 (GNU GRUB):
  <https://www.gnu.org/software/grub/manual/multiboot2/multiboot.html>
  sections 3.1, 3.3, 3.5, 3.6.
- `docs/boot/MULTIBOOT2.md`
- `docs/boot/GRUB_MULTIBOOT2.md`
- `docs/architecture/BOOT_HANDOFF_CONTRACT.md`
