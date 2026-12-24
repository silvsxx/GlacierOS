# Multiboot2 Protocol Notes and Parser Requirements

- **Status:** IMPLEMENTED + TESTED (host) for Fusion 1.0.0
  (`lib/glacier-boot`, `tools/glacier-imagecheck`, `core/kernel`); real
  GRUB/QEMU boot validation is BLOCKED because GRUB/xorriso are missing and
  QEMU is present only off `PATH` (a direct `-kernel` launch rejects the
  Multiboot2 ELF).
- **Specification:** Multiboot2 Specification version 2.0, GNU GRUB —
  <https://www.gnu.org/software/grub/manual/multiboot2/multiboot.html>
- **Related:** ADR-0003, `BOOT_HANDOFF_CONTRACT.md`, `GRUB_MULTIBOOT2.md`,
  `docs/releases/FUSION_1.0.0.md`
- **Releases:** Fusion 1.0.0 implements the header, validated parser and
  memory-map normalization summary; full allocation/reservation tracking
  belongs to Fusion 2.0.0 (Memory).

## 1. OS image / Multiboot2 header (spec §3.1)

- Must be contained completely within the **first 32768 bytes** of the OS image
  and be **64-bit aligned**.
- Layout (little-endian on x86):

  | Offset | Type | Field | Value |
  |---|---|---|---|
  | 0 | u32 | magic | `0xE85250D6` |
  | 4 | u32 | architecture | `0` = 32-bit (protected) mode i386 (chosen; `4` = MIPS, irrelevant) |
  | 8 | u32 | header_length | length in bytes including magic fields and tags |
  | 12 | u32 | checksum | `magic + architecture + header_length + checksum` must be `0` mod 2³² |
  | 16.. | tags | header tags | 8-byte aligned each; terminated by type 0, size 8 |

- Header tag common layout: `u16 type`, `u16 flags` (bit 0 = optional), `u32
  size` (includes header).
- Header tags the image may contain: type 1 information request, type 2
  address, type 3 entry address, type 4 flags (console), type 5 framebuffer
  preference, type 6 module alignment, type 7 EFI boot services, type 8 EFI
  i386 entry address, type 9 EFI amd64 entry address, type 10 relocatable,
  type 0 end.
- **Fusion 1.0.0 image:** ELF64 with the header in an allocated, 64-bit-aligned
  section near the start of the image (`.multiboot2` kept first by
  `core/kernel/linker.ld`), architecture `0`, only the terminating tag (no
  address/entry/EFI/relocatable tags). ELF entry point and program headers are
  used by GRUB for loading. The linked image places the header at file offset
  `0x1000` (length 24, 8-byte aligned); `tools/glacier-imagecheck` and
  `glacier-boot::elf` verify it on every `build`/`verify`.
- Verification pipeline checks on the host: header magic present in the ELF
  within the first 32 KiB, 8-byte alignment of header, checksum zero,
  architecture 0, end tag present, plus `readelf`/`objdump` inspection.
  `grub-file --is-x86-multiboot2` remains **BLOCKED** until GRUB tooling is
  installed.

## 2. Entry machine state (spec §3.3 — chosen path)

See `BOOT_HANDOFF_CONTRACT.md` §2 for the full table. Summary: 32-bit protected
mode; `EAX = 0x36D76289`; `EBX` = physical address of boot information; `CR0.PG
= 0`, `CR0.PE = 1`; `EFLAGS.IF = 0`, `EFLAGS.VM = 0`; A20 enabled; `ESP`
undefined; `GDTR` may be invalid; leave interrupts disabled until own IDT.

Other paths (not chosen): EFI i386 with boot services (spec §3.4; tags 7 + 8)
and EFI amd64 with boot services (spec §3.5; tags 7 + 9; paging enabled with
UEFI memory identity-mapped; boot info and kernel/modules must stay below
4 GiB). They are documented for completeness and are **not supported** in
Fusion 1.0.0.

## 3. Boot information format (spec §3.6)

```text
offset 0:  u32 total_size   (includes fixed part and terminating tag)
offset 4:  u32 reserved     (always 0, must be ignored)
offset 8:  tags...          (each tag starts 8-byte aligned)
```

Tag header: `u32 type`, `u32 size` (includes 8-byte header, excludes padding).
Next tag address = align_up(tag_address + size, 8). Terminator: `type = 0,
size = 8`. Padding bytes are not part of `size` and must not be trusted.

### Tag types (v2.0)

