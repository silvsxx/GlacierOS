# Boot Handoff Contract — GRUB 2 EFI -> Glacier Kernel (Multiboot2)

- **Status:** IMPLEMENTED and QEMU/OVMF UEFI-VALIDATED for Fusion 1.0.0.
  Real UEFI boot validation recorded in `docs/releases/FUSION_1.0.0.md`.
- **Releases:** Fusion 1.0.0.
- **Protocol reference:** Multiboot2 Specification 2.0 (GNU GRUB), sections 3.1,
  3.3, 3.4, 3.5, 3.6.
- **Decision:** ADR-0005 (UEFI + GNU GRUB 2 EFI; Multiboot2 arch 0 i386
  protected-mode handoff with in-kernel long-mode trampoline) supersedes the
  boot-path portion of ADR-0003 (BIOS-first; UEFI amd64 deferred). ADR-0003 is
  retained as historical context.

This contract is normative for the Fusion 1.0.0 entry code and the boot
information parser. Where the bootloader does not guarantee a CPU state, the
kernel must initialize it or reject the entry — never rely on values observed in
a specific QEMU version.

## 1. Firmware and bootloader path

- **Firmware:** OVMF/edk2 x86_64 UEFI in QEMU (machine `q35`, pflash code +
  writable vars copy). See `docs/boot/GRUB_MULTIBOOT2.md` for the exact QEMU
  command and provenance.
- **Bootloader:** GNU GRUB 2 EFI monolithic image (`grubx64.efi`, built-in
  prefix `/EFI/ubuntu`) plus the `x86_64-efi` module set; config
  `/EFI/ubuntu/grub.cfg` inside the ESP; kernel at `/boot/glacier-kernel.elf`.
- **Loading command:** `multiboot2 /boot/glacier-kernel.elf` (GRUB uses the ELF
  entry point and program headers; the Multiboot2 header declares architecture
  `0`).
- **Handoff state:** Multiboot2 i386 protected-mode state (spec section 3.3):
  32-bit protected mode; `EAX = 0x36D76289`; `EBX` = 32-bit physical address of
  the Multiboot2 boot information structure; `CR0.PE = 1`, `CR0.PG = 0`;
  `EFLAGS.IF = 0`, `EFLAGS.VM = 0`; A20 enabled; `ESP` undefined; `GDTR` may be
  invalid; `IDTR` not trusted. Interrupts remain disabled until the kernel
  installs its own IDT.
- **UEFI amd64 native path (tags 7 + 9):** explicitly deferred and unsupported
  in Fusion 1.0.0 (ADR-0005). Requires its own ADR, Boot Services termination
  handling (tag 18) and separate validation.

## 2. Entry state guaranteed by GRUB

| Item | Guaranteed value / state (spec section 3.3) |
|---|---|
| CPU mode | 32-bit protected mode |
| `EAX` | Magic `0x36D76289` |
| `EBX` | 32-bit physical address of Multiboot2 boot information structure |
| `CS` | 32-bit read/execute segment, base 0, limit `0xFFFFFFFF`; exact selector undefined |
| `DS`, `ES`, `FS`, `GS`, `SS` | 32-bit read/write segments, base 0, limit `0xFFFFFFFF`; exact selectors undefined |
| `CR0.PE` | 1 (protected mode enabled) |
| `CR0.PG` | 0 (paging disabled) |
| `EFLAGS.IF` | 0 (interrupts disabled) |
| `EFLAGS.VM` | 0 |
| A20 | Enabled |
| `GDTR` | May be invalid — must not reload any segment register until the kernel loads its own GDT |
| `IDTR` | Kernel leaves interrupts disabled until it installs its own IDT |
| `ESP` | Undefined — kernel creates its own stack before any push/call or stack use |
| `EBP`, general registers, other flags | Undefined |
| `CR4`, `EFER`, `CR3`, FPU/SSE/AVX state | Not specified; the trampoline sets every control register bit it depends on explicitly |
| Boot services | Terminated before handoff on UEFI systems (per spec); this path uses firmware services only for boot, not at runtime |

Multiboot2 explicitly declares all boot information "advisory"; the kernel
validates everything before trusting it.

## 3. Boot information structure

- Start address: `EBX`, 8-byte aligned per spec (kernel validates alignment
  explicitly and rejects misaligned addresses).
