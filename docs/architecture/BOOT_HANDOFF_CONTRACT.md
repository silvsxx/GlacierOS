# Boot Handoff Contract — GRUB 2 → Glacier Kernel (Multiboot2)

- **Status:** IMPLEMENTED for Fusion 1.0.0 (host-built and statically
  inspected; GRUB config/ISO/QEMU harness and boot-log validator are prepared
  and host-tested; QEMU/GRUB boot validation is **BLOCKED** because GRUB/xorriso
  are missing and QEMU is present only off `PATH`). See
  §9 for actual implementation notes and deviations from the original plan.
- **Releases:** 0.0.0 (design) / Fusion 1.0.0 (implementation partial pending
  boot validation)
- **Protocol reference:** Multiboot2 Specification 2.0 (GNU GRUB), sections 3.1,
  3.3, 3.6
- **Decision:** ADR-0003 (i386 protected-mode path with long-mode trampoline;
  EFI amd64 path deferred)

This contract is normative for the Fusion 1.0.0 entry code and the boot
information parser. Where the bootloader does not guarantee a CPU state, the
kernel must initialize it or reject the entry — never rely on values observed in
a specific QEMU version.

## 1. Path selected

**Multiboot2 i386 machine state (spec §3.3)** — the path used by GRUB 2 on
BIOS/legacy boot for an ELF64 image whose Multiboot2 header declares
architecture `0` (i386 protected mode). No EFI boot-services tags (type 7/8/9)
are present in the Fusion 1.0.0 image.

The image entry symbol is the 32-bit protected-mode entry point. The same ELF
also contains the 64-bit long-mode code reached through the trampoline.

## 2. Entry state guaranteed by the bootloader

| Item | Guaranteed value / state (spec §3.3) |
|---|---|
| CPU mode | 32-bit protected mode |
| `EAX` | Magic `0x36D76289` |
| `EBX` | 32-bit **physical** address of Multiboot2 boot information structure |
| `CS` | 32-bit read/execute segment, base 0, limit `0xFFFFFFFF`; exact selector undefined |
| `DS`, `ES`, `FS`, `GS`, `SS` | 32-bit read/write segments, base 0, limit `0xFFFFFFFF`; exact selectors undefined |
| `CR0.PE` | 1 (protected mode enabled) |
| `CR0.PG` | 0 (paging disabled) |
| `EFLAGS.IF` | 0 (interrupts disabled) |
| `EFLAGS.VM` | 0 |
| A20 | Enabled |
| `GDTR` | **May be invalid** — must not reload any segment register (even with the same value) until the kernel loads its own GDT |
| `IDTR` | Kernel must leave interrupts disabled until it installs its own IDT |
| `ESP` | **Undefined** — kernel must create its own stack before any push/call or compiler-generated stack use |
| `EBP`, general registers, flags other than above | Undefined |
| `CR4`, `EFER`, `CR3`, FPU/SSE/AVX state | Not specified/undefined by Multiboot2; the trampoline sets every control register bit it depends on (e.g. CR4.PAE, EFER.LME/LME, CR0.PG/WP) explicitly |
| Boot services | On EFI systems the spec requires them terminated before this handoff; this path is BIOS-first and does not use firmware services |

Multiboot2 explicitly declares all boot information "advisory"; the kernel must
validate everything before trusting it.

## 3. Boot information structure

- Start address: `EBX`, 8-byte aligned per spec (kernel still validates
  alignment explicitly and rejects misaligned addresses).
- Layout (little-endian): `u32 total_size`, `u32 reserved` (must be ignored),
  then a sequence of tags starting at offset 8.
- Each tag: `u32 type`, `u32 size` (includes the 8-byte header, excludes
  padding), payload; each tag starts at an 8-byte aligned address. Terminated by
  a tag `type = 0`, `size = 8`.
- `total_size` includes the fixed part and terminating tag.
- The kernel must not overwrite boot information or boot-module memory until it
  is done using it; all tag data is copied/normalized into kernel-owned storage
  before that memory is released or reused.
- **No tag is guaranteed to be present.** Absence of optional tags (module,
  framebuffer, command line, loader name, ACPI RSDP) is normal and must be
  handled; the Fusion 1.0.0 smoke path relies on the memory map and serial log
  only.

Tags defined by Multiboot2 v2.0 (type numbers, kernel uses as supported):

