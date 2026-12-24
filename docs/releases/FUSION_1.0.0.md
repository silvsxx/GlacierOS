# Fusion 1.0.0 — Boot & CPU Foundation (Report)

**Status: INCOMPLETE — BLOCKED on real QEMU/GRUB boot validation.**
Host-side implementation, build, ELF/Multiboot2 validation and unit tests pass;
no boot claim is made because `qemu-system-x86_64`, `grub-mkrescue`, `grub-file`
and `xorriso` are not installed on the development host.

- **Date:** 2026-12-23
- **Branch:** `aurora` (permanent development branch; no `main`)
- **Base commit:** `7439f87bf41bf600ecce3f7d21eeab3f42f672b3`
- **Workspace version:** `1.0.0`
- **Decision record:** ADR-0003 (i386 protected-mode entry + long-mode
  trampoline; UEFI amd64 deferred)
- **Protocol:** GNU GRUB 2 + Multiboot2 2.0, BIOS/legacy path first

## 1. Objective

Deliver the Fusion 1.0.0 Boot & CPU Foundation as a real x86_64 freestanding
kernel image built from Rust `no_std`, C++20-freestanding-compatible toolchain
policy and x86_64 assembly, with stages A through I from the Fusion plan. This
release does **not** add a memory manager, heap, DMA, scheduler, SMP, user
mode, syscalls, drivers or storage.

## 2. Stage status

| Stage | Deliverable | Status | Evidence |
|---|---|---|---|
| A | ELF64 linker script and loadable kernel image at 1 MiB | **BUILT + validated (host)** | `core/kernel/linker.ld`, `.cargo/config.toml`; `readelf -h/-l/-S`; ELF64 EXEC x86_64, entry `0x100018`, 4 PT_LOAD segments |
| B | Multiboot2 header in first 32 KiB, 8-byte aligned, arch 0 | **BUILT + validated (host)** | Header at file offset `0x1000`, length 24, magic `0xE85250D6`, arch `0`, checksum `0x17ADAF12`, end tag; validated by `glacier-imagecheck` and `glacier-boot::elf`; `grub-file` NOT RUN (missing) |
| C | 32-bit protected-mode entry and 32-to-64 trampoline | **BUILT + statically inspected; QEMU NOT RUN** | `core/kernel/src/asm.rs`; entry disassembly in `build/reports/kernel-entry32-disasm.txt` and full disassembly in `build/reports/kernel-disasm.txt`; `.bss` zeroing, bootstrap page tables, far jumps and 64-bit entry inspected |
| D | Validated Multiboot2 boot-info parser + host tests + memory-map normalization | **TESTED (host)** | `lib/glacier-boot/src/multiboot2.rs`; 27/27 `glacier-boot` tests pass; normalization summary logged at boot |
| E | Early serial (COM1) and QEMU debugcon (`0xE9`) logging | **IMPLEMENTED + BUILT; runtime NOT RUN** | `core/kernel/src/serial.rs`; 115200 8N1 polled COM1 + debugcon mirror; runtime pending QEMU |
| F | Minimal panic handler | **IMPLEMENTED + BUILT; runtime NOT RUN** | `core/kernel/src/main.rs` `#[panic_handler]` prints `GLACIER_PANIC` and halts; runtime test pending QEMU |
| G | CPUID policy, runtime GDT/TSS, IDT, exceptions | **IMPLEMENTED + BUILT; policy unit tests pass (host); runtime NOT RUN** | `lib/glacier-boot/src/cpu.rs`, `core/kernel/src/arch.rs`, `asm.rs`; required long-mode policy; optional feature reporting; GDT/TSS/IDT built and loaded; 48 stubs with vector/error frame; double fault on IST1 |
| H | Legacy 8259 PIC remap + PIT baseline | **IMPLEMENTED + BUILT; runtime NOT RUN** | PIC remapped to `0x20`/`0x28`, IRQ0 + IRQ2 unmasked; PIT channel 0 at 100 Hz (divisor 11931); EOI on IRQ0 |
| I | Distinguishable controlled idle | **IMPLEMENTED + BUILT; QEMU NOT RUN** | `hlt` idle loop after `sti`; prints `GLACIER_IDLE_BEGIN`, `GLACIER_PIT_OK ticks=...` and `GLACIER_HEARTBEAT` every 100 ticks |

## 3. Implementation summary

### 3.1 Kernel image (`core/kernel`)

- `linker.ld`: loads at `0x100000`; `.multiboot2` first, then dedicated
  entry32/entry64 sections, `.text`, `.rodata`, `.data`, `.bss`; discards
  comment/EH/note sections.
