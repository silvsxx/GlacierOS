# Boot Handoff Contract — GRUB 2 → Glacier Kernel (Multiboot2)

- **Status:** DESIGNED (contract for Epoch 0.1.0; nothing implemented yet)
- **Epoch:** 0.0.0 (design) / 0.1.0 (implementation)
- **Protocol reference:** Multiboot2 Specification 2.0 (GNU GRUB), sections 3.1,
  3.3, 3.6
- **Decision:** ADR-0003 (i386 protected-mode path with long-mode trampoline;
  EFI amd64 path deferred)

This contract is normative for the Epoch 0.1.0 entry code and the boot
information parser. Where the bootloader does not guarantee a CPU state, the
kernel must initialize it or reject the entry — never rely on values observed in
a specific QEMU version.

## 1. Path selected

**Multiboot2 i386 machine state (spec §3.3)** — the path used by GRUB 2 on
BIOS/legacy boot for an ELF64 image whose Multiboot2 header declares
architecture `0` (i386 protected mode). No EFI boot-services tags (type 7/8/9)
are present in the Epoch 0.1.0 image.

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
  handled; the Epoch 0.1.0 smoke path relies on the memory map and serial log
  only.

Tags defined by Multiboot2 v2.0 (type numbers, kernel uses as supported):

| Type | Name | Epoch 0.1.0 use |
|---|---|---|
| 0 | End tag (size 8) | required terminator |
| 1 | Boot command line (NUL-terminated UTF-8) | parsed/validated, logged; empty/absent → defaults |
| 2 | Bootloader name (string) | logged |
| 3 | Module (`mod_start`, `mod_end` u32 physical, string) | parsed/validated; none required in 0.1.0 |
| 4 | Basic memory information (`mem_lower`, `mem_upper` KiB) | informational only |
| 5 | BIOS boot device | ignored in 0.1.0 |
| 6 | Memory map (see §4) | parsed/validated; used for memory map (normalization in 0.4.0) |
| 7 | VBE info | not used (no graphics driver in 0.1.0) |
| 8 | Framebuffer info | parsed/validated if present; absence is normal |
| 9 | ELF symbols | ignored |
| 10 | APM table | ignored |
| 11/12 | EFI 32/64-bit system table pointer | not used in i386 path |
| 13 | SMBIOS tables | ignored in 0.1.0 |
| 14/15 | ACPI old/new RSDP | parsed/validated in 0.5.0 |
| 16 | Networking info | ignored |
| 17 | EFI memory map | not used in i386 path |
| 18 | EFI boot services not terminated | indicates unsupported/EFI path; logged, not expected on BIOS path |
| 19/20 | EFI 32/64-bit image handle | ignored |
| 21 | Image load base physical address (relocatable images) | not used; image is not relocatable |
| unknown | any other type | ignored (logged in debug) per spec forward-compatibility |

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
- Region normalization and reservation tracking are implemented in Epoch 0.4.0;
  Epoch 0.1.0 only validates and logs a summary.

## 5. Kernel responsibilities after handoff (Epoch 0.1.0 sequence)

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
6. Build initial page tables (identity map of at least the kernel image,
   boot information, modules and a defined low-memory window, using 2 MiB
   pages unless justification exists), enable PAE, set `EFER.LME` and required
   `CR4` bits, enable paging with `CR0.PG`, load the 64-bit GDT, and far-jump
   to the 64-bit code segment.
7. In 64-bit mode: set `CR0.WP`/`CR4` bits as decided by the CPU policy, load a
   fresh 16-byte-aligned 64-bit stack, zero `.bss` if not guaranteed (ELF NOBITS
   is zeroed by GRUB, documented assumption), then call the Rust kernel entry
   with a pointer to the handoff structure (`boot_info_phys`, `magic`).
8. Rust entry validates/parses boot information through a bounded, overflow-
   checked parser, logs via serial/debugcon, and enters a controlled idle
   (`cli; hlt` loop). Interrupts remain disabled; no IDT exists in 0.1.0.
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

| Failure | Kernel behavior |
|---|---|
| Wrong `EAX` magic | minimal early diagnostic if serial/debugcon writable, else halt; no Rust call |
| Null/misaligned/out-of-range boot info | reject before dereference; diagnostic + halt |
| Truncated/oversized/overflowing tag | parser returns error; boot aborts controlled with logged error |
| Missing terminator | parser rejects boot info |
| Memory map empty or no usable RAM | log; do not assume RAM; halt controlled (no allocator in 0.1.0) |
| Missing optional tags (framebuffer, cmdline, module) | boot continues; serial path works |
| Unsupported EFI boot-services tags present | reject or log clearly; not supported in 0.1.0 |

## 8. Out of scope for this contract

- EFI amd64 path (spec §3.5): deferred by ADR-0003.
- UEFI Boot Services usage.
- Framebuffer/console rendering, SMP startup, ACPI parsing (later Epochs).
- Physical frame allocation and page-table management beyond the bootstrap
  identity map (Epoch 0.4.0).