| Type | Name | Fusion 1.0.0 use |
|---|---|---|
| 0 | End tag (size 8) | required terminator |
| 1 | Boot command line (NUL-terminated UTF-8) | parsed/validated, logged; empty/absent handled |
| 2 | Bootloader name (string) | parsed/validated, logged |
| 3 | Module (`mod_start`, `mod_end` u32 physical, string) | parsed/validated and counted; none required in Fusion 1.0.0 |
| 4 | Basic memory information (`mem_lower`, `mem_upper` KiB) | parsed/validated; informational only |
| 5 | BIOS boot device | parsed as ignored tag |
| 6 | Memory map (see §4) | parsed/validated; normalized summary logged (no allocator until Fusion 2.0.0) |
| 7 | VBE info | not used (no graphics driver in Fusion 1.0.0) |
| 8 | Framebuffer info | parsed/validated if present; absence is normal |
| 9 | ELF symbols | ignored |
| 10 | APM table | ignored |
| 11/12 | EFI 32/64-bit system table pointer | not used in i386 path |
| 13 | SMBIOS tables | ignored in Fusion 1.0.0 |
| 14/15 | ACPI old/new RSDP | presence recorded (`acpi_rsdp_v1`/`v2`); full parsing in Fusion 4.0.0 |
| 16 | Networking info | ignored |
| 17 | EFI memory map | not used in i386 path |
| 18 | EFI boot services not terminated | parsed/reported; indicates unsupported/EFI path, not expected on BIOS path |
| 19/20 | EFI 32/64-bit image handle | ignored |
| 21 | Image load base physical address (relocatable images) | not used; image is not relocatable |
| unknown | any other type | ignored and counted (`unknown_tags_ignored`) per spec forward-compatibility |

## 4. Memory map tag (type 6) requirements

- Header: `u32 type=6, u32 size, u32 entry_size, u32 entry_version`; entries
  follow at offset 16.
- `entry_size` must be a multiple of 8 and at least 24; `entry_version` is
  currently 0 (future versions are backward compatible; entries are parsed by
  minimum fields, extra bytes skipped using `entry_size`).
- Entry: `u64 base_addr`, `u64 length`, `u32 type`, `u32 reserved` (ignore).
  `type == 1` available RAM; `3` usable memory holding ACPI info; `4` reserved
  for hibernation; `5` defective RAM; all other values reserved.
- Type 1 entries **include** the memory occupied by the kernel image, boot
  information, modules and page tables: the kernel must reserve those itself.
- Empty map, zero-length entry, overflowing `base + length`, or entries outside
  the addressable range are rejected/handled deterministically (never treated as
  allocatable RAM).
- Region normalization and reservation tracking are implemented in Fusion
  2.0.0; Fusion 1.0.0 parses entries and logs a bounded normalization summary
  (usable/reserved/ACPI reclaimable/hibernation/defective/total byte counts,
  zero-length entries, merged contiguous regions).

## 5. Kernel responsibilities after handoff (original Fusion 1.0.0 plan)

1. Entry code runs at the ELF entry symbol in 32-bit protected mode.
2. Immediately validate `EAX == 0x36D76289` and that `EBX` is non-zero, 8-byte
   aligned and below 4 GiB (32-bit value). On failure: emit minimal diagnostic
   over serial/debugcon if possible and halt controlled — do not call Rust.
3. Establish a temporary GDT (flat 32-bit code/data) and load it before
   touching segment registers or stack.
4. Set up a temporary 32-bit stack inside the kernel's `.bss` (pre-zeroed by
   GRUB for ELF images; the entry code must not assume more than a known
   size). Do not use the incoming `ESP`.
5. Save `EAX`/`EBX` into a handoff structure in kernel memory.
6. Build initial page tables (Fusion 1.0.0 implementation: 4 GiB identity map
   with 2 MiB pages via PML4/PDPT/4 PDs, supervisor/writable), enable PAE, set
   `EFER.LME`, enable paging with `CR0.PG` + `CR0.PE`, load a 64-bit GDT, and
   far-jump to the 64-bit code segment. `.bss` is cleared and a 32 KiB boot
   stack is established by `_start32` before paging is enabled (see §9).
7. In 64-bit mode (`entry64`) call the Rust kernel entry with the saved
   `boot_info_phys` and `magic`; see `core/kernel/src/asm.rs`.
8. Rust entry initializes COM1/debugcon, validates/parses boot information
   through the bounded, overflow-checked `glacier-boot` parser, collects CPUID
   policy, installs GDT/TSS, IDT (vectors 0..47), remaps the PIC, programs the
   PIT at 100 Hz, enables interrupts, and enters a controlled `hlt` idle loop
   that logs PIT/heartbeat markers (Fusion 1.0.0; see §9).
9. On any unrecoverable entry/validation failure: diagnostic (if logger is up),
   then halt controlled. No triple fault, no silent reboot loop.

Kernel assumes control of the machine at step 6 completion; from step 4 onward
the kernel owns the stack and temporary structures.

## 6. Handoff structure (kernel-internal, draft)