- `asm.rs`:
  - Multiboot2 header (arch 0, only end tag);
  - boot GDT (32-bit code/data, 64-bit code/data);
  - `_start32`: `cli`, `cld`, saves magic in `ESI`, zeroes `.bss`, sets stack,
    loads boot GDT, far-jumps to 32-bit protected code;
  - builds a temporary 4 GiB identity map with 2 MiB pages (PML4 -> PDPT -> PD
    with 2048 entries), sets CR4.PAE, CR3, EFER.LME, CR0.PG + PE, far-jumps to
    64-bit `entry64`;
  - `entry64`: loads 64-bit data segments, resets stack, calls
    `glacier_kernel_main(magic, boot_info_addr)` with SysV ABI;
  - runtime helpers `glacier_load_gdt`, `glacier_load_idt`, `glacier_load_tr`,
    `glacier_read_cr2`, `glacier_halt_forever`;
  - 48 exception/IRQ stubs, common register save/restore path with 16-byte
    stack alignment before the C ABI call, `isr_stub_table`;
  - static `.bss` bootstrap page tables, 32 KiB boot stack, 8 KiB double-fault
    stack.
- `main.rs`: validates magic and boot info pointer, bounds and parses boot info
  through `glacier-boot`, logs CPU identity/policy, installs descriptor tables,
  PIC and PIT, prints validated boot info and memory-map normalization summary,
  enables interrupts and enters the controlled `hlt` idle loop. On fatal boot
  errors it prints `GLACIER_BOOT_FAIL stage=...` and halts. Expected serial
  markers: `GLACIER_CPU_OK`, `GLACIER_GDT_OK`, `GLACIER_IDT_OK`,
  `GLACIER_PIC_OK`, `GLACIER_PIT_CONFIGURED`, `GLACIER_BOOT_MAGIC_OK`,
  `GLACIER_BOOTINFO_OK`, `GLACIER_MEMMAP_OK`, `GLACIER_BOOT_OK`,
  `GLACIER_IDLE_BEGIN`, `GLACIER_PIT_OK`, `GLACIER_HEARTBEAT`. Fatal exceptions
  print `GLACIER_EXCEPTION vector=... name=...` with error code, RIP, CS,
  RFLAGS and CR2 (for vector 14) and halt.
- `arch.rs`: CPUID via `core::arch::x86_64::__cpuid`, vendor/brand/feature
  extraction, policy evaluation, I/O port helpers, runtime GDT + 16-byte TSS
  descriptor with IST1, 48-entry IDT (interrupt gates DPL 0, double fault IST1),
  PIC remap/masking, PIT programming, interrupt dispatch and atomic tick
  counter.
- `serial.rs`: polled COM1 115200 8N1 with bounded transmit spin plus debugcon
  mirror on port `0xE9`.
- `lib.rs`: retained rlib anchor exposing `KERNEL_VERSION`.

### 3.2 Boot library (`lib/glacier-boot`)

Pure `#![no_std]`, `#![forbid(unsafe_code)]`, host-testable crate with:

- `multiboot2.rs`: boot magic and pointer validation, header validation,
  bounded tag parser with checked arithmetic, strings, modules, memory map
  parsing and normalization summary, framebuffer validation, ACPI/EFI tag
  reporting, unknown-tag counting; explicit error codes.
- `cpu.rs`: CPU capability model, required long-mode policy, optional feature
  reporting, vendor/brand formatting.
- `elf.rs`: ELF64 header/program-header validation, entry-in-executable check,
  Multiboot2 header search within first 32768 bytes, alignment/checksum checks.
- 27 host unit tests cover parser boundaries/malformed input/overflow/capacity,
  memory-map normalization, CPU policy and ELF/header validation.

### 3.3 Host image checker (`tools/glacier-imagecheck`)

Host binary using `glacier-boot::elf` and `glacier-boot::multiboot2` to validate
the linked kernel image: ELF64 EXEC x86_64, entry point, load segments, load
range, Multiboot2 header offset/length/alignment/checksum, and no relocations
or undefined symbols (the latter also asserted in `scripts/glacier.ps1`).

### 3.4 Tooling and scripts

- `scripts/glacier.ps1`: `verify` now runs doctor, fmt-check, check (glacier-boot,
  glacier-doctor, glacier-imagecheck, kernel target), clippy `-D warnings`,
  host tests for `glacier-boot`, `glacier-doctor` and `glacier-imagecheck`,
  release builds of host tools and the kernel ELF, ELF inspection (`readelf -h`,
  `-SW`, `-sW`, `-rW`), `glacier-imagecheck`, and the freestanding C++20/asm
  probes. ASCII-only and PowerShell 5.1 compatible.
