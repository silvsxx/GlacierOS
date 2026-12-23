# ADR-0002: Language Boundaries and C ABI

- **Status:** Accepted
- **Date:** 2026-12-23
- **Epoch:** 0.0.0

## Context

The kernel uses Rust, C++20 and x86_64 assembly. Without explicit rules, C++
could grow a parallel architecture, Rust could leak internal types across an
unstable ABI, or assembly could absorb logic better expressed in a high-level
language. The toolchain available on the development host uses LLVM-MinGW
(`clang++` 23.1.4) which can cross-compile to bare-metal ELF with
`--target=x86_64-unknown-none-elf`, while its `g++` targets Windows PE/COFF and
is unsuitable for kernel objects.

## Decision

1. **Rust (`no_std`) is the primary kernel language.**
   - Kernel crate targets `x86_64-unknown-none`.
   - `core` only until the kernel heap exists; no `std`, no external crates in
     the kernel crate without an ADR and maintainer approval.
   - `unsafe` is localized and documented with invariants (see
     `docs/architecture/ABI.md` and `CONTRIBUTING.md`).
   - Allocator-dependent `alloc` types are not used before Epoch 0.4.0
     provides a validated heap.
2. **C++20 freestanding is a complementary language only for specialized
   internal components with explicit technical justification.**
   - Flags (validated by `tests/toolchain/cpp_probe.cpp`):
     `--target=x86_64-unknown-none-elf -std=c++20 -ffreestanding
     -fno-exceptions -fno-rtti -fno-use-cxa-atexit -fno-threadsafe-statics
     -mno-red-zone -mcmodel=kernel`.
   - No hosted standard library headers, no `main`, no `new`/`delete`, no
     `thread_local`, no exceptions or RTTI, no global constructors with side
     effects, no exceptions crossing ABI boundaries.
   - Every compiled C++ object must be inspected for undefined symbols and
     static-initialization sections before integration.
   - No C++ component exists in Epoch 0.0.0; only the toolchain probe does.
3. **Assembly x86_64 is limited to CPU/ABI operations**: entry trampoline,
   GDT/IDT loading, privileged register operations, minimal interrupt stubs,
   context switching, AP startup, idle/halt. Each routine documents purpose,
   ABI, inputs/outputs, preserved/clobbered registers, stack alignment, CPU mode,
   interrupt assumptions and invariants.
4. **Rust ↔ C++ interoperability uses an explicit C ABI.**
   - Shared structs use explicit C layout (`#[repr(C)]`), fixed-width integers,
     documented alignment and ownership.
   - No Rust `String`/`Vec`/`str`, no C++ objects, templates, `std::string` or
     references cross the boundary.
   - Functions use the `glacier_` prefix for C ABI symbols.
   - Errors are returned as defined integer status codes; panics and exceptions
     must not cross the boundary.
   - No shared symbol exists yet; the registry is in `docs/architecture/ABI.md`.

## Alternatives considered

1. **Rust-only (no C++).**
   - Pros: simplest toolchain and ABI surface.
   - Cons: the project direction explicitly reserves C++20 for justified
     specialized components (e.g. complex parsers/structures with a stable
     boundary). Ruling it out now would remove an option without evidence it is
     needed or harmful.
   - Not adopted; C++ remains tightly constrained.
2. **C++ as primary language.**
   - Pros: familiar freestanding systems tooling.
   - Cons: contradicts the project direction; higher risk of hosted runtime
     leakage and weaker memory-safety defaults for new code.
   - Rejected.
3. **C++ ABI / `extern "Rust"` / compiler-specific interop.**
   - Pros: less boilerplate for shared types.
   - Cons: unstable across compiler versions, incompatible with "C ABI
     explicitly" rule.
   - Rejected.
4. **Using LLVM-MinGW `g++` for C++ kernel objects.**
   - Rejected: produces PE/COFF (`x86_64-w64-windows-gnu`), not bare-metal ELF.
     `clang++ --target=x86_64-unknown-none-elf` is the configured compiler.

## Consequences

### Positive

- Clear ownership of each language role; no parallel architectures.
- Stable, inspectable boundary between Rust and C++.
- Toolchain probe makes C++ runtime leakage detectable at build time.
- Host-side Rust tests can cover pure logic without contaminating the kernel.

### Negative / risks

- Crossing the C ABI requires manual validation and documented invariants.
- C++ units need per-object symbol/section audits (tooling to be extended in
  later Epochs when the first real C++ unit is added).
- Restricting C++ means some components may be written in Rust even when C++
  would be equally suitable; acceptable cost.

## References

- `docs/architecture/ABI.md`
- `docs/architecture/BUILD_SYSTEM.md`
- `tests/toolchain/cpp_probe.cpp`, `tests/toolchain/asm_probe.S`
- Master engineering prompt, Part IV and Part XXVII.
