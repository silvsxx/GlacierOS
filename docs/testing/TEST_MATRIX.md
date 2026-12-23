# Glacier Kernel — Test Matrix

- **Status:** Active matrix. Tests marked `NOT RUN` are planned/not yet
  executable. Only statuses backed by executed commands are listed as passed.
- **Status vocabulary:** `PASSED`, `FAILED`, `NOT RUN`, `BLOCKED` (with reason),
  `NOT APPLICABLE`.
- **Evidence base for Epoch 0.0.0:** `docs/releases/EPOCH_0.0.0.md` §"Tests
  Executed" (from `scripts/glacier.ps1 verify`, log `build/reports/verify.log`,
  2026-12-23).
- **Host environment for executed checks:** Windows, Rust 1.95.0
  (`x86_64-unknown-none`), LLVM-MinGW clang 23.1.4, GNU Make 4.4.1, Git
  2.55.0.windows.3. QEMU/GRUB/xorriso unavailable (boot tests blocked).

## Quality and release (`QA-*`)

| Test ID | Description | Component | Preconditions / Environment | Action / Command | Expected result | Status | Evidence |
|---|---|---|---|---|---|---|---|
| QA-001 | Format check | Workspace | Tools installed; host | `scripts/glacier.ps1 fmt-check` | No formatting diff | PASSED | EPOCH_0.0.0 report; verify.log |
| QA-002 | Clippy/check | Workspace | Tools installed; host | `scripts/glacier.ps1 check` + `clippy` | No errors; warnings denied | PASSED | EPOCH_0.0.0 report; verify.log |
| QA-003 | Host unit tests | glacier-doctor | Tools installed; host | `scripts/glacier.ps1 test` | All unit tests pass (6/6) | PASSED | EPOCH_0.0.0 report; verify.log |
| QA-004 | Freestanding build | glacier-kernel | Target `x86_64-unknown-none` | `scripts/glacier.ps1 build` | Kernel crate compiles (rlib). Linked ELF is deferred to Epoch 0.1.0 | PARTIAL (rlib BUILT; no ELF yet) | EPOCH_0.0.0 report; build artifact `libglacier_kernel.rlib` |
| QA-005 | ELF inspection | Toolchain probes | clang/readelf present | `scripts/glacier.ps1 probes` | C++/asm objects are ELF64 x86-64, self-contained. Kernel ELF inspection deferred to 0.1.0 | PASSED (probes); kernel ELF NOT APPLICABLE | EPOCH_0.0.0 report; verify.log |
| QA-006 | GRUB validation | Boot image | `grub-file` installed; built kernel ELF | `grub-file --is-x86-multiboot2 ...` | Header recognized | BLOCKED — `grub-file` missing, no ELF yet (Epoch 0.1.0) | REWRITE_AUDIT §5 |
| QA-007 | QEMU boot | Boot image | QEMU/GRUB installed | QEMU profile `qemu-minimal` | Boot log evidence | BLOCKED — QEMU/GRUB missing (Epoch 0.1.0) | REWRITE_AUDIT §5 |
| QA-008 | QEMU timeout classification | Test harness | QEMU installed | Run harness with forced timeout | Classified `TIMEOUT`, not success | NOT RUN (Epoch 0.1.0) | — |
| QA-009 | Dependency audit | Workspace | Host | Inspect Cargo.toml/lock, UPSTREAM_SOURCES | Zero third-party crates; provenance recorded | PASSED | EPOCH_0.0.0 report; `UPSTREAM_SOURCES.md` |
| QA-010 | Git diff review | Repository | Git repo | `git status` / `git diff` review | No unexpected changes | PASSED | EPOCH_0.0.0 report §Git |
| QA-011 | Secret scan | Repository | Git repo | Search for credentials/tokens/.env | No secrets committed | PASSED (greenfield; no secrets) | EPOCH_0.0.0 report §Security Notes |
| QA-012 | Reproducibility | Workspace | Clean host build | Two clean builds compared | Same outputs (policy defined) | NOT RUN (single build executed; policy to be defined) | — |
| QA-013 | Release notes | Release | Release exists | Review release docs | Correct notes | NOT APPLICABLE (no release at 0.0.0) | — |
| QA-014 | Version consistency | Workspace | Host | Compare Cargo.toml, workspace, docs, changelog | `0.0.0` consistent | PASSED | EPOCH_0.0.0 report |
| QA-015 | Tag authorization | Git | Maintainer authorization | Tag creation | Tag only with authorization | NOT APPLICABLE (no tag created or authorized) | — |

