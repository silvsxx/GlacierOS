# ADR-0004: Repository Layout, Workspace and Build Foundation

- **Status:** Accepted
- **Date:** 2026-12-23
- **Epoch:** 0.0.0

## Context

The workspace was empty and had no Git history, no build files and a broken
default Rust `stable` toolchain on the host, while Rust `1.95.0` with
`x86_64-unknown-none` and LLVM-MinGW `clang` 23.1.4 were functional. The
project needs a reproducible, Windows-friendly, honest Epoch 0.0.0 foundation
without creating fake kernels or empty directories.

## Decision

1. **Single Cargo workspace** at repository root with:
   - `core/kernel` — `glacier-kernel`, a `#![no_std]` rlib crate compiled for
     `x86_64-unknown-none` (SCAFFOLDED; not bootable);
   - `tools/glacier-doctor` — host-side toolchain verifier with unit tests.
   Host binaries never mix into the kernel crate; the kernel crate is never
   compiled for a Windows host target in the verification pipeline.
2. **Toolchain pinned** in `rust-toolchain.toml` to Rust `1.95.0` (edition
   2024), with `rustfmt`, `clippy` and target `x86_64-unknown-none`. Reason:
   the host's default `stable` toolchain is corrupt; pinning is required for
   reproducibility anyway.
3. **No third-party crates** in Epoch 0.0.0 (`Cargo.lock` committed, dependency
   graph empty beyond workspace members).
4. **Build outputs** confined to `build/` via `.cargo/config.toml`
   (`target-dir = "build/cargo"`), git-ignored; verification reports in
   `build/reports/`; toolchain probes in `build/probe/`.
5. **Task runner:** `scripts/glacier.ps1` is the single source of truth
   (Windows PowerShell 5.1+ compatible, ASCII only). `Makefile` only delegates
   to it. Targets exist only if functional today: `help`, `doctor`, `fmt`,
   `fmt-check`, `check`, `clippy`, `test`, `probes`, `build`, `verify`, `clean`.
   `iso`, `qemu`, `qemu-debug` are intentionally absent until Epoch 0.1.0.
6. **C++20 freestanding and assembly toolchains are configured and probed**
   (`tests/toolchain/cpp_probe.cpp`, `tests/toolchain/asm_probe.S`) via
   `clang++`/`clang --target=x86_64-unknown-none-elf`; probes are not kernel
   components and never link into the kernel.
7. **No bootable kernel, linker script, entry code, panic handler or fake
   subsystem scaffold is created in Epoch 0.0.0.**
8. **No empty directories** are committed to suggest unimplemented subsystems.
9. **GlacierConfig**: only the conceptual model is documented
   (`docs/architecture/BUILD_SYSTEM.md`); no configurator is implemented.

## Alternatives considered

1. **Separate Cargo workspaces for kernel and tools.**
   - Pros: stronger isolation.
   - Cons: duplicates toolchain/profile config; workspace member isolation plus
     explicit target flags is sufficient now.
   - Rejected.
2. **Set `[build] target = "x86_64-unknown-none"` globally.**
   - Pros: simple `cargo build`.
   - Cons: breaks host tool and test builds.
   - Rejected; target passed explicitly per crate.
3. **Use WSL/Linux as the only build path.**
   - Pros: native GNU tooling.
   - Cons: not required; native Windows tooling works and avoids forcing WSL.
   - Rejected as mandatory; WSL may remain a developer option.
4. **Repair or replace the global default Rust toolchain.**
   - Rejected: modifies host-global state without authorization; repo-local pin
     solves the problem.

## Consequences

### Positive

- Reproducible toolchain selection independent of host default.
- Verification pipeline runs end-to-end on Windows today.
- Clean separation of host tools and freestanding kernel target.
- Honest status: no boot claim, no fake subsystems.

### Negative / risks

- Developers without Rust 1.95.0 installed will have rustup download it on
  first command (network needed once) or must install it explicitly.
- `clang`/`readelf` must be on `PATH`; LLVM-MinGW provides them but a Linux CI
  will need a clang + binutils toolchain.
- `make` on Windows depends on PowerShell availability.

## References

- `docs/architecture/BUILD_SYSTEM.md`
- `scripts/glacier.ps1`, `Makefile`, `rust-toolchain.toml`
- `REWRITE_AUDIT.md`
