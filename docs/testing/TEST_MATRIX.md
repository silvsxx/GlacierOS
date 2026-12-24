# Glacier Kernel — Test Matrix

- **Status:** Active matrix. Tests marked `NOT RUN` are planned/not yet
  executable. Only statuses backed by executed commands are listed as passed.
- **Status vocabulary:** `PASSED`, `FAILED`, `NOT RUN`, `BLOCKED` (with reason),
  `NOT APPLICABLE`.
- **Evidence base for Fusion 1.0.0:** `docs/releases/FUSION_1.0.0.md` §"Tests
  Executed" (from `scripts/glacier.ps1 verify`, log `build/reports/verify.log`,
  2026-12-23; kernel ELF SHA-256
  `947958B801E9F9FD8A5B5E4972781824927BE7B039D84772BFEB50A32ABB6FCE`).
  Epoch 0.0.0 evidence remains in `docs/releases/EPOCH_0.0.0.md`.
- **Host environment for executed checks:** Windows, Rust 1.95.0
  (`x86_64-unknown-none`), LLVM-MinGW clang 23.1.4, GNU Make 4.4.1, Git
  2.55.0.windows.3. QEMU 11.2.0 is installed at `C:\Program Files\qemu\` but
  off `PATH`; `grub-mkrescue`, `grub-file` and `xorriso` are missing (boot
  tests blocked; GRUB config/harness/validator prepared and host-tested).
- **Status note:** "PASSED (host)" means a host-side unit, build, or static
  inspection ran and passed; it does **not** satisfy any runtime/QEMU/boot
  requirement. Fusion 1.0.0 is incomplete until boot tests marked BLOCKED
  execute.

## Quality and release (`QA-*`)

| Test ID | Description | Component | Preconditions / Environment | Action / Command | Expected result | Status | Evidence |
|---|---|---|---|---|---|---|---|
| QA-001 | Format check | Workspace | Tools installed; host | `scripts/glacier.ps1 fmt-check` | No formatting diff | PASSED | FUSION_1.0.0 report; verify.log |
| QA-002 | Clippy/check | Workspace | Tools installed; host | `scripts/glacier.ps1 check` + `clippy` | No errors; warnings denied | PASSED | FUSION_1.0.0 report; verify.log |
| QA-003 | Host unit tests | glacier-boot, glacier-doctor, glacier-imagecheck, glacier-bootcheck | Tools installed; host | `scripts/glacier.ps1 test` | All unit tests pass (27 + 6 + 0 + 10) | PASSED | FUSION_1.0.0 report; verify.log |
| QA-004 | Freestanding build | glacier-kernel | Target `x86_64-unknown-none` | `scripts/glacier.ps1 build` | Linked ELF64 kernel image builds cleanly | PASSED (built; not booted) | FUSION_1.0.0 report; ELF 34,184 bytes; SHA-256 `947958B8...6FCE` |
| QA-005 | ELF inspection | Toolchain probes and kernel ELF | clang/readelf present | `scripts/glacier.ps1 probes` + `build` | Probes ELF64 self-contained; kernel ELF64 EXEC x86_64, required sections/symbols, no UND symbols, no relocations | PASSED (host) | FUSION_1.0.0 report; verify.log |
| QA-006 | GRUB validation | Boot image | `grub-file` installed; built kernel ELF | `grub-file --is-x86-multiboot2 ...` | Header recognized | QEMU-VALIDATED — GRUB 2 EFI (project-local pinned build) loads `/boot/glacier-kernel.elf` via `multiboot2`; real serial/debugcon logs | FUSION_1.0.0 report §3.1; `build/qemu/qemu-minimal/20261223-230434/run.json` |
| QA-007 | QEMU boot | Boot image | QEMU + GRUB/xorriso + ISO | QEMU profile `qemu-minimal` (`scripts/glacier.ps1 qemu`) | Boot log evidence | QEMU-VALIDATED — normal/exception/panic boots PASS in QEMU/OVMF UEFI + GRUB 2 EFI | FUSION_1.0.0 report §3; run dirs `20261223-230434` (normal), `20261223-225810` (exception), `20261223-225902` (panic) |
| QA-008 | QEMU timeout classification | Test harness | QEMU + ISO | Run `scripts/glacier.ps1 qemu -TimeoutSeconds ...` | Classified `TIMEOUT`, not success | PASSED — harness classifies timeout as failure, never success (timeout path exercised in audit; normal runs stop on evidence) | `scripts/glacier.ps1`; FUSION_1.0.0 report §3 |
| QA-009 | Dependency audit | Workspace | Host | Inspect Cargo.toml/lock, UPSTREAM_SOURCES | Zero third-party crates; provenance recorded | PASSED | FUSION_1.0.0 report; `UPSTREAM_SOURCES.md` |
| QA-010 | Git diff review | Repository | Git repo | `git status` / `git diff` review | No unexpected changes | PASSED | FUSION_1.0.0 report §Git |
| QA-011 | Secret scan | Repository | Git repo | Search for credentials/tokens/.env | No secrets committed | PASSED | FUSION_1.0.0 report §Security Notes |
| QA-012 | Reproducibility | Workspace | Clean host build | Two clean builds compared | Same outputs (policy defined) | NOT RUN (single build executed; policy to be defined) | — |
| QA-013 | Release notes | Release | Release exists | Review release docs | Correct notes | NOT APPLICABLE — no release/tag; `FUSION_1.0.0.md` is an incomplete-status report | FUSION_1.0.0 report |
| QA-014 | Version consistency | Workspace | Host | Compare Cargo.toml, workspace, docs, changelog | `1.0.0` consistent (in development, not released) | PASSED | FUSION_1.0.0 report; `VERSIONING.md` |
| QA-015 | Tag authorization | Git | Maintainer authorization | Tag creation | Tag only with authorization | NOT APPLICABLE (no tag created or authorized) | — |
| QA-016 | Boot library unit tests | glacier-boot (parser, CPU policy, ELF) | Host | `cargo test -p glacier-boot` | 27/27 tests pass | PASSED | FUSION_1.0.0 report §4 |
| QA-017 | Kernel image validation | glacier-imagecheck | Built kernel ELF | `cargo run -p glacier-imagecheck -- <ELF>` | ELF64 EXEC, load segments, Multiboot2 header offset/alignment/checksum valid | PASSED (host) | FUSION_1.0.0 report §4 |
| QA-018 | Entry/stub disassembly inspection | core/kernel assembly | LLVM `objdump`; built ELF | Disassemble `_start32`, `entry64`, ISR stubs/table, loaders | 32-bit entry and 64-bit code in intended modes; frame layout consistent | PASSED (static inspection); runtime NOT RUN | `build/reports/kernel-disasm.txt`, `kernel-entry32-disasm.txt` |
| QA-019 | Fusion release/versioning policy docs | docs/releases | Host | Review `FUSION_ROADMAP.md`, `VERSIONING.md`, `PATCH_POLICY.md` | Policies recorded, no auto tag | PASSED (docs) | `docs/releases/*` |
| QA-020 | Boot log validator tests | glacier-bootcheck | Host | `cargo test -p glacier-bootcheck` | Valid ordered markers/heartbeats pass; missing/out-of-order/fatal/bad-tick logs fail (10 tests) | PASSED (host) | `tools/glacier-bootcheck/src/lib.rs`; FUSION_1.0.0 report §4 |
| QA-021 | Boot command missing-tool behavior | ISO/QEMU scripts | Host tooling missing | `scripts/glacier.ps1 iso`; `scripts/glacier.ps1 qemu` | Fail honestly, create no ISO, do not claim boot | PASSED (expected failure: `iso` exit 1 missing `grub-mkrescue`/`grub-file`/`xorriso`; `qemu` exit 1 ISO not found) | FUSION_1.0.0 report §4 |

## Boot (`BOOT-*`) — Fusion 1.0.0 (host-validated where noted; runtime BLOCKED)

| Test ID | Scenario | Component | Preconditions / Environment | Action / Command | Expected result | Status | Evidence |
|---|---|---|---|---|---|---|---|
| BOOT-001 | GRUB finds image | GRUB/ISO | Test ISO built; QEMU | `scripts/glacier.ps1 qemu` | GRUB finds/loads ELF | QEMU-VALIDATED — GRUB 2 EFI found and loaded `/boot/glacier-kernel.elf`; `GLACIER_BOOTLOADER=GRUB 2.12-1ubuntu7` | FUSION_1.0.0 report §3.1; `build/qemu/qemu-minimal/20261223-230434/serial.log` |
| BOOT-002 | ELF valid | Kernel ELF | Built ELF + GRUB | Host `readelf`/imagecheck; QEMU boot | ELF64 EXEC x86_64, loadable segments valid; image loaded by GRUB | QEMU-VALIDATED — ELF loaded and executed by GRUB; kernel reached `GLACIER_BOOT_OK` | FUSION_1.0.0 report §3.1; `build/qemu/qemu-minimal/20261223-230434/` |
| BOOT-003 | Multiboot2 header valid | ELF/header | Built ELF | `glacier-imagecheck` + `glacier-boot::elf`; `grub-file` | Header detected and valid | PASSED (host checks: offset `0x1000`, len 24, aligned, checksum valid); `grub-file` BLOCKED | FUSION_1.0.0 report §4 |
| BOOT-004 | Header absent / corrupt | Build pipeline + parser | Host unit / negative fixture | `glacier-boot` ELF test; negative build fixture | Missing/corrupt header rejected | PASSED (host unit: `multiboot2_header_must_be_aligned_in_bounds_and_valid`); negative build fixture NOT RUN | `lib/glacier-boot/src/elf.rs` tests |
| BOOT-005 | Wrong entry magic | Entry code / parser | Host unit; QEMU/host runtime | `magic_and_pointer_validation`; synthetic entry state | Kernel rejects, controlled diagnostic/halt | PASSED (host unit `validate_boot_magic`); QEMU NOT RUN | `lib/glacier-boot/src/multiboot2.rs` tests |
| BOOT-006 | Boot info null | Parser | Host unit | Synthetic boot info | Controlled rejection | PASSED (host unit) | `magic_and_pointer_validation` |
| BOOT-007 | Truncated tag | Parser | Host unit | Synthetic boot info | Parser rejects | PASSED (host unit) | `tag_size_and_terminator_validation`, `total_size_errors` |
| BOOT-008 | Impossible tag size | Parser | Host unit | Synthetic boot info | Parser rejects (no overflow/loop) | PASSED (host unit) | `tag_size_and_terminator_validation`, `total_size_errors` |
| BOOT-009 | Unknown tag | Parser | Host unit | Synthetic boot info | Ignored/logged per spec | PASSED (host unit) | `unknown_tag_is_ignored_per_spec` |
| BOOT-010 | Missing terminator | Parser | Host unit | Synthetic boot info | Parser rejects | PASSED (host unit) | `tag_size_and_terminator_validation` |
| BOOT-011 | Empty memory map | Parser/boot | Host unit / QEMU | Synthetic/observed map | No usable RAM assumed; controlled result | PASSED (host unit parse/summarize empty map); QEMU NOT RUN | `empty_memory_map_is_parseable_but_has_no_usable_memory` |
| BOOT-012 | Optional module absent | Parser/boot | Host unit / QEMU | No modules; module validation test | Boot continues, modules counted correctly | PASSED (host unit parser); QEMU NOT RUN | `modules_are_validated_and_counted` |
| BOOT-013 | Framebuffer absent | Parser/boot | Host unit / QEMU serial-only | No fb; serial path | Parser accepts absence; serial works at runtime | PASSED (host parser/framebuffer validation); QEMU NOT RUN | `framebuffer_tag_is_validated`, `minimal_boot_info_parses` |
| BOOT-014 | Empty command line | Parser/boot | Host unit / QEMU | No cmdline; string tests | Documented defaults applied | PASSED (host parser); QEMU NOT RUN | `strings_are_bounded_and_utf8`, `minimal_boot_info_parses` |
| BOOT-015 | Misaligned boot info | Parser | Host unit | Synthetic misaligned ptr | Rejected | PASSED (host unit) | `magic_and_pointer_validation` |
| BOOT-016 | Inadequate stack | Entry setup | Static review / QEMU | Entry test | Fails before calling Rust (or static guarantee) | NOT RUN (static inspection only: 32 KiB boot stack + 8 KiB double-fault IST1 stack in `.bss`) | `core/kernel/src/asm.rs`, `arch.rs` |
| BOOT-017 | Missing required CPU feature | CPU init | Host unit / QEMU restricted CPU | Policy test; boot | Clear controlled rejection | PASSED (host unit `long_mode_is_required`); QEMU NOT RUN | `lib/glacier-boot/src/cpu.rs` tests |
| BOOT-018 | QEMU timeout | Harness | QEMU + ISO | Forced `-TimeoutSeconds` | Classified `TIMEOUT`, not success | NOT RUN — harness implemented; no ISO (`grub-mkrescue`/`xorriso` missing) | `scripts/glacier.ps1`; FUSION_1.0.0 report §4 |
| BOOT-019 | Triple fault | Harness/QEMU | Fault injection + ISO | QEMU `-no-reboot` run | Test fails, log preserved | BLOCKED — no ISO; harness classifies `EARLY_EXIT`/fatal markers as failure | `scripts/glacier.ps1`; FUSION_1.0.0 report §5 |
| BOOT-020 | Expected idle | Boot smoke | QEMU + ISO | Boot to `GLACIER_IDLE_BEGIN`/PIT markers and advancing heartbeat | Explicit success criterion met | QEMU-VALIDATED — `GLACIER_IDLE_BEGIN`, `GLACIER_PIT_OK ticks=10 hz=100`, advancing `GLACIER_HEARTBEAT ticks=110/210` | FUSION_1.0.0 report §3.1; `build/qemu/qemu-minimal/20261223-230434/serial.log` |

## CPU and exceptions (`CPU-*`) — Fusion 1.0.0 (runtime blocked on QEMU)

| Test ID | Scenario | Component | Preconditions / Environment | Action / Command | Expected result | Status | Evidence |
|---|---|---|---|---|---|---|---|
| CPU-001 | CPUID available | CPU init | Host unit / QEMU | Policy test; boot | Features recorded in log | PASSED (host policy tests); QEMU logging NOT RUN | `cpu.rs` tests; `FUSION_1.0.0.md` |
| CPU-002 | Required feature missing | CPU init | Host unit / QEMU restricted CPU | Policy test; boot | Clear controlled rejection | PASSED (host unit); QEMU NOT RUN | `long_mode_is_required`, `missing_extended_leaf_is_rejected_before_feature_checks` |
| CPU-003 | Optional feature missing | CPU init | Host unit / QEMU restricted CPU | Policy test; boot | Fallback works | PASSED (host unit optional features accepted); QEMU NOT RUN | `host_like_cpu_is_accepted`, `leaf_one_feature_bits_require_leaf_one` |
| CPU-004 | GDT loaded | GDT | QEMU | Boot/self-check | State validated | QEMU-VALIDATED — `GLACIER_GDT_OK code=0x08 data=0x10 tss=0x18 ist1=double-fault` | FUSION_1.0.0 report §3.1; `build/qemu/qemu-minimal/20261223-230434/serial.log` |
| CPU-005 | IDT loaded | IDT | QEMU | Boot/self-check | Vectors installed | QEMU-VALIDATED — `GLACIER_IDT_OK vectors=0..47 double_fault_ist=1` | FUSION_1.0.0 report §3.1; `build/qemu/qemu-minimal/20261223-230434/serial.log` |
| CPU-006 | Controlled breakpoint | Exceptions | QEMU test build | `int3` test | Handler logs context | QEMU-VALIDATED — `GLACIER_SELFTEST_EXCEPTION_OK vector=3 name=breakpoint ... RETURNED vector=3` | FUSION_1.0.0 report §3.1; `build/qemu/qemu-minimal/20261223-230434/serial.log` |
| CPU-007 | Invalid opcode test | Exceptions | QEMU test build | `ud2` test | Exception recognized/diagnosed | QEMU-VALIDATED — fault-exception boot: `GLACIER_EXCEPTION vector=6 name=invalid-opcode error=0x0 rip=... cs=0x8 rflags=0x2 cr2=0x0` | FUSION_1.0.0 report §3.2; `build/qemu/qemu-minimal/20261223-225810/serial.log` |
| CPU-008 | Page fault test | Exceptions | QEMU test build | Unmapped access | Error code interpreted | NOT RUN (CR2/error code logging implemented; unmapped-access fault not yet injected) | `arch.rs` |
| CPU-009 | Missing handler | Exceptions | QEMU test build | Unhandled vector | Fatal policy/diagnostic | NOT RUN (vectors 0..47 populated; unhandled-vector behavior not yet injected) | `arch.rs` |
| CPU-010 | Exception stack | Exceptions | QEMU test build | Fault test | Context preserved | NOT RUN (frame save/restore and 16-byte call alignment implemented; static inspection only) | `asm.rs`, `arch.rs` |
| CPU-011 | TSS configured | TSS | QEMU | Boot/self-check | Fields validated | QEMU-VALIDATED — TSS descriptor with IST1 present in GDT (`GLACIER_GDT_OK ... tss=0x18 ist1=double-fault`) | FUSION_1.0.0 report §3.1; `build/qemu/qemu-minimal/20261223-230434/serial.log` |
| CPU-012 | Invalid selectors | GDT | QEMU test build | Load invalid selector | Controlled failure | NOT RUN | — |
| CPU-013 | Panic in early boot | Panic path | QEMU test build | Trigger panic | Minimal diagnostic | QEMU-VALIDATED — fault-panic boot: `GLACIER_PANIC panicked at ... glacier panic selftest` | FUSION_1.0.0 report §3.3; `build/qemu/qemu-minimal/20261223-225902/serial.log` |
| CPU-014 | Recursive panic | Panic path | QEMU test build | Recursive fault | No infinite loop | NOT RUN | — |
| CPU-015 | NX detected before use | CPU init | Host unit / QEMU | Boot | NX capability logged/used only if present | NOT RUN (optional feature reporting implemented; bootstrap map has no NX) | `cpu.rs`, `arch.rs` |

## Memory (`MM-*`) — Fusion 2.0.0 (only parser/summary pieces in Fusion 1.0.0)

| Test ID | Scenario | Component | Preconditions / Environment | Action / Command | Expected result | Status | Evidence |
|---|---|---|---|---|---|---|---|
| MM-001 | Normal memory map | Boot memory | Host unit | Normalize synthetic map | Regions normalized | PASSED (host summary/normalization test only; no allocator) | `memory_map_parses_and_normalizes`, `FUSION_1.0.0.md` |
| MM-002 | Reserved region | PMM | Host unit | Allocate over reserved | Never allocated | NOT RUN | — |
| MM-003 | Kernel region | Boot memory/PMM | Host unit/QEMU | Normalize map incl. kernel | Remains reserved | NOT RUN | — |
| MM-004 | Module region | Boot memory/PMM | Host unit | Module range reserved | Reserved while used | NOT RUN | — |
| MM-005 | Overlapping regions | Boot memory | Host unit | Overlap fixture | Deterministic handling | NOT RUN | — |
| MM-006 | Frame allocation | PMM | Host/QEMU | Allocate frame | Valid aligned frame | NOT RUN | — |
| MM-007 | Frame free | PMM | Host/QEMU | Free frame | Returns to pool | NOT RUN | — |
| MM-008 | Double free | PMM | Instrumented test | Free twice | Detected/rejected | NOT RUN | — |
| MM-009 | Free reserved frame | PMM | Host/QEMU | Free reserved | Rejected | NOT RUN | — |
| MM-010 | Out of memory | PMM | Exhaustion test | Allocate until OOM | Predictable error | NOT RUN | — |
| MM-011 | Page mapped | VMM | QEMU | Map + access | Correct translation | NOT RUN | — |
| MM-012 | Page unmapped | VMM | QEMU | Unmap + access | Expected fault | NOT RUN | — |
| MM-013 | Read-only page | VMM | QEMU | Write to RO page | Fault | NOT RUN | — |
| MM-014 | NX page | VMM | QEMU | Execute NX page | Fault | NOT RUN | — |
| MM-015 | Kernel/user boundary | VMM | QEMU (Epoch 0.8.0) | User access kernel page | Denied/fault | NOT RUN | — |
| MM-016 | Non-canonical address | VMM | Host unit/QEMU | Validation call | Rejected | NOT RUN | — |
| MM-017 | TLB invalidation | VMM | QEMU | Remap + access | New mapping observed | NOT RUN | — |
| MM-018 | Heap alignment | Heap | Host/QEMU | Aligned allocations | Correct alignment | NOT RUN | — |
| MM-019 | Heap exhaustion | Heap | Host/QEMU | Exhaust heap | OOM handled | NOT RUN | — |
| MM-020 | Allocation overflow | Heap/VMM | Host unit | Huge/overflow size | Rejected | NOT RUN | — |
| MM-021 | Guard page | VMM | QEMU | Access guard page | Fault detected | NOT RUN | — |
| MM-022 | DMA buffer limits | DMA | QEMU (Epoch 0.9.0) | Allocate/check buffer | Alignment/limits respected | NOT RUN | — |
| MM-023 | Cache attributes | VMM/HAL | QEMU | Map device vs RAM | Policy applied | NOT RUN | — |
| MM-024 | Page-table alloc failure | VMM | Host/QEMU fault injection | Fail mid-map | No partial mapping; rollback | NOT RUN | — |

## Interrupts and timers (`IRQ-*`, `TIME-*`) — Fusion 1.0.0 baseline (runtime blocked on QEMU)

| Test ID | Scenario | Component | Preconditions / Environment | Action / Command | Expected result | Status | Evidence |
|---|---|---|---|---|---|---|---|
| IRQ-001 | Timer IRQ | Interrupts | QEMU | Boot | Event received | QEMU-VALIDATED — PIT ticks observed (`GLACIER_PIT_OK ticks=10 hz=100`, advancing heartbeats); IRQ0 unmasked and EOI sent | FUSION_1.0.0 report §3.1; `build/qemu/qemu-minimal/20261223-230434/serial.log` |
| IRQ-002 | EOI | Interrupt controller | QEMU | Timer ticks | Controller finalized | QEMU-VALIDATED — advancing PIT heartbeats across multiple ticks confirm EOI finalization | FUSION_1.0.0 report §3.1; `build/qemu/qemu-minimal/20261223-230434/serial.log` |
| IRQ-003 | IRQ masked | Interrupt controller | QEMU | Mask + trigger | Handler not executed | NOT RUN | — |
| IRQ-004 | IRQ unmasked | Interrupt controller | QEMU | Unmask + trigger | Handler executes | NOT RUN | — |
| IRQ-005 | IRQ without handler | IRQ dispatch | QEMU | Trigger unhandled IRQ | Controlled diagnostic | NOT RUN | — |
| IRQ-006 | Spurious IRQ | IRQ dispatch | QEMU | Spurious test | Handled per policy | NOT RUN | — |
| IRQ-007 | Interrupts disabled | CPU state | QEMU | Check state | Respected | NOT RUN | — |
| IRQ-008 | Nested interrupt | IRQ policy | QEMU | Nested scenario | Policy respected | NOT RUN | — |
| IRQ-009 | Long handler | Instrumentation | QEMU | Handler latency test | Delay detected/instrumented | NOT RUN | — |
| TIME-001 | Monotonic clock | Time | QEMU | Repeated reads | Never decreases | QEMU-VALIDATED — advancing PIT ticks/heartbeats (`ticks=110`, `ticks=210`) show monotonic progression | FUSION_1.0.0 report §3.1; `build/qemu/qemu-minimal/20261223-230434/serial.log` |
| TIME-002 | Periodic timer | Timer | QEMU | Sample intervals | Observable intervals | QEMU-VALIDATED — PIT at 100 Hz (`GLACIER_PIT_OK ticks=10 hz=100`) | FUSION_1.0.0 report §3.1; `build/qemu/qemu-minimal/20261223-230434/serial.log` |
| TIME-003 | Counter overflow | Time | Host/QEMU | Wrap test/unit | Wraparound handled | NOT RUN | — |
| TIME-004 | Timer fallback | Timer | QEMU restricted | Disable primary source | Alternative used (or documented absence) | NOT RUN | — |
| TIME-005 | CPU migration | Time | QEMU SMP (0.7.0) | Cross-CPU reads | No unexpected regression | NOT RUN | — |
| TIME-006 | Busy load | Time | QEMU | Under load | Time measurable | NOT RUN | — |

## Scheduler and SMP (`SCH-*`, `SMP-*`) — Fusion 3.0.0

| Test ID | Scenario | Component | Preconditions / Environment | Action / Command | Expected result | Status | Evidence |
|---|---|---|---|---|---|---|---|
| SCH-001 | First thread | Scheduler | QEMU | Create/run thread | Executes | NOT RUN | — |
| SCH-002 | Two threads | Scheduler | QEMU | Run two threads | Both progress | NOT RUN | — |
| SCH-003 | Yield | Scheduler | QEMU | Yield test | Switch per policy | NOT RUN | — |
| SCH-004 | Sleep | Scheduler | QEMU | Sleep call | Thread blocks | NOT RUN | — |
| SCH-005 | Wakeup | Scheduler | QEMU | Wake sleeping thread | Returns to queue | NOT RUN | — |
| SCH-006 | Thread exit | Threads | QEMU | Exit thread | Resources freed | NOT RUN | — |
| SCH-007 | OOM on create | Threads | QEMU/fault injection | Exhaust memory | Consistent state | NOT RUN | — |
| SCH-008 | Terminate blocked thread | Threads | QEMU | Terminate blocked | Cleanup correct | NOT RUN | — |
| SCH-009 | Preemption | Scheduler | QEMU | CPU-bound threads | Quantum respected | NOT RUN | — |
| SCH-010 | Starvation | Scheduler | QEMU | Mixed load | Metric observed | NOT RUN | — |
| SCH-011 | Affinity | Scheduler | QEMU SMP | Pin thread | Target CPU respected | NOT RUN | — |
| SCH-012 | Idle fallback | Scheduler | QEMU | No runnable threads | CPU enters valid idle | NOT RUN | — |
| SMP-001 | One CPU (UP) | SMP | QEMU 1 vCPU | Boot/run | UP path works | NOT RUN | — |
| SMP-002 | Two CPUs | SMP | QEMU 2 vCPU | Boot | AP initialized | NOT RUN | — |
| SMP-003 | Many vCPUs | SMP | QEMU 4 vCPU | Boot | All supported CPUs appear | NOT RUN | — |
| SMP-004 | AP startup failure | SMP | QEMU fault injection | AP fails | Isolated, logged | NOT RUN | — |
| SMP-005 | Per-CPU data | Per-CPU | QEMU 2 vCPU | Write/read per CPU | Independent values | NOT RUN | — |
| SMP-006 | Lock contention | Sync | QEMU SMP | Contended lock test | No corruption | NOT RUN | — |
| SMP-007 | TLB shootdown | VMM/SMP | QEMU SMP | Remap across CPUs | All CPUs observe update | NOT RUN | — |
| SMP-008 | Affinity | SMP | QEMU SMP | Pin workload | Execution per policy | NOT RUN | — |
| SMP-009 | Concurrent allocation | PMM/SMP | QEMU SMP | Parallel alloc/free | Invariants hold | NOT RUN | — |
| SMP-010 | Panic on AP | Panic | QEMU SMP | Panic on AP | Global panic policy | NOT RUN | — |

## Devices, drivers, PCI (`DEV-*`, `PCI-*`) — Fusion 4.0.0

| Test ID | Scenario | Component | Preconditions / Environment | Action / Command | Expected result | Status | Evidence |
|---|---|---|---|---|---|---|---|
| DEV-001 | Device registration | Device model | Host unit/QEMU | Register device | Registered | NOT RUN | — |
| DEV-002 | Duplicate registration | Device model | Host unit | Register twice | Rejected | NOT RUN | — |
| DEV-003 | Bus registration | Bus framework | Host unit | Register bus | Available | NOT RUN | — |
| DEV-004 | Driver registration | Driver framework | Host unit | Register driver | Available | NOT RUN | — |
| DEV-005 | Matching positive | Matching | Host unit | Compatible device+driver | Driver candidate selected | NOT RUN | — |
| DEV-006 | Matching negative | Matching | Host unit | Incompatible IDs | No binding | NOT RUN | — |
| DEV-007 | Probe success | Driver lifecycle | Host unit/QEMU test driver | Probe | Device active | NOT RUN | — |
| DEV-008 | Probe failure | Driver lifecycle | Host unit | Probe returns error | Resources cleaned | NOT RUN | — |
| DEV-009 | Partial probe failure | Driver lifecycle | Host unit | Probe fails after partial acquire | Full rollback | NOT RUN | — |
| DEV-010 | Remove | Driver lifecycle | Host unit | Remove active device | Resource released | NOT RUN | — |
| DEV-011 | Remove twice | Driver lifecycle | Host unit | Second remove | Rejected/safe | NOT RUN | — |
| DEV-012 | Resource conflict | Resource manager | Host unit | Double grant | Conflict reported | NOT RUN | — |
| DEV-013 | Unknown device | Device model | Host unit/QEMU | Register unmatched device | Registered without driver | NOT RUN | — |
| DEV-014 | Unknown class | Device model | Host unit | Register unknown class | Generic fallback | NOT RUN | — |
| DEV-015 | Driver API mismatch | Driver framework | Host unit | Register wrong version | Rejected | NOT RUN | — |
| PCI-001 | Single function | PCI | QEMU | Enumerate | Device found | NOT RUN | — |
| PCI-002 | Multifunction | PCI | QEMU config | Enumerate | All functions found | NOT RUN | — |
| PCI-003 | Bridge | PCI | QEMU with bridge | Enumerate hierarchy | Subordinate bus walked | NOT RUN | — |
| PCI-004 | Unknown vendor | PCI | QEMU/synthetic | Enumerate | IDs preserved | NOT RUN | — |
| PCI-005 | BAR absent | PCI | QEMU/synthetic | Inspect BAR | No improper mapping | NOT RUN | — |
| PCI-006 | 64-bit BAR | PCI | QEMU/synthetic | Size/decode 64-bit BAR | Correct decoding | NOT RUN | — |
| PCI-007 | BAR conflict | Resource manager | Host unit | Conflicting BARs | Resource not granted | NOT RUN | — |
| PCI-008 | Invalid config read | PCI | QEMU/synthetic | Bad read | Error logged | NOT RUN | — |

## Processes, ELF and syscalls (`PROC-*`, `SYS-*`) — Fusion 4.0.0

| Test ID | Scenario | Component | Preconditions / Environment | Action / Command | Expected result | Status | Evidence |
|---|---|---|---|---|---|---|---|
| PROC-001 | Create process | Process | QEMU | Create | Valid state | NOT RUN | — |
| PROC-002 | Valid ELF | ELF loader | Host unit/QEMU | Load valid ELF | Image loaded | NOT RUN | — |
| PROC-003 | Truncated ELF | ELF loader | Host unit | Truncated fixture | Rejected | NOT RUN | — |
| PROC-004 | Wrong-architecture ELF | ELF loader | Host unit | Wrong machine field | Rejected | NOT RUN | — |
| PROC-005 | Invalid entry point | ELF loader | Host unit | Bad entry fixture | Rejected | NOT RUN | — |
| PROC-006 | Segment overlap | ELF loader | Host unit | Overlapping segments | Rejected or explicit policy | NOT RUN | — |
| PROC-007 | Initial arguments | Process | QEMU | Launch with args | Initial stack correct | NOT RUN | — |
| SYS-001 | Valid syscall | Syscall | QEMU Ring 3 test | Call known syscall | Expected result | NOT RUN | — |
| SYS-002 | Unknown syscall | Syscall | QEMU Ring 3 test | Unknown number | Defined error | NOT RUN | — |
| SYS-003 | Invalid pointer | Syscall | QEMU Ring 3 test | Null/unmapped ptr | Rejected | NOT RUN | — |
| SYS-004 | Buffer crosses page | Syscall | QEMU Ring 3 test | Cross-page buffer | Validated | NOT RUN | — |
| SYS-005 | Oversized length | Syscall | QEMU Ring 3 test | Huge length | Rejected | NOT RUN | — |
| SYS-006 | Privileged action | Syscall | QEMU Ring 3 test | Attempt privilege op | Blocked | NOT RUN | — |
| SYS-007 | Kernel access attempt | Isolation | QEMU Ring 3 test | Read kernel page | Controlled fault/denial | NOT RUN | — |
| SYS-008 | Process exit | Process | QEMU | Exit | Resources freed | NOT RUN | — |

## Block I/O (`BLK-*`) — Fusion 4.0.0 / 5.0.0

| Test ID | Scenario | Component | Preconditions / Environment | Action / Command | Expected result | Status | Evidence |
|---|---|---|---|---|---|---|---|
| BLK-001 | Detect block device | Block layer | QEMU | Enumerate | Capacity reported | NOT RUN | — |
| BLK-002 | Read valid sector | Block layer | QEMU | Read | Data returned | NOT RUN | — |
| BLK-003 | Write valid sector | Block layer | QEMU | Write + read back | Data persisted on test device | NOT RUN | — |
| BLK-004 | Request beyond capacity | Block layer | Host unit/QEMU | Out-of-range read | Rejected | NOT RUN | — |
| BLK-005 | Offset overflow | Block layer | Host unit | Overflowing offset+len | Rejected | NOT RUN | — |
| BLK-006 | Read-only device | Block layer | QEMU/host unit | Write attempt | Blocked | NOT RUN | — |
| BLK-007 | Timeout | Block layer | QEMU/fault injection | Stall device | Timeout error | NOT RUN | — |
| BLK-008 | Device error | Block layer | QEMU/fault injection | Inject error | Propagated | NOT RUN | — |
| BLK-009 | Flush | Block layer | QEMU | Flush | Documented semantics | NOT RUN | — |
| BLK-010 | Buffer lifetime | Block layer/DMA | Review/QEMU | Async request test | No use-after-free | NOT RUN | — |

## Notes

- Rows `BLOCKED`/`NOT RUN` are not failures of the host-side Fusion 1.0.0
  work: runtime rows require missing GRUB/xorriso tooling (QEMU 11.2.0 is
  present off `PATH`; no ISO can be built yet) and most remaining rows belong
  to later Fusion milestones.
- Host-side `PASSED` results for parser, policy, build, ELF and static
  disassembly checks do not satisfy boot/runtime acceptance; Fusion 1.0.0 is
  incomplete until the blocked QEMU/GRUB tests execute and pass.
- When a row moves to `PASSED`/`FAILED`, update the Evidence column with the
  exact report/commit/log path, and keep old evidence for prior versions.