## Boot (`BOOT-*`) — Epoch 0.1.0, not implemented yet

| Test ID | Scenario | Component | Preconditions / Environment | Action / Command | Expected result | Status | Evidence |
|---|---|---|---|---|---|---|---|
| BOOT-001 | GRUB finds image | GRUB/ISO | Test ISO built; QEMU | `qemu-minimal` boot | GRUB menu/entry recognized | NOT RUN | — |
| BOOT-002 | ELF valid | Kernel ELF | Built ELF + GRUB | QEMU boot | Image loaded | NOT RUN | — |
| BOOT-003 | Multiboot2 header valid | ELF/header | Built ELF | `readelf`/header checker/`grub-file` | Header detected and valid | NOT RUN | — |
| BOOT-004 | Header absent | Build pipeline | Negative build fixture | Build/verify | Build rejected | NOT RUN | — |
| BOOT-005 | Wrong entry magic | Entry code | QEMU/host unit | Synthetic entry state | Kernel rejects entry, controlled diagnostic/halt | NOT RUN | — |
| BOOT-006 | Boot info null | Parser | Host unit | Synthetic boot info | Controlled rejection | NOT RUN | — |
| BOOT-007 | Truncated tag | Parser | Host unit | Synthetic boot info | Parser rejects | NOT RUN | — |
| BOOT-008 | Impossible tag size | Parser | Host unit | Synthetic boot info | Parser rejects (no overflow/loop) | NOT RUN | — |
| BOOT-009 | Unknown tag | Parser | Host unit | Synthetic boot info | Ignored/logged per spec | NOT RUN | — |
| BOOT-010 | Missing terminator | Parser | Host unit | Synthetic boot info | Parser rejects | NOT RUN | — |
| BOOT-011 | Empty memory map | Parser/boot | Host unit / QEMU | Synthetic/observed map | No usable RAM assumed; controlled result | NOT RUN | — |
| BOOT-012 | Optional module absent | Parser/boot | QEMU no modules | Boot | Boot continues | NOT RUN | — |
| BOOT-013 | Framebuffer absent | Parser/boot | QEMU serial-only | Boot | Serial path works | NOT RUN | — |
| BOOT-014 | Empty command line | Parser/boot | QEMU no cmdline | Boot | Documented defaults applied | NOT RUN | — |
| BOOT-015 | Misaligned boot info | Parser | Host unit | Synthetic misaligned ptr | Rejected | NOT RUN | — |
| BOOT-016 | Inadequate stack | Entry setup | QEMU/static review | Entry test | Fails before calling Rust (or static guarantee) | NOT RUN | — |
| BOOT-017 | Missing required CPU feature | CPU init | QEMU CPU profile lacking feature | Boot | Clear controlled rejection | NOT RUN | — |
| BOOT-018 | QEMU timeout | Harness | QEMU | Forced timeout | Classified timeout, not success | NOT RUN | — |
| BOOT-019 | Triple fault | Harness/QEMU | Fault injection | QEMU `-no-reboot` run | Test fails, log preserved | NOT RUN | — |
| BOOT-020 | Expected idle | Boot smoke | QEMU | Boot to idle marker | Explicit success criterion met | NOT RUN | — |

## CPU and exceptions (`CPU-*`) — Epoch 0.2.0

