# Fusion 1.0.0 — Boot & CPU Foundation (Report)

**Status: INCOMPLETE — BLOCKED on real QEMU/GRUB boot validation.**
Host-side implementation, build, ELF/Multiboot2 validation, unit tests, GRUB
config, ISO/QEMU harness and boot-log validator pass host-side checks; no boot
claim is made because `grub-mkrescue`, `grub-file` and `xorriso` are not
installed/on `PATH`. QEMU 11.2.0 was found at `C:\Program Files\qemu\` (not on
`PATH`), but a direct `-kernel` launch cannot load a Multiboot2 ELF, so the GRUB
2 ISO path remains required and no serial/debugcon boot log has been produced.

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

### 3.4 Tooling, boot configuration and harness

- `scripts/glacier.ps1`: `verify` now runs doctor, fmt-check, check (glacier-boot,
  glacier-doctor, glacier-imagecheck, glacier-bootcheck, kernel target), clippy
  `-D warnings`, host tests for `glacier-boot`, `glacier-doctor`,
  `glacier-imagecheck` and `glacier-bootcheck`, release builds of host tools and
  the kernel ELF, ELF inspection (`readelf -h`, `-SW`, `-sW`, `-rW`),
  `glacier-imagecheck`, and the freestanding C++20/asm probes. ASCII-only and
  PowerShell 5.1 compatible.
- `boot/grub/grub.cfg`: GRUB 2 test configuration (`timeout=0`, default entry
  loading `/boot/glacier-kernel.elf` with `multiboot2`); authored but not yet
  executed because GRUB/xorriso are missing.
- `scripts/glacier.ps1 iso`: prepares `build/iso/root/` (config + kernel ELF),
  runs `grub-file --is-x86-multiboot2` and `grub-mkrescue`. On this host it
  fails honestly (exit 1, no ISO created) listing the missing tools.
- `scripts/glacier.ps1 qemu` / `qemu-debug`: QEMU harness with profiles
  `qemu-minimal` (q35, `qemu64`, 1 vCPU, 256 MiB, TCG) and `qemu-debug` (adds
  `-s` GDB stub), timeout handling, serial/debugcon capture, log validation and
  result classification (`PASS`, `TIMEOUT`, `EARLY_EXIT`, `KERNEL_FAILURE`,
  `BOOTCHECK_FAILED`) recorded with command/hashes in
  `build/qemu/<profile>/<timestamp>/run.json`. It accepts `-QemuPath` or
  `GLACIER_QEMU` when QEMU is not on `PATH`.
- `tools/glacier-bootcheck`: host validator for serial/debugcon logs; requires
  the banner, all Fusion 1.0.0 markers in order (including
  `GLACIER_PIT_OK ticks=... hz=100` with `ticks >= 10`), at least one advancing
  `GLACIER_HEARTBEAT ticks=...` at `>= 100`, presence of the debugcon mirror,
  and absence of fatal markers; 10 host unit tests.
- `Makefile`: delegates all working targets to `scripts/glacier.ps1`; `iso`,
  `qemu`, `qemu-debug` make targets remain absent per ADR-0004 until boot
  tooling actually works, even though the script commands exist and fail
  honestly while tools are missing.
- `tools/glacier-doctor`: messages updated for Fusion 1.0.0; `--boot` still
  fails while the four boot tools are missing from `PATH` (including
  `qemu-system-x86_64`, which exists off `PATH` on this host).

### 3.5 Memory scope statement

Only temporary bootstrap page tables exist: an identity map of the low 4 GiB
using 2 MiB pages (supervisor, writable) so the kernel can run in long mode and
read boot info below 4 GiB. There is **no** physical memory manager, virtual
memory manager, heap allocator, DMA API, or fake memory subsystem in Fusion
1.0.0.

## 4. Tests executed

Host environment: Windows, PowerShell 5.1, Rust 1.95.0 pinned
(`rustc 1.95.0 (59807616e 2026-04-14)`, `cargo 1.95.0`), LLVM-MinGW clang
23.1.4, GNU Make 4.4.1, Git 2.55.0.windows.3. QEMU 11.2.0 exists at
`C:\Program Files\qemu\` but is not on `PATH`; `grub-mkrescue`, `grub-file` and
`xorriso` are absent. WSL cannot start (virtualization disabled).

| Check | Command | Result |
|---|---|---|
| Toolchain doctor | `cargo run --quiet -p glacier-doctor` | PASS — 8 required checks pass, 4 boot tools missing from `PATH`, exit 0 |
| Toolchain doctor (strict boot) | `cargo run --quiet -p glacier-doctor -- --boot` | EXPECTED FAIL (exit 1) — missing `qemu-system-x86_64` (off `PATH`), `grub-mkrescue`, `grub-file`, `xorriso` |
| Format | `cargo fmt --all -- --check` | PASS |
| Check | `cargo check` for boot library, host tools, kernel target | PASS |
| Clippy | `cargo clippy ... -- -D warnings` (host tools/library and kernel) | PASS, no warnings |
| Boot library unit tests | `cargo test -p glacier-boot` | PASS — **27 passed, 0 failed** |
| Doctor unit tests | `cargo test -p glacier-doctor` | PASS — **6 passed, 0 failed** |
| Image checker tests | `cargo test -p glacier-imagecheck` | PASS — 0 tests (binary validated directly) |
| Boot log validator tests | `cargo test -p glacier-bootcheck` | PASS — **10 passed, 0 failed** |
| Kernel release build | `cargo build -p glacier-kernel --target x86_64-unknown-none --release` | PASS, no warnings |
| ELF/symbol/relocation audit | `readelf -h/-SW/-lW/-sW/-rW` in `verify` | PASS — ELF64 EXEC x86_64, required symbols, no undefined symbols, no relocations |
| Image validation | `cargo run --quiet -p glacier-imagecheck -- build/cargo/x86_64-unknown-none/release/glacier-kernel` | PASS — see output below |
| Toolchain probes | `scripts/glacier.ps1 probes` | PASS — ELF64 x86-64 self-contained C++20 and asm probe objects |
| Full host verification | `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/glacier.ps1 verify` | **PASSED (host-side only)** — log `build/reports/verify.log` |
| ISO build blocked check | `scripts/glacier.ps1 iso` | EXPECTED FAIL (exit 1) — `ISO build BLOCKED: missing boot tool(s): grub-mkrescue, grub-file, xorriso. No ISO was created.` |
| QEMU harness blocked check | `scripts/glacier.ps1 qemu -QemuPath "C:\Program Files\qemu\qemu-system-x86_64.exe"` | EXPECTED FAIL (exit 1) — test ISO not found; QEMU not started; no boot claim |
| Boot log validator CLI self-test | `cargo run --quiet -p glacier-bootcheck -- --serial <synthetic>` | PASS — valid synthetic log exit 0; incomplete log exit 1 (diagnostic only, not boot evidence) |
| QEMU direct `-kernel` attempt | `qemu-system-x86_64 -kernel build/.../glacier-kernel ...` | FAILED (exit 1) — `Error loading uncompressed kernel without PVH ELF Note`; QEMU x86 does not load Multiboot2 ELF via `-kernel`; **not boot evidence** |
| `grub-file --is-x86-multiboot2` | — | **BLOCKED** — `grub-file` not installed |
| QEMU boot smoke (`BOOT-*`, `CPU-*`, `IRQ-*`, `TIME-*`) | `scripts/glacier.ps1 qemu` | **BLOCKED** — no ISO (`grub-mkrescue`/`xorriso` missing); harness not yet executed |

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

## 5. Missing boot dependencies and environment status (blocker)

The following was probed on the development host on 2026-12-23:

- `qemu-system-x86_64` and `qemu-img` 11.2.0 **are installed** at
  `C:\Program Files\qemu\` but are not on `PATH`. `glacier-doctor` reports
  `qemu-system-x86_64` missing by design (it checks `PATH`); the QEMU harness
  accepts `-QemuPath <path>` or `GLACIER_QEMU` so no machine-wide `PATH` change
  is required for QEMU itself. A direct `-kernel` attempt failed with
  `Error loading uncompressed kernel without PVH ELF Note` (not a valid
  Multiboot2 boot path; no evidence).
- `grub-mkrescue`, `grub-file` — **not installed / not on `PATH`**; no GRUB
  ISO or `grub-file` validation is possible yet;
- `xorriso` — **not installed / not on `PATH`**; ISO 9660 backend for
  `grub-mkrescue`;
- `mcopy`, `mformat` (mtools) — absent as well (optional; recorded for
  completeness);
- MSYS2 is present; its repository lists `msys/xorriso` 1.5.8.2-1 and `mtools`
  variants as available (not installed), but has no GRUB package in the audited
  repositories;
- WSL Ubuntu 24.04 is registered but cannot start because virtualization is not
  enabled on this host (`ERROR_INVALID_HANDLE` / WSL2 virtualization error);
  enabling it requires administrator privileges and a reboot, which was not
  attempted.

No software was installed and no machine-wide configuration (including `PATH`)
was modified, because installation was not authorized. `scripts/glacier.ps1
doctor -Boot` fails with the four tools missing from `PATH` by design. The
host-side `boot/grub/grub.cfg`, `scripts/glacier.ps1 iso`, `qemu`, `qemu-debug`
and `tools/glacier-bootcheck` are implemented and the non-ISO parts are
host-tested; setup instructions are in `docs/boot/GRUB_MULTIBOOT2.md` §8.
Installing GRUB 2 ISO tooling + `xorriso` (or enabling a Linux environment with
them) requires explicit maintainer authorization.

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
- [x] Host-side boot infrastructure prepared: `boot/grub/grub.cfg`, ISO build
      command, QEMU profiles/harness with timeout/classification, and
      `glacier-bootcheck` log validator (10/10 host unit tests).
- [ ] **QEMU/GRUB boot validation executed with serial/debugcon logs showing
      boot-info validation, CPU/GDT/IDT/PIC/PIT success, controlled idle and
      PIT ticks.** — **BLOCKED** (GRUB/xorriso missing; no ISO; QEMU present off
      `PATH` but direct `-kernel` is not a Multiboot2 path; harness unexecuted).
- [ ] `grub-file --is-x86-multiboot2` validation. — **BLOCKED** (tool missing).
- [ ] Release/tag authorization. — Not requested; no tag created.

Fusion 1.0.0 is therefore **not complete** and is not claimed as released.

## 7. Known limitations

- No runtime validation in QEMU or on real hardware; marker emission is
  untested at runtime. The QEMU harness and ISO build command exist but have
  never completed against a real ISO because GRUB/xorriso are missing.
- QEMU 11.2.0 is present only off `PATH`; `doctor -Boot` still reports it
  missing unless the user adds it to `PATH` or the harness receives
  `-QemuPath`/`GLACIER_QEMU`.
- WSL/Linux ISO build alternative is blocked on host virtualization being
  disabled; Windows-native GRUB 2 tooling is not available in MSYS2 packages
  and would require an external build/trusted binaries (not installed).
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

1. With maintainer authorization, provide GRUB 2 ISO tooling
   (`grub-mkrescue`, `grub-file`) and `xorriso` (and optionally mtools); use the
   existing QEMU 11.2.0 via `-QemuPath`/`GLACIER_QEMU` or add it to `PATH`, and
   verify with `scripts/glacier.ps1 doctor -Boot`. Setup options are recorded in
   `docs/boot/GRUB_MULTIBOOT2.md` §8; nothing was installed during the audit.
2. Execute `scripts/glacier.ps1 iso` (stages the config/ELF, runs `grub-file
   --is-x86-multiboot2` and `grub-mkrescue`) and then
   `scripts/glacier.ps1 qemu -QemuPath "C:\Program Files\qemu\qemu-system-x86_64.exe"`,
   inspecting `build/qemu/<profile>/<timestamp>/run.json`, `serial.log`,
   `debugcon.log` and `bootcheck.log`.
3. Verify all expected markers and controlled idle/PIT behavior, fix any
   runtime defects found (on `aurora`, with regression tests), and update this
   report, `docs/testing/TEST_MATRIX.md` and
   `docs/requirements/TRACEABILITY.md`.
4. Only then mark Fusion 1.0.0 boot-validated and request release/tag
   authorization.
