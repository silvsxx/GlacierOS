# Glacier Kernel — ABI Specification (Rust ↔ C++ / Assembly / C)

- **Status:** DESIGNED (rules accepted); first internal assembly -> Rust entry `glacier_kernel_main` exists in Fusion 1.0.0; no exported C ABI symbol yet
- **Releases:** 0.0.0 (design) / Fusion 1.0.0 (internal entry boundary)
- **Related:** ADR-0002, `docs/architecture/BUILD_SYSTEM.md`

## 1. Scope

This document defines the contract for every boundary where code compiled from
different languages meets:

- Rust ↔ C++20 freestanding (`extern "C"` boundary);
- Rust/C++ ↔ x86_64 assembly routines;
- kernel ↔ future user mode (syscall ABI — designed in Fusion 4.0.0, not here).

It applies on top of the platform calling convention: **System V AMD64 ABI**
for x86_64 kernel code (integer args in `rdi, rsi, rdx, rcx, r8, r9`, return in
`rax`, 16-byte stack alignment at call boundary, callee-saved `rbx, rbp,
r12–r15`).

## 2. Shared-type rules

1. Shared structs use explicit C layout:
   - Rust: `#[repr(C)]` (or `#[repr(C, packed)]` only with documented
     justification and accessor discipline; packed fields must not be
     referenced by pointer).
   - C++: standard-layout POD types with fixed-width types from
     `<stdint.h>`/`<cstdint>` when a freestanding header subset is available;
     otherwise explicit `uint8_t`/`uint32_t`/etc. definitions under
     `interfaces/public-headers/`.
2. Integer widths are fixed (`u8/u16/u32/u64`, `i8/i16/i32/i64`, `usize` only
   where pointer-sized by definition). Plain C `int`, `long`, `bool`, `enum`
   and bitfields are forbidden at the boundary; use fixed-width integers for
   booleans (0/1) and enums (documented numeric values).
3. Layout and alignment are documented for every shared type (size, alignment,
   field offsets) and validated by compile-time assertions on both sides
   (`const _: () = assert!(size_of::<T>() == N);` / `static_assert`).
4. No Rust `String`, `Vec`, slices, `str`, trait objects, closures or
   references cross the boundary; no C++ classes with virtual functions,
   templates, `std::string`, references, exceptions or RTTI cross it.
5. Shared headers live in one place: `interfaces/public-headers/` (created when
   the first shared header exists). Rust definitions mirror them and a host
   test verifies size/offset/alignment once symbols exist.

## 3. Naming and versioning

- C ABI functions: `glacier_<subsystem>_<operation>` (e.g. `glacier_log_write`).
- Shared types: `glacier_<name>_t` or `Glacier<Name>` with documented C name.
- Every interface carries a version: `GLACIER_ABI_VERSION_<SUBSYSTEM>` integer
  macro/const. Breaking layout or semantic changes require incrementing the
  version and a new ADR/ABI note.
- Interface version negotiation (if ever needed at runtime) is explicit; no
  silent layout change.

## 4. Error codes

All fallible C ABI functions return a documented 32-bit status code and write
outputs through caller-provided, validated out-parameters.

Proposed stable numeric space (final values fixed when the first C ABI
function is declared; Fusion 1.0.0 has no C ABI function yet, so the names
remain normative):

| Name | Meaning |
|---|---|
| `GLACIER_OK = 0` | success |
| `GLACIER_ERR_INVALID_ARGUMENT` | malformed/out-of-range argument |
| `GLACIER_ERR_UNSUPPORTED` | feature or format not supported |
| `GLACIER_ERR_UNAVAILABLE` | resource unavailable |
| `GLACIER_ERR_OUT_OF_MEMORY` | allocation failed |
| `GLACIER_ERR_TIMEOUT` | operation timed out |
| `GLACIER_ERR_DEVICE` | device failure |
| `GLACIER_ERR_PERMISSION` | permission denied |
| `GLACIER_ERR_STATE` | invalid state/ordering |
| `GLACIER_ERR_INVARIANT` | internal invariant violation |
| `GLACIER_ERR_FATAL` | fatal architecture fault |

No `-1` catch-all. Human-readable context goes to the log subsystem, not the
return code.

## 5. Function-call contract

Every exported C ABI function documents in its header and Rust doc comment:

