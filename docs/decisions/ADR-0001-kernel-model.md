# ADR-0001: Monolithic Modular Kernel Model

- **Status:** Accepted
- **Date:** 2026-12-23
- **Epoch:** 0.0.0

## Context

Glacier Kernel is a new operating system kernel targeting x86_64, booted by
GRUB 2 via Multiboot2, written primarily in Rust `no_std` with C++20
freestanding components and x86_64 assembly where required. The roadmap must
deliver, in order: boot, CPU/exceptions, interrupts/time, memory, HAL/hardware
discovery, device model/driver framework, scheduler/SMP, Ring 3/processes/syscalls,
and a block I/O foundation.

The project needs an architecture that:

- keeps early bring-up tractable and verifiable step by step;
- allows internal boundaries to evolve into stable interfaces;
- does not require a working userland, IPC or syscall layer before basic
  kernel functionality exists;
- remains clearly original and independent from Linux implementation code.

## Decision

Adopt a **monolithic modular kernel**:

- All core subsystems and initial drivers execute in kernel space (Ring 0).
- Modularity is enforced through source organization, explicit internal APIs,
  ownership rules, dependency direction and build configuration — not through
  separate protection domains.
- Subsystems are layered:

  ```text
  User Mode (future)
         |
  System Call Interface
         |
  Kernel Core
         |
  Generic Subsystems
         |
  Hardware Abstraction Layer
         |
  Architecture Implementation
         |
  Physical Hardware
  ```

- Architecture-specific code stays under `arch/x86_64/`; architecture-independent
  logic stays out of `arch/`.
- Dynamic kernel module loading is **not** a requirement for the initial boot or
  for Kernel 1.0.0.
- The device, bus, driver, class and resource model is designed as an original
  Glacier design (see `docs/architecture/DRIVER_MODEL.md`); Linux documentation
  was consulted for concepts only, no code is copied.

## Alternatives considered

1. **Microkernel** (user-space drivers and services).
   - Pros: strong isolation, small trusted core.
   - Cons: requires IPC, capability model, user-space memory management,
     scheduling and syscall infrastructure before even basic drivers and
     discovery can function. This would reorder the roadmap and multiply risk
     before the first verified boot.
   - Rejected for this generation.
2. **Hybrid / staged microkernel** (monolithic core with some user services).
   - Pros: incremental isolation path.
   - Cons: creates early ABI and lifetime commitments for user-space services
     that cannot be validated yet; adds architectural complexity without a
     proven need.
   - Rejected for now; can be revisited by a later ADR.
3. **Unstructured monolithic kernel**.
   - Pros: minimal upfront structure.
   - Cons: leads to cyclic dependencies, global state, untestable parsers and
     an inability to enforce ownership or concurrency contracts.
   - Rejected.

## Consequences

### Positive

- First boot and CPU/memory bring-up can be validated without a userland.
- Parsers and algorithms (Multiboot2, memory-map normalization, device matching,
  ELF validation) can be written as pure logic and unit-tested on the host.
- Later user-mode work can be layered on top of existing page-table, process and
  syscall boundaries.
- Clear dependency direction limits accidental coupling.

### Negative / risks

- A bug in any kernel subsystem can compromise the entire kernel; therefore
  invariants, `unsafe` discipline, validation of external data and tests are
  mandatory rather than optional.
- Internal API discipline must be enforced by review, because the compiler does
  not enforce layering across crates/modules.
- Drivers share address space with the core; a faulty driver can corrupt state.
  Mitigation: resource ownership contracts, validation before handing resources
  to drivers, and failed-probe cleanup.

## References

- Master engineering prompt, Part III (architectural decisions) and Part VII.
- `ARCHITECTURE.md`
- `docs/decisions/ADR-0002-language-boundaries.md`
- `docs/decisions/ADR-0003-boot-protocol.md`