- `Makefile`: delegates all working targets to `scripts/glacier.ps1`; `iso`,
  `qemu`, `qemu-debug` targets are intentionally absent because they cannot work
  without missing boot tooling.
- `tools/glacier-doctor`: messages updated for Fusion 1.0.0; `--boot` still
  fails while the four boot tools are missing.

### 3.5 Memory scope statement

Only temporary bootstrap page tables exist: an identity map of the low 4 GiB
using 2 MiB pages (supervisor, writable) so the kernel can run in long mode and
read boot info below 4 GiB. There is **no** physical memory manager, virtual
memory manager, heap allocator, DMA API, or fake memory subsystem in Fusion
1.0.0.

## 4. Tests executed

Host environment: Windows, PowerShell 5.1, Rust 1.95.0 pinned
(`rustc 1.95.0 (59807616e 2026-04-14)`, `cargo 1.95.0`), LLVM-MinGW clang
23.1.4, GNU Make 4.4.1, Git 2.55.0.windows.3. QEMU/GRUB/xorriso absent.

| Check | Command | Result |
|---|---|---|
| Toolchain doctor | `cargo run --quiet -p glacier-doctor` | PASS — 8 required checks pass, 4 boot tools missing, exit 0 |
| Toolchain doctor (strict boot) | `cargo run --quiet -p glacier-doctor -- --boot` | EXPECTED FAIL (exit 1) — missing `qemu-system-x86_64`, `grub-mkrescue`, `grub-file`, `xorriso` |
| Format | `cargo fmt --all -- --check` | PASS |
| Check | `cargo check` for boot library, host tools, kernel target | PASS |
| Clippy | `cargo clippy ... -- -D warnings` (host tools/library and kernel) | PASS, no warnings |
| Boot library unit tests | `cargo test -p glacier-boot` | PASS — **27 passed, 0 failed** |
| Doctor unit tests | `cargo test -p glacier-doctor` | PASS — **6 passed, 0 failed** |
| Image checker tests | `cargo test -p glacier-imagecheck` | PASS — 0 tests (binary validated directly) |
| Kernel release build | `cargo build -p glacier-kernel --target x86_64-unknown-none --release` | PASS, no warnings |
| ELF/symbol/relocation audit | `readelf -h/-SW/-lW/-sW/-rW` in `verify` | PASS — ELF64 EXEC x86_64, required symbols, no undefined symbols, no relocations |
| Image validation | `cargo run --quiet -p glacier-imagecheck -- build/cargo/x86_64-unknown-none/release/glacier-kernel` | PASS — see output below |
| Toolchain probes | `scripts/glacier.ps1 probes` | PASS — ELF64 x86-64 self-contained C++20 and asm probe objects |
| Full host verification | `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/glacier.ps1 verify` | **PASSED (host-side only)** — log `build/reports/verify.log` |
| `grub-file --is-x86-multiboot2` | — | **BLOCKED** — `grub-file` not installed |
| QEMU boot smoke (`BOOT-*`, `CPU-*`, `IRQ-*`, `TIME-*`) | — | **BLOCKED** — QEMU/GRUB/xorriso not installed |

`glacier-imagecheck` result:

```text
IMAGE CHECK: OK - 34184 bytes, ELF64 EXEC x86_64
entry=0x0000000000100018
load_segments=4 executable_load_segments=1 writable_segments=2
load_range=0x0000000000100000..0x00000000001160b0
multiboot2_offset=0x1000 multiboot2_length=24 (within first 32768 bytes, 8-byte aligned)
segment_flags: R=4 W=2 X=1
```

Kernel ELF artifact (release build, `build/cargo/x86_64-unknown-none/release/glacier-kernel`):

- Size: **34,184 bytes**
- SHA-256: `947958B801E9F9FD8A5B5E4972781824927BE7B039D84772BFEB50A32ABB6FCE`
- Entry: `0x100018` (`_start32`); `entry64` at `0x1000d4`;
  `glacier_kernel_main` at `0x100794`; `isr_stub_table` at `0x1038f0`;
  `__bss_start` `0x105000`, `__bss_end` `0x1160b0`.
- Sections: `.text` `0x100000` size `0x38bf` AX; `.rodata` `0x1038c0` size
  `0x16a9` R; `.got` `0x104f70` size `0x50` RW; `.bss` `0x105000` memsz
  `0x110b0` RW (NOBITS).