- Layout (little-endian): `u32 total_size`, `u32 reserved` (ignored), then tags
  starting at offset 8.
- Each tag: `u32 type`, `u32 size` (includes 8-byte header, excludes padding),
  payload; each tag starts at an 8-byte aligned address. Terminated by `type =
  0, size = 8`.
- `total_size` includes the fixed part and terminating tag.
- The kernel must not overwrite boot information or boot-module memory until it
  is done using it; all tag data is copied/normalized into kernel-owned storage
  before that memory is released or reused.
- No tag is guaranteed to be present. Absence of optional tags is normal.

Tags defined by Multiboot2 v2.0 (type numbers; Fusion 1.0.0 use):

| Type | Name | Fusion 1.0.0 use |
|---|---|---|
| 0 | End tag (size 8) | Required terminator |
| 1 | Boot command line (NUL-terminated UTF-8) | Parsed/validated, logged; empty/absent handled |
| 2 | Bootloader name (string) | Parsed/validated, logged (`GLACIER_BOOTLOADER=GRUB 2`) |
| 3 | Module (`mod_start`, `mod_end` u32 physical, string) | Parsed/validated and counted; none required |
| 4 | Basic memory information (`mem_lower`, `mem_upper` KiB) | Parsed/validated; informational only |
| 5 | BIOS boot device | Parsed as ignored tag |
| 6 | Memory map | Parsed/validated; normalized summary logged |
| 7 | VBE info | Not used (no graphics in Fusion 1.0.0) |
| 8 | Framebuffer info | Parsed/validated if present; absence normal |
| 9 | ELF symbols | Ignored |
| 10 | APM table | Ignored |
| 11/12 | EFI 32/64-bit system table pointer | Not used in i386 path |
| 13 | SMBIOS tables | Ignored in Fusion 1.0.0 |
| 14/15 | ACPI old/new RSDP | Presence recorded; full parsing in Fusion 4.0.0 |
| 16 | Networking info | Ignored |
| 17 | EFI memory map | Not used in i386 path |
| 18 | EFI boot services not terminated | Parsed/reported; unsupported/EFI path, not expected here |
| 19/20 | EFI 32/64-bit image handle | Ignored |
| 21 | Image load base physical address | Not used; image is not relocatable |
| unknown | any other type | Ignored and counted (`unknown_tags_ignored`) per spec forward-compatibility |

EFI tag fields (`efi_sys_i386`, `efi_sys_amd64`, `efi_memory_map`) are parsed
and reported in `GLACIER_BOOTINFO_OK` by `lib/glacier-boot`; none of them is
required on this path, and `efi_boot_services_not_terminated` being reported
causes a controlled boot fail.

## 4. Memory map tag (type 6) requirements

- Header: `u32 type=6, u32 size, u32 entry_size, u32 entry_version`; entries
  follow at offset 16.
- `entry_size` multiple of 8 and at least 24; `entry_version` currently 0.
- Entry: `u64 base_addr`, `u64 length`, `u32 type`, `u32 reserved` (ignored).
  Type 1 available RAM; 3 usable memory holding ACPI info; 4 reserved for
  hibernation; 5 defective RAM; all other values reserved.
- Type 1 entries include the memory occupied by the kernel image, boot
  information, modules and page tables: the kernel must reserve those itself.
- Empty map, zero-length entry, overflowing `base + length`, or out-of-range
  entries are rejected/handled deterministically.
- Fusion 1.0.0 parses entries and logs a bounded normalization summary
  (usable/reserved/ACPI/hibernation/defective/total bytes, zero-length entries,
  merged regions). Region normalization and reservation tracking are Fusion
  2.0.0.

## 5. Kernel responsibilities after handoff

1. Entry runs at the ELF entry symbol in 32-bit protected mode (`_start32`).
2. Validate `EAX == 0x36D76289` and that `EBX` is non-zero, 8-byte aligned and
   below 4 GiB. On failure: emit minimal diagnostic over serial/debugcon if
   possible and halt controlled.
3. Establish a temporary GDT, load it before touching segment registers or the
   stack. Set up a temporary stack inside `.bss`.