Not shared across a language ABI yet (assembly → Rust only, registers/stack
based). Proposed fields: `magic: u32` (echo of validated magic),
`boot_info_phys: u32`, `cpu_mode_verified: u32` (set by 64-bit entry after
checking long mode). Final layout fixed when implemented and documented per
ABI rules when it becomes a C ABI boundary.

## 7. Rejection and diagnostics

| Failure | Kernel behavior (Fusion 1.0.0 implementation) |
|---|---|
| Wrong `EAX` magic | validated in Rust `read_boot_info` after serial init; prints `GLACIER_BOOT_FAIL stage=bootinfo`, halts (no pre-Rust serial check) |
| Null/misaligned/out-of-range boot info | rejected by `glacier-boot` validation before dereference; `GLACIER_BOOT_FAIL`, halt |
| Truncated/oversized/overflowing tag | parser returns `BootError`; boot aborts with logged error and halt |
| Missing terminator | parser rejects boot info; logged error + halt |
| Memory map empty or no usable RAM | parser accepts empty map and logs zero usable bytes; boot continues to idle (no allocator in Fusion 1.0.0) |
| Missing optional tags (framebuffer, cmdline, module) | boot continues; serial path works |
| Unsupported EFI boot-services tags present | parser reports `efi_bs_not_terminated` in `GLACIER_BOOTINFO_OK`; not treated as supported path |
| Missing required CPU feature (long mode) | CPU policy rejects; prints `GLACIER_BOOT_FAIL stage=cpu`, halts |

## 8. Out of scope for this contract

- EFI amd64 path (spec §3.5): deferred by ADR-0003.
- UEFI Boot Services usage.
- Framebuffer/console rendering, SMP startup, full ACPI parsing (later Fusion
  milestones).
- Physical frame allocation and page-table management beyond the bootstrap
  identity map (Fusion 2.0.0).

## 9. Actual Fusion 1.0.0 implementation notes and deviations

Implemented in `core/kernel/src/asm.rs`, `core/kernel/src/main.rs` and
`lib/glacier-boot/src/multiboot2.rs`:

- **Boot magic validation location:** `_start32` saves `EAX`/`EBX` and enters
  long mode without checking the magic; `glacier_kernel_main` initializes COM1
  and then validates the magic/pointer via `glacier-boot`. The original plan
  suggested validating before calling Rust; this deviation allows a diagnostic
  on serial if the magic is wrong, at the cost of touching more memory before
  magic validation.
- **`.bss` clearing:** done by `_start32` (`rep stosb` from `__bss_start` to
  `__bss_end`) before using the stack/page tables, rather than relying on GRUB
  zeroing NOBITS.
- **Bootstrap map:** PML4 -> PDPT -> 4 PDs of 2 MiB pages covering the low
  4 GiB, supervisor/writable, no NX; PAE, CR3, EFER.LME, CR0.PG + PE enabled
  explicitly. Only temporary; no PMM/VMM/heap.
- **Stack:** 32 KiB boot stack (`boot_stack_top`); 8 KiB double-fault stack
  registered as TSS IST1. 16-byte alignment is restored before the C ABI call
  in `isr_common`.
- **Runtime descriptors/timer:** runtime GDT (code `0x08`, data `0x10`, TSS
  `0x18`), IDT with vectors 0..47 (DPL 0 interrupt gates, vector 8 on IST1),
  PIC remapped to `0x20`/`0x28` with IRQ0 + IRQ2 unmasked, PIT channel 0 at
  100 Hz. Interrupts are enabled before the controlled `hlt` idle loop (unlike
  the original no-IDT idle plan); the timer handler only increments an atomic
  tick counter and sends EOI.
- **Expected runtime markers** (to be verified in QEMU once tooling exists):
  `GLACIER_BOOT_MAGIC_OK`, `GLACIER_BOOTINFO_OK`, `GLACIER_MEMMAP_OK`,
  `GLACIER_CPU_OK`, `GLACIER_GDT_OK`, `GLACIER_IDT_OK`, `GLACIER_PIC_OK`,
  `GLACIER_PIT_CONFIGURED`, `GLACIER_BOOT_OK`, `GLACIER_IDLE_BEGIN`,
  `GLACIER_PIT_OK ticks=...`, periodic `GLACIER_HEARTBEAT ticks=...`; fatal
  exceptions print `GLACIER_EXCEPTION vector=... name=...`.
- **Status:** host-built, ELF/Multiboot2 validated, disassembly-inspected;
  runtime validation **BLOCKED** on missing GRUB/xorriso tooling (QEMU 11.2.0
  present off `PATH`; direct `-kernel` rejects the Multiboot2 ELF).