- Multiboot2 header at file offset `0x1000`, length 24, magic `0xE85250D6`,
  arch 0, checksum `0x17ADAF12`, 8-byte aligned, within first 32768 bytes.
- No relocations (`readelf -rW`: "There are no relocations"); no undefined
  symbols.
- Disassembly records: `build/reports/kernel-disasm.txt` and
  `build/reports/kernel-entry32-disasm.txt` (generated with LLVM `objdump`
  sibling binary; the PATH `objdump` wrapper is non-executable from
  PowerShell).

Note: the `verify.log` file is overwritten on each run by design; it is a
git-ignored build artifact and is not committed.

## 5. Missing boot dependencies (blocker)

The following tools were probed and are **not installed** on the development
host:

- `qemu-system-x86_64` (and `qemu-img`) — no QEMU boot run possible;
- `grub-mkrescue`, `grub-file` — no GRUB ISO or Multiboot2 tool validation;
- `xorriso` — ISO 9660 backend for `grub-mkrescue`;
- `mcopy`, `mformat` — absent as well (not required for the ISO path, recorded
  for completeness).

No software was installed and no machine-wide configuration was modified,
because installation was not authorized. `scripts/glacier.ps1 doctor -Boot`
fails with those four missing boot tools by design.

## 6. Acceptance criteria

- [x] Stage A: ELF/linker script builds a linked x86_64 kernel image.
- [x] Stage B: Multiboot2 header valid, aligned and within first 32 KiB
      (host validation; `grub-file` still pending).
- [x] Stage C: 32-bit entry and long-mode trampoline implemented and
      disassembly-inspected.
- [x] Stage D: validated parser with host tests and malformed-input/boundary
      coverage; memory-map normalization summary.
- [x] Stage E: early serial/debugcon logging implemented and linked.
- [x] Stage F: minimal panic handler implemented and linked.
- [x] Stage G: CPUID policy, GDT/TSS, IDT, exceptions implemented; policy
      host-tested.
- [x] Stage H: PIC remap and PIT baseline implemented.
- [x] Stage I: controlled `hlt` idle loop with PIT tick markers implemented.
- [x] Workspace builds for `x86_64-unknown-none`, clippy clean, fmt clean,
      host unit tests pass, image check passes, probes pass.
- [x] Documentation/traceability updated with honest statuses.
- [ ] **QEMU/GRUB boot validation executed with serial/debugcon logs showing
      boot-info validation, CPU/GDT/IDT/PIC/PIT success, controlled idle and
      PIT ticks.** — **BLOCKED** (tooling absent).
- [ ] `grub-file --is-x86-multiboot2` validation. — **BLOCKED** (tooling absent).
- [ ] Release/tag authorization. — Not requested; no tag created.

Fusion 1.0.0 is therefore **not complete** and is not claimed as released.

## 7. Known limitations

- No runtime validation in QEMU or on real hardware; marker emission is
  untested at runtime.
- No `grub.cfg` or ISO generation scripts exist yet because the required tools
  are absent; they must be added when tooling is available.
- `glacier-kernel` still builds an rlib alongside the binary; the rlib is an
  anchor only and is not linked into a C++ or other consumer.
- No destructor/exception-table setup; kernel is ring 0, single core, no
  floating-point/SIMD enablement beyond what boot leaves.
- Bootstrap identity map is 4 GiB fixed, supervisor/writable, with no NX or
  permission separation; intended to be replaced by Fusion 2.0.0 memory
  management.
- No stack-guard page, no guard against boot info above 4 GiB (the Multiboot2
  i386 path provides a 32-bit physical pointer), and no SMP handling.
- UEFI amd64 boot path is not implemented or claimed.
- License policy `GPL-3.0-only` remains pending explicit maintainer confirmation.

## 8. Next steps

1. With maintainer authorization, install/provide QEMU, GRUB 2 ISO tooling and
   `xorriso`; verify with `scripts/glacier.ps1 doctor -Boot`.
2. Add the GRUB config, ISO build and QEMU smoke/debug scripts, then execute
   `grub-file --is-x86-multiboot2` and the `qemu-minimal` boot profile with
   timeout handling and archived serial/debugcon logs.
3. Verify all expected markers and controlled idle/PIT behavior, fix any
   runtime defects found (on `aurora`, with regression tests), and update this
   report, `docs/testing/TEST_MATRIX.md` and
   `docs/requirements/TRACEABILITY.md`.
4. Only then mark Fusion 1.0.0 boot-validated and request release/tag
   authorization.