4. Save `EAX`/`EBX` into a handoff structure in kernel memory.
5. Build initial page tables (Fusion 1.0.0: 4 GiB identity map with 2 MiB pages,
   supervisor/writable), enable PAE, set `EFER.LME`, enable paging
   (`CR0.PG` + `CR0.PE`), load a 64-bit GDT, far-jump to the 64-bit code
   segment.
6. In 64-bit mode (`entry64`) call `glacier_kernel_main(magic,
   boot_info_phys)` with SysV ABI.
7. Rust entry initializes COM1/debugcon, validates/parses boot information via
   the bounded, overflow-checked `glacier-boot` parser, collects CPUID policy,
   installs GDT/TSS/IDT (vectors 0..47), remaps the PIC, programs the PIT at
   100 Hz, enables interrupts and enters a controlled `hlt` idle loop.
8. On any unrecoverable entry/validation failure: diagnostic (if logger is up),
   then halt controlled. No triple fault, no silent reboot loop.

Kernel assumes control at step 6 completion; from step 4 onward it owns the
stack and temporary structures.

## 6. Handoff structure (kernel-internal)

Not shared across a language ABI yet (assembly -> Rust only, registers/stack
based). Proposed fields: `magic: u32`, `boot_info_phys: u32`,
`cpu_mode_verified: u32`. Final layout fixed when implemented and documented per
ABI rules when it becomes a C ABI boundary.

## 7. Rejection and diagnostics

| Failure | Kernel behavior (Fusion 1.0.0) |
|---|---|
| Wrong `EAX` magic | `GLACIER_BOOT_FAIL stage=bootinfo`, halt |
| Null/misaligned/out-of-range boot info | `glacier-boot` rejects before dereference; `GLACIER_BOOT_FAIL`, halt |
| Truncated/oversized/overflowing tag | Parser returns `BootError`; logged error + halt |
| Missing terminator | Parser rejects boot info; logged error + halt |
| Memory map empty / no usable RAM | Parser accepts, logs zero usable bytes; boot continues (no allocator yet) |
| Missing optional tags | Boot continues; serial path works |
| `efi_boot_services_not_terminated` tag present | Reported in `GLACIER_BOOTINFO_OK`; boot fails as unsupported path |
| Missing required CPU feature (long mode) | CPU policy rejects; `GLACIER_BOOT_FAIL stage=cpu`, halt |

## 8. Out of scope for this contract

- EFI amd64 path (spec section 3.5): deferred by ADR-0005.
- UEFI Boot Services usage at runtime.
- Framebuffer/console rendering, SMP startup, full ACPI parsing (later Fusion
  milestones).
- Physical frame allocation/page-table management beyond the bootstrap identity
  map (Fusion 2.0.0).

## 9. Fusion 1.0.0 implementation notes

- `_start32` saves `EAX`/`EBX` and enters long mode without checking the magic;
  `glacier_kernel_main` initializes COM1 and then validates magic/pointer via
  `glacier-boot`, allowing a diagnostic on serial if the magic is wrong.
- `.bss` clearing done by `_start32` (`rep stosb`) before using the stack/page
  tables.
- Bootstrap map: PML4 -> PDPT -> 4 PDs of 2 MiB pages covering the low 4 GiB,
  supervisor/writable, no NX; PAE/CR3/EFER.LME/CR0.PG+PE enabled explicitly.
- Runtime GDT (code `0x08`, data `0x10`, TSS `0x18`), IDT vectors 0..47
  (DPL 0 interrupt gates, vector 8 on IST1), PIC remapped to `0x20`/`0x28`
  (IRQ0 + IRQ2 unmasked), PIT channel 0 at 100 Hz, atomic tick counter.
- Expected markers: `GLACIER_BOOT_MAGIC_OK`, `GLACIER_BOOTINFO_OK`,
  `GLACIER_MEMMAP_OK`, `GLACIER_CPU_OK`, `GLACIER_GDT_OK`, `GLACIER_IDT_OK`,
  `GLACIER_PIC_OK`, `GLACIER_PIT_CONFIGURED`, `GLACIER_BOOT_OK`,
  `GLACIER_IDLE_BEGIN`, `GLACIER_PIT_OK ticks=... hz=100`, periodic
  `GLACIER_HEARTBEAT ticks=...`. Fatal exceptions print
  `GLACIER_EXCEPTION vector=... name=... error=... rip=... cs=... rflags=...
  cr2=...`.