| Field | Requirement |
|---|---|
| Symbol name | `glacier_*`, C linkage, no C++ name mangling |
| Signature | exact C prototype; no variadics unless explicitly documented |
| Return | status code or plain fixed-width scalar |
| Input pointer ownership | borrower/caller-owned/callee-owned |
| Input lifetime | valid for call duration or longer, stated explicitly |
| Output pointer ownership | who allocates, who frees |
| Alignment | minimum alignment for pointers/buffers |
| Execution context | boot/thread/interrupt-safe or interrupt-forbidden |
| Blocking | may block or must not block |
| Thread safety | reentrant / internally synchronized / caller must serialize |
| Reentrancy | allowed or forbidden |
| Panic/exception policy | never unwind across boundary; must not panic/throw |

Behavioral rules:

1. **No unwinding across the boundary.** Rust panics must be caught before
   returning (currently panic = abort; a `extern "C"` function must never
   unwind); C++ is compiled with `-fno-exceptions`.
2. **No Rust panic in `extern "C"` paths is a library invariant**: callers of
   `unsafe` code validate all inputs first; any invariant violation must use
   the documented fatal/panic path with abort, not unwind.
3. **Pointer validation is mandatory** even across the ABI: null, alignment,
   range, overflow, and (in user-copy paths) mapping validation before
   dereference. The ABI does not eliminate validation.
4. **Reentrancy and callbacks**: callbacks must state context, allowed
   operations, and lifetime of callback data; no callback invoked while
   holding an undocumented lock.
5. **Assembly boundary**: assembly routines follow SysV AMD64, document inputs,
   outputs, preserved/clobbered registers, flags, stack alignment, CPU mode and
   interrupt assumptions in the routine header comment (see
   `tests/toolchain/asm_probe.S` for the documentation format).

## 6. Shared API registry

No exported C ABI symbol exists in Fusion 1.0.0. The first assembly -> Rust
boundary is the internal kernel entry `glacier_kernel_main(magic: u32,
boot_info_phys: u32)` called from `entry64` in `core/kernel/src/asm.rs`
(`extern "C"`, SysV AMD64, stack 16-byte aligned by the trampoline). It is an
internal boot handoff, not a stable public C ABI. The table is the registry for
future C ABI symbols.

| Symbol | C signature | Version | Return codes | Ownership | Context / thread-safety | Fusion |
|---|---|---|---|---|---|---|
| `glacier_kernel_main` (internal, assembly -> Rust) | `void glacier_kernel_main(uint32_t magic, uint32_t boot_info_phys)` | 1.0.0 (not a public ABI) | noreturn (idle/halt) | inputs by value; boot info pointer validated by `glacier-boot` | single-core ring 0, interrupts disabled at entry | 1.0.0 |

## 7. Unsafe-code audit requirements (Rust side)

Every `unsafe` block must answer, in a `// SAFETY:` comment:

1. Which unsafe operation is performed.
2. Which language requirement is assumed (validity, alignment, aliasing,
   initialized memory, lifetime, concurrency).
3. Who guarantees that requirement.
4. Pointer lifetime.
5. Alignment guarantee.
6. Validity guarantee.
7. Aliasing control.
8. Concurrency control.
9. Which test verifies the premise.
10. What happens if the premise fails.

A comment that merely narrates the instruction is not acceptable. `unsafe`
areas (raw pointers, manual slices, MMIO, inline asm, FFI, transmute, struct
layout, allocation, synchronization, interrupts, mapping, DMA) require
specific review. In Epoch 0.0.0 no `unsafe` block exists in the workspace;
host tools use `#![forbid(unsafe_code)]`.

## 8. Assembly boundary documentation template

```text
Routine:  <symbol>
Purpose:  <what and why in asm>
ABI:      System V AMD64 (or custom, fully specified)
Inputs:   <registers/memory + preconditions>
Outputs:  <registers/memory + postconditions>
Preserved: <callee-saved registers preserved>
Clobbers: <registers, flags>
Stack:    <alignment, usage, red-zone policy>
CPU mode: <32-bit protected / 64-bit long mode>
Interrupts: <may interrupts be enabled? state on entry/exit>
Caller responsibilities: <validation, mapping, serialization>
Invariants: <what must hold; what happens on violation>
```
