# Upstream Sources and Provenance

- **Policy:** Every piece of third-party material incorporated into this
  repository must be recorded here with origin, official URL, version/commit,
  license, files used, modifications, license compatibility and justification.
  No code from Linux or any other kernel/OS is copied into Glacier Kernel.
- **Fusion 1.0.0 status:** No third-party source code is bundled. The Cargo
  workspace has zero external crate dependencies (all workspace members depend
  only on `core`/local path crates). The only third-party text incorporated is
  the GPL-3.0 license text. QEMU/GRUB/xorriso are still not installed, so no
  new external tool version/origin needs recording yet.

## 1. Incorporated material

| ID | Material | Origin / URL | Version / date | License | Files | Modifications | Justification |
|---|---|---|---|---|---|---|---|
| UP-001 | GNU General Public License v3 text | <https://www.gnu.org/licenses/gpl-3.0.txt> (Free Software Foundation) | GPL v3, 29 June 2007; fetched 2026-12-23 | GPL-3.0 (verbatim license text) | `LICENSE` | None; line endings normalized to LF; SHA-256 `3972dc9744f6499f0f9b2dbf76696f2ae7ad8af9b23dde66d6af86c9dfb36986` | Project license text; required for GPL-3.0-only distribution |

## 2. External tools (not bundled, not copied)

These tools are used from the development environment; nothing from them is
placed in the repository.

| Tool | Role | Status / version on audit host | License (upstream) | Notes |
|---|---|---|---|---|
| Rust toolchain (`rustc`, `cargo`, `rustfmt`, `clippy` via `rustup`) | Compiler/build/format/lint | Pinned 1.95.0 (rustc 1.95.0, 2026-04-14); host default `stable` is broken and unused | MIT OR Apache-2.0 | Toolchain only; no Rust standard library code linked into kernel (`no_std`, `x86_64-unknown-none`) |
| LLVM / clang / clang++ / readelf / objdump (LLVM-MinGW 20261020) | C++20/asm cross-compiler and ELF inspection | clang 23.1.4; `llvm-objdump.exe` used for disassembly | Apache-2.0 WITH LLVM-exception (clang/LLVM); LLVM-MinGW packaging terms apply to the distribution | Used for `--target=x86_64-unknown-none-elf` probes, ELF inspection and kernel disassembly |
| GNU Make (ezwinports) | Optional Makefile front-end | 4.4.1 | GPL-3.0-or-later | Delegates to `scripts/glacier.ps1` |
| Git for Windows | Version control | 2.55.0.windows.3 | GPL-2.0-only (Git) | Local repository only |
| GNU GRUB 2 (`grub-mkrescue`, `grub-file`) | Bootloader / ISO tooling | **NOT INSTALLED** on audit host | GPL-3.0-or-later | Required for Fusion 1.0.0 boot validation; record exact version/package origin then; external dependency, not copied |
| QEMU (`qemu-system-x86_64`) | Boot/integration validation VM | **NOT INSTALLED** on audit host | GPL-2.0-only (QEMU) | Required for Fusion 1.0.0 boot validation; record exact version/package origin/source when installed |
| xorriso | ISO 9660 backend for grub-mkrescue | **NOT INSTALLED** on audit host | GPL-3.0-or-later | Required for Fusion 1.0.0 boot validation; record version/origin then |

## 3. Reference documents (concepts only, no code)

| Reference | Use in Fusion 1.0.0 |
|---|---|
| Multiboot2 Specification 2.0, GNU GRUB — <https://www.gnu.org/software/grub/manual/multiboot2/multiboot.html> | Protocol facts (header, machine state, boot info tags) for ADR-0003, `docs/boot/MULTIBOOT2.md`, `BOOT_HANDOFF_CONTRACT.md`, `lib/glacier-boot/src/multiboot2.rs` |
| GRUB Manual — <https://www.gnu.org/software/grub/manual/grub/grub.html> | Planned GRUB 2 ISO usage (blocked on missing tooling) |
| Rust platform support `x86_64-unknown-none` — <https://doc.rust-lang.org/rustc/platform-support/x86_64-unknown-none.html> | Freestanding target assumption |
| Linux kernel documentation: driver model, Kconfig, Kbuild | Conceptual inspiration for device model, configuration and build organization only; **no code copied** |
| QEMU documentation | Planned validation profiles (blocked on missing QEMU) |

## 4. Entry template for future third-party material

```text
ID:
Material:
Origin / official URL:
Version / commit / tag:
License:
Files used:
Modifications:
License compatibility with GPL-3.0-only:
Necessity / justification:
Approval (maintainer, date):
```
