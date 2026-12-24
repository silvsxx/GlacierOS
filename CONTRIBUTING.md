# Contributing to Glacier Kernel

Glacier Kernel is an original kernel. Contributions must be original work or
third-party material explicitly approved and recorded in `UPSTREAM_SOURCES.md`.
Do **not** copy code from Linux or any other kernel or operating system; do not
adapt another bootloader's code. Documentation may be consulted as a conceptual
reference.

## 1. Setup

1. Install Rust via `rustup` and let `rust-toolchain.toml` select the pinned
   toolchain (`1.95.0`, edition 2024, target `x86_64-unknown-none`).
2. Install a `clang`/`clang++` able to target `x86_64-unknown-none-elf` (LLVM
   from LLVM-MinGW works; its `g++` is not used because it targets Windows
   PE/COFF) and `readelf`.
3. Ensure PowerShell is available (Windows PowerShell 5.1+ or PowerShell 7+).
4. Verify with:

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/glacier.ps1 doctor
   ```

Fusion 1.0.0 boot validation also needs QEMU and GRUB 2 ISO tooling; `doctor -Boot`
checks for them.

## 2. Daily workflow

| Step | Command (`scripts/glacier.ps1 ...` or `make ...`) |
|---|---|
| Format | `fmt` (apply) / `fmt-check` (verify) |
| Compile checks | `check` |
| Lint | `clippy` (`-D warnings`) |
| Host tests | `test` |
| Toolchain probes | `probes` |
| Build | `build` |
| Full verification | `verify` (writes `build/reports/verify.log`) |

Run `verify` before opening a pull request. Never claim a test passed without
executing it and keeping the result; QEMU results are never hardware-physical
validation.

## 3. Engineering rules

- **Correctness, predictability, security, then measured performance** — in
  that order. Do not trade validation for speed.
- **Scope:** implement the current Fusion milestone only (see
  `docs/releases/FUSION_ROADMAP.md`); do not anticipate later milestone
  work without maintainer authorization. Do not create empty directories or
  placeholder subsystems that suggest functionality.
- **No silent fallbacks:** validate all external inputs (boot info, ACPI, PCI,
  ELF, user pointers); reject overflow/bad alignment/bad bounds explicitly.
- **No fake success:** a stub may not return success; detection is not driver
  support; a build is not behavioral evidence.
- **Dependencies:** do not add third-party crates/libraries/submodules without
  a documented necessity, license compatibility (GPL-3.0-only project),
  exact version/commit, and approval; record in `UPSTREAM_SOURCES.md`. Prefer
  own implementations when reasonable.
- **Warnings:** do not disable warnings to hide problems; no blanket
  `#[allow(...)]`.
- **TODOs:** must be specific and reference a requirement ID when one exists,
  e.g. `TODO(GLK-MM-042): ...`. A TODO is not an implementation.

## 4. Rust rules

- Kernel code is `no_std` on `x86_64-unknown-none`; `std` is never imported in
  kernel crates. No `alloc` before the heap exists (Fusion 2.0.0).
- Host tools must stay separate from kernel crates and should use
  `#![forbid(unsafe_code)]` where possible.
- Every `unsafe` block requires a `// SAFETY:` comment answering the ten
  questions in `docs/architecture/ABI.md` §7 (operation, assumed requirement,
  guarantor, lifetime, alignment, validity, aliasing, concurrency, test,
  failure behavior). Document invariants, not instruction narration.
- No `unwrap()`/`expect()` without evaluating the failure path; no locked
  state assumed safe in interrupt context.

## 5. C++ and Assembly rules

- C++20 only for specialized internal components with a justification, via the
  freestanding flags in `docs/architecture/BUILD_SYSTEM.md`; no exceptions,
  RTTI, hosted headers, `new`/`delete`, `thread_local`, or global constructors
  with side effects. Every C++ object must be inspected for undefined symbols
  and static-init sections before integration. No C++ function crosses a
  boundary without an explicit C ABI wrapper.
- Assembly only for CPU/ABI operations; each routine documents purpose, ABI,
  inputs/outputs, preserved/clobbered registers, flags, stack alignment, CPU
  mode and interrupt assumptions (template in `docs/architecture/ABI.md` §8).
- ABI changes require updating `docs/architecture/ABI.md` and headers and a
  version-consistency check.

## 6. Tests and evidence

- Add a regression test for every bug fix where feasible; pure logic (parsers,
  alignment, normalization, matching) should be host-testable.
- QEMU/POSIX-like assumptions: QEMU tests record command, QEMU version, profile,
  ELF/ISO hashes, serial/debugcon logs, exit code, timeout and result
  classification. Timeout, panic and triple fault are failures, not success.
- Update `docs/testing/TEST_MATRIX.md` and
  `docs/requirements/TRACEABILITY.md` when adding tests/requirements.

## 7. ADRs and design changes

- Decisions affecting architecture, ABI, interfaces or build policy require an
  ADR in `docs/decisions/` following the existing format (title, status,
  context, decision, alternatives, positive/negative consequences, risks, date,
  references).
- Accepted decisions are not changed silently; create a new ADR that supersedes
  the old one.

## 8. Issues, commits and pull requests

- Small, single-purpose changes; review `git diff` and staged files before
  committing.
- Development stays on the permanent branch `aurora` (see
  `docs/releases/VERSIONING.md`); do not create `fusion/x.y.z` branches, never
  merge into `main`, and never force-push, force-with-lease, `reset --hard`, or
  rewrite shared history.
- Never discard others' work, commit secrets, create release tags without
  maintainer authorization, or claim a push/release that was not confirmed.
- A change description states: problem, solution, affected subsystems,
  interface changes, tests and results, risks, compatibility, documentation
  updated.
- Fusion milestone completion requires the report format in `docs/releases/`
  and reviewer sign-off on all acceptance criteria; boot/QEMU evidence cannot
  be replaced by host tests or build success.

## 9. License

By contributing you agree your original contribution is licensed under
`GPL-3.0-only` (see `LICENSE`). Do not add files under a different license
without maintainer approval and an `UPSTREAM_SOURCES.md` entry.
