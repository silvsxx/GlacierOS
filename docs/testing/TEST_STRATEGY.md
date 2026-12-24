# Glacier Kernel — Test Strategy

- **Status:** Established in Epoch 0.0.0; host pipeline operational for Fusion
  1.0.0 (boot library, image checker, linked kernel ELF); QEMU boot layer
  implemented as planned profiles only — **BLOCKED** on missing GRUB/xorriso (QEMU 11.2.0 present off `PATH`)
  tooling
- **Related:** `TEST_MATRIX.md`, `TRACEABILITY.md` (in `docs/requirements/`),
  `docs/architecture/BUILD_SYSTEM.md`, `docs/releases/FUSION_1.0.0.md`,
  `ROADMAP.md`

## 1. Principles

- A test result is only claimed after the command was executed and the result
  recorded. No fabricated results, no skipped-but-reported-as-passed.
- **QEMU is not physical hardware.** QEMU evidence supports at most
  `QEMU-VALIDATED`; `HARDWARE-VALIDATED` requires identified real equipment,
  firmware, logs, kernel hash and configuration (separate post-1.0.0 campaign).
- A successful compilation proves buildability only — never runtime behavior.
- Device detection proves discovery only — never a functional driver.
- Timeout, panic, triple fault and "QEMU window is open" are **not success**.
  Each run is classified explicitly (pass / timeout / panic / triple fault /
  build failure / blocked tool).
- Tests must be deterministic and reproducible; evidence records toolchain,
  commands and artifact hashes when available.

## 2. Validation layers

| Layer | Purpose | Fusion available | Current state |
|---|---|---|---|
| Host unit tests | Pure logic runnable with `std` on the host: parsers, alignment/range math, memory-map normalization, device matching, ELF validation helpers, toolchain verifier logic — never importing `std` into kernel crates | pre-Fusion (tooling); Fusion 1.0.0 (boot logic) | Operational: `glacier-boot` 27 tests, `glacier-doctor` 6 tests, `glacier-imagecheck` 0 tests (CLI exercised by `build`) |
| Freestanding checks | Compile kernel crate for `x86_64-unknown-none`; inspect linked ELF sections/symbols/entry; verify Multiboot2 header; no hosted runtime symbols | pre-Fusion (probes); Fusion 1.0.0 (kernel ELF) | Linked kernel ELF (`glacier-kernel`, 34,184 bytes) built; `readelf` audit and `glacier-imagecheck` pass; C++20/asm probes inspected; no GRUB/QEMU boot yet |
| QEMU integration | Boot via GRUB ISO, serial/debugcon log capture, timer/exception/memory/device behavior, SMP vCPUs, memory sizes | Fusion 1.0.0+ | **BLOCKED** — GRUB/xorriso missing (no ISO); QEMU 11.2.0 present off `PATH`; GRUB config, QEMU harness and boot-log validator prepared and host-tested |
| Physical hardware | Real machine validation, part of a separate post-1.0.0 campaign | Post-1.0.0 | Not applicable / none claimed |

## 3. Host pipeline (current)

`scripts/glacier.ps1 verify` (or `make verify`) runs, failing fast and logging
to `build/reports/verify.log`:

1. `doctor` — toolchain/target/boot-tool availability check (`glacier-doctor`);
2. `fmt-check` — `cargo fmt --all -- --check`;
3. `check` — `cargo check` for `glacier-boot`, `glacier-doctor`,
   `glacier-imagecheck` and `glacier-kernel` (`--target x86_64-unknown-none`);
4. `clippy` — clippy with `-D warnings` for all workspace members;
5. `test` — host unit tests (`glacier-boot`, `glacier-doctor`,
   `glacier-imagecheck`, `glacier-bootcheck`);
6. `build` — release build of host tools and kernel binary/ELF; `readelf`
   audit of ELF type/machine/entry/sections/symbols/relocations and
   `glacier-imagecheck` validation of the Multiboot2 header/load segments;
7. `probes` — compiles `tests/toolchain/cpp_probe.cpp` and `asm_probe.S` with
   `--target=x86_64-unknown-none-elf` and asserts ELF64 x86-64, no undefined
   C++ symbols, no `.init_array`/`.ctors`/`.dtors`, and presence of
   `glacier_asm_probe`.

The kernel crate has `test = false`/`doctest = false`: it is `no_std` and not
testable on the host. Host-testable kernel logic lives in `lib/glacier-boot`
(validated Multiboot2 parser, memory-map summary, CPU policy, ELF/Multiboot2
header validation). `verify` ends with
`VERIFY: PASSED (host-side Fusion 1.0.0; QEMU boot validation not performed)`
and never counts host tests as boot evidence.

## 4. QEMU testing (harness implemented; execution BLOCKED on GRUB/xorriso)

Each run must save under `build/qemu/<profile>/<timestamp>/` (the
`scripts/glacier.ps1 qemu` harness does this):