| Test ID | Scenario | Component | Preconditions / Environment | Action / Command | Expected result | Status | Evidence |
|---|---|---|---|---|---|---|---|
| CPU-001 | CPUID available | CPU init | QEMU | Boot | Features recorded in log | NOT RUN | — |
| CPU-002 | Required feature missing | CPU init | QEMU restricted CPU | Boot | Clear controlled rejection | NOT RUN | — |
| CPU-003 | Optional feature missing | CPU init | QEMU restricted CPU | Boot | Fallback works | NOT RUN | — |
| CPU-004 | GDT loaded | GDT | QEMU | Boot/self-check | State validated | NOT RUN | — |
| CPU-005 | IDT loaded | IDT | QEMU | Boot/self-check | Vectors installed | NOT RUN | — |
| CPU-006 | Controlled breakpoint | Exceptions | QEMU test build | `int3` test | Handler logs context | NOT RUN | — |
| CPU-007 | Invalid opcode test | Exceptions | QEMU test build | `ud2` test | Exception recognized/diagnosed | NOT RUN | — |
| CPU-008 | Page fault test | Exceptions | QEMU test build | Unmapped access | Error code interpreted | NOT RUN | — |
| CPU-009 | Missing handler | Exceptions | QEMU test build | Unhandled vector | Fatal policy/diagnostic | NOT RUN | — |
| CPU-010 | Exception stack | Exceptions | QEMU test build | Fault test | Context preserved | NOT RUN | — |
| CPU-011 | TSS configured | TSS | QEMU | Boot/self-check | Fields validated | NOT RUN | — |
| CPU-012 | Invalid selectors | GDT | QEMU test build | Load invalid selector | Controlled failure | NOT RUN | — |
| CPU-013 | Panic in early boot | Panic path | QEMU test build | Trigger panic | Minimal diagnostic | NOT RUN | — |
| CPU-014 | Recursive panic | Panic path | QEMU test build | Recursive fault | No infinite loop | NOT RUN | — |
| CPU-015 | NX detected before use | CPU init | QEMU | Boot | NX capability logged/used only if present | NOT RUN | — |

## Memory (`MM-*`) — Epoch 0.4.0 (parser pieces in 0.1.0)

| Test ID | Scenario | Component | Preconditions / Environment | Action / Command | Expected result | Status | Evidence |
|---|---|---|---|---|---|---|---|
| MM-001 | Normal memory map | Boot memory | Host unit | Normalize synthetic map | Regions normalized | NOT RUN | — |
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

## Interrupts and timers (`IRQ-*`, `TIME-*`) — Epoch 0.3.0

| Test ID | Scenario | Component | Preconditions / Environment | Action / Command | Expected result | Status | Evidence |
|---|---|---|---|---|---|---|---|
| IRQ-001 | Timer IRQ | Interrupts | QEMU | Boot | Event received | NOT RUN | — |
| IRQ-002 | EOI | Interrupt controller | QEMU | Timer ticks | Controller finalized | NOT RUN | — |
| IRQ-003 | IRQ masked | Interrupt controller | QEMU | Mask + trigger | Handler not executed | NOT RUN | — |
| IRQ-004 | IRQ unmasked | Interrupt controller | QEMU | Unmask + trigger | Handler executes | NOT RUN | — |
| IRQ-005 | IRQ without handler | IRQ dispatch | QEMU | Trigger unhandled IRQ | Controlled diagnostic | NOT RUN | — |
| IRQ-006 | Spurious IRQ | IRQ dispatch | QEMU | Spurious test | Handled per policy | NOT RUN | — |
| IRQ-007 | Interrupts disabled | CPU state | QEMU | Check state | Respected | NOT RUN | — |
| IRQ-008 | Nested interrupt | IRQ policy | QEMU | Nested scenario | Policy respected | NOT RUN | — |
| IRQ-009 | Long handler | Instrumentation | QEMU | Handler latency test | Delay detected/instrumented | NOT RUN | — |
| TIME-001 | Monotonic clock | Time | QEMU | Repeated reads | Never decreases | NOT RUN | — |
| TIME-002 | Periodic timer | Timer | QEMU | Sample intervals | Observable intervals | NOT RUN | — |
| TIME-003 | Counter overflow | Time | Host/QEMU | Wrap test/unit | Wraparound handled | NOT RUN | — |
| TIME-004 | Timer fallback | Timer | QEMU restricted | Disable primary source | Alternative used (or documented absence) | NOT RUN | — |
| TIME-005 | CPU migration | Time | QEMU SMP (0.7.0) | Cross-CPU reads | No unexpected regression | NOT RUN | — |
| TIME-006 | Busy load | Time | QEMU | Under load | Time measurable | NOT RUN | — |

## Scheduler and SMP (`SCH-*`, `SMP-*`) — Epoch 0.7.0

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

## Devices, drivers, PCI (`DEV-*`, `PCI-*`) — Epoch 0.5.0/0.6.0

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

## Processes, ELF and syscalls (`PROC-*`, `SYS-*`) — Epoch 0.8.0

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

## Block I/O (`BLK-*`) — Epoch 0.9.0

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

- Rows `BLOCKED`/`NOT RUN` are not failures of Epoch 0.0.0: they belong to
  future Epochs or require missing boot tooling (QEMU/GRUB/xorriso).
- When a row moves to `PASSED`/`FAILED`, update the Evidence column with the
  exact report/commit/log path, and keep old evidence for prior versions.