| Type | Tag | Payload essentials |
|---|---|---|
| 0 | End | size 8; required terminator |
| 1 | Boot command line | NUL-terminated UTF-8 string |
| 2 | Bootloader name | NUL-terminated UTF-8 string |
| 3 | Module | `u32 mod_start`, `u32 mod_end`, string; may repeat |
| 4 | Basic memory info | `u32 mem_lower`, `u32 mem_upper` (KiB) |
| 5 | BIOS boot device | `u32 biosdev`, `u32 partition`, `u32 sub_partition` |
| 6 | Memory map | `u32 entry_size`, `u32 entry_version`, entries (`u64 base`, `u64 length`, `u32 type`, `u32 reserved`); `entry_size` multiple of 8, ≥ 24 |
| 7 | VBE info | fixed 784-byte payload |
| 8 | Framebuffer info | `u64 addr`, `u32 pitch`, `u32 width`, `u32 height`, `u8 bpp`, `u8 type`, `u8 reserved`, type-dependent info |
| 9 | ELF symbols | section header table copy |
| 10 | APM table | fixed 28 bytes |
| 11 | EFI i386 system table pointer | `u32 pointer` |
| 12 | EFI amd64 system table pointer | `u64 pointer` |
| 13 | SMBIOS tables | version + tables |
| 14 | ACPI old RSDP | RSDP v1 copy |
| 15 | ACPI new RSDP | RSDP v2+ copy |
| 16 | Networking info | DHCP ACK |
| 17 | EFI memory map | descriptor size/version + entries |
| 18 | EFI boot services not terminated | size 8 |
| 19 | EFI i386 image handle | `u32 pointer` |
| 20 | EFI amd64 image handle | `u64 pointer` |
| 21 | Image load base physical address | `u32 load_base_addr` (relocatable images only) |

Memory-map entry types: `1` available RAM; `3` usable memory holding ACPI
information; `4` reserved memory to be preserved on hibernation; `5` defective
RAM; any other value = reserved.

## 4. Parser validation requirements (implemented in `lib/glacier-boot`)

The parser is pure logic (`#![no_std]`, `#![forbid(unsafe_code)]`) in
`lib/glacier-boot/src/multiboot2.rs`, host-tested with synthetic buffers. It
must:

1. Reject null, misaligned (not 8-byte), or out-of-range boot info addresses
   before dereferencing.
2. Require `total_size >= 16` and within the trusted addressable window; never
   read past `boot_info + total_size`; use checked arithmetic for every offset,
   size sum and alignment step.
3. Require each tag `size >= 8`, `size <= remaining bytes`, and 8-byte aligned
   start; reject zero/too-small sizes (prevents infinite loops).
4. Require the terminating tag (type 0, size 8) exactly reached within bounds;
   reject missing terminator or trailing inconsistency.
5. Treat unknown tag types as ignorable (log in debug) per spec.
6. Validate tag-specific minimum sizes: memory map remaining bytes ≥
   `entry_size * entry_count` computed with checked math; entry_size multiple
   of 8 and ≥ 24; module `mod_end >= mod_start`; strings NUL-terminated within
   the tag boundary (never trust NUL presence).
7. Validate framebuffer fields if present (pitch ≥ width*bpp/8 when applicable,
   non-zero dimensions, supported type values); absence is not an error.
8. Copy/normalize needed data into kernel-owned structures before boot info
   memory is reused.
9. Return explicit error codes (invalid magic, null pointer, unaligned,
   truncated, overflow, missing terminator, bad tag size, unsupported entry
   version, etc.) — never silently treat invalid data as valid.

### Host test vectors (implemented in `cargo test -p glacier-boot`)

Covered by the 27 host tests: valid minimal boot info; bad magic; null pointer;
misaligned pointer; tag with size < 8; tag size exceeding total; tag crossing
end; missing terminator; empty memory map; memory-map entry overflow
(`base + length` wraps); zero-length entry; unknown tag; truncated/non-UTF-8
strings; framebuffer validation; module validation/counting; total_size errors;
memory-map entry-size variants; region capacity limits; memory-total overflow;
CPU policy (long-mode required, optional features, leaf bounds, vendor/brand);
ELF header/program-header/Multiboot2 search validation. Overlapping entries and
full allocator reservations are handled by the normalization consumer in
Fusion 2.0.0; Fusion 1.0.0 only logs a normalized summary.

## 5. Implementation status

| Item | Status |
|---|---|
| Protocol/validation design | DESIGNED (this doc) |
| Multiboot2 header emission in ELF | **IMPLEMENTED + validated (host)** — `core/kernel/src/asm.rs`, `linker.ld`, `glacier-imagecheck` |
| Entry validation + long-mode trampoline | **IMPLEMENTED + built**; disassembly inspected; QEMU runtime **BLOCKED** |
| Validated parser + host unit tests | **IMPLEMENTED + TESTED (host)** — 27/27 `glacier-boot` tests |
| Memory map normalization summary | **IMPLEMENTED + TESTED (host)** — summary only; no allocator |
| ACPI RSDP tag consumption | PLANNED — Fusion 4.0.0 (detection/logging stub in parser reports presence) |
| `grub-file --is-x86-multiboot2` validation | **BLOCKED** — `grub-file` not installed |
| Real GRUB/Multiboot2 boot in QEMU | **BLOCKED** — GRUB/xorriso not installed; QEMU 11.2.0 present off `PATH`; GRUB config + QEMU harness + boot-log validator prepared and host-tested |

See `docs/releases/FUSION_1.0.0.md` for commands, artifact hashes and evidence.