- `run.json` with full QEMU command line, QEMU version/path, profile
  (`qemu-minimal`, `qemu-debug`), machine/CPU/vCPU count/RAM/boot device,
  timeout, ELF/ISO SHA-256, exit code and result classification;
- `serial.log`, `debugcon.log`, `bootcheck.log`;
- result classifications: `PASS`, `TIMEOUT`, `EARLY_EXIT`, `KERNEL_FAILURE`,
  `BOOTCHECK_FAILED` (all non-`PASS` results fail); a blocked run reports the
  missing precondition and creates no fabricated logs.

Minimum success for the Fusion 1.0.0 boot smoke test is a serial/debugcon log
validated by `glacier-bootcheck`: banner + ordered markers
`GLACIER_CPU_OK`, `GLACIER_GDT_OK`, `GLACIER_IDT_OK`, `GLACIER_PIC_OK`,
`GLACIER_PIT_CONFIGURED`, `GLACIER_BOOT_MAGIC_OK`, `GLACIER_BOOTINFO_OK`,
`GLACIER_MEMMAP_OK`, `GLACIER_BOOT_OK`, `GLACIER_IDLE_BEGIN`,
`GLACIER_PIT_OK ticks=... hz=100` (`ticks >= 10`) and at least one advancing
`GLACIER_HEARTBEAT ticks=...` (`>= 100`), with no fatal markers. Because the
idle kernel never exits, the harness may stop QEMU only after collecting at
least two heartbeat lines; a timeout kill without that evidence is `TIMEOUT`,
never success. Direct QEMU `-kernel` is not used (QEMU x86 does not load a
Multiboot2 ELF that way).

Profiles start at 1 vCPU; multi-vCPU from SMP (Fusion 3.0.0); different
resolutions only when framebuffer support exists. Only `qemu-minimal` and
`qemu-debug` are implemented in the harness today; other profiles in
`docs/boot/GRUB_MULTIBOOT2.md` are planned.

## 5. CI

No CI provider is configured yet (the repository has an `origin/aurora`
remote, but no CI workflow exists). The `verify` pipeline is structured to map
to CI jobs. If a CI runner cannot run QEMU, the QEMU job must be marked
skipped-with-reason; it must never be simulated as passing. Cache policy (when
CI is added): keys include toolchain and configuration; cache must not mask
missing dependencies; a full clean build must be validated periodically.

## 6. Evidence and reporting

- Every test in `TEST_MATRIX.md` has an ID, component, preconditions/
  environment, action/command, expected result, status and evidence pointer.
- Requirement traceability (`docs/requirements/TRACEABILITY.md`) links
  requirement → implementation source → test ID → evidence → status → risk.
  A requirement without a test is marked unverified; a test without a
  requirement must state its justification.
- Evidence for a release/version must identify the exact version/commit tested.
- Old reports are never deleted; they are historical evidence.
- Known limitations and deferred work are listed in each Epoch report.

## 7. Per-Epoch minimum evidence

| Epoch | Minimum evidence |
|---|---|
| 0.0.0 | Audit, ADRs, docs, host verify log, Git state, transition plan; no boot claim |
| 0.1.0 | Test ISO, GRUB config, ELF, Multiboot2 validation, serial/debugcon logs, QEMU command, result |
| 0.2.0 | GDT/IDT/TSS reports, controlled exception logs, boot regression |
| 0.3.0 | Interrupt/timer observation, EOI confirmation, failure logs, fallback test if available |
| 0.4.0 | Memory map, frame summary, allocator tests, mapping/permission tests, heap tests |
| 0.5.0 | PCI inventory, parsed ACPI tables, hardware summary, resource reports, parser tests |
| 0.6.0 | Device/driver registration, matching, probe, cleanup, lifecycle logs |
| 0.7.0 | CPU count, AP startup, context/timing tests, concurrency tests, scheduler report |
| 0.8.0 | Ring 3 process, demonstrated syscall, ELF validation, isolation tests, error logs |
| 0.9.0 | Full matrix, regressions, clean build, dependency audit, RC report, known issues |
| 1.0.0 | Release notes, test report, supported matrix, limitations, hashes, authorized tag, aligned docs |

## 8. Logging and diagnostics requirements

- Log levels and stable format from early boot (`[level] subsystem: message`;
  timestamps when a timer exists; CPU id when SMP exists).
- Logs never depend on a graphical interface; serial/debugcon first.
- Panic policy: panic is a test failure; diagnostics avoid allocation and
  potentially held locks; secondary CPUs follow the global panic policy;
  QEMU reports distinguish panic from timeout/triple fault.

## 9. Prohibitions

- No declaring tests passed without executed commands and saved results.
- No using QEMU as physical-hardware evidence.
- No treating compilation as correct behavior.
- No treating device detection as driver functionality.
- No hiding warnings or skipping required checks silently.
- No leaking secrets/credentials in logs or reports.
