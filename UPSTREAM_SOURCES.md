# Upstream Sources and Provenance

- **Policy:** Every piece of third-party material incorporated into this
  repository must be recorded here with origin, official URL, version/commit,
  license, files used, modifications, license compatibility and justification.
  No code from Linux or any other kernel/OS is copied into Glacier Kernel.
- **Fusion 1.0.0 status:** No third-party source code is bundled. The Cargo
  workspace has zero external crate dependencies (all workspace members depend
  only on `core`/local path crates). The only third-party text incorporated is
  the GPL-3.0 license text. QEMU 11.2.0 is present on the development host (not
  on `PATH`); GRUB 2 ISO tooling and xorriso are still not installed, so their
  versions/origins remain to be recorded after authorized installation.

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
| GNU GRUB 2 EFI (`grubx64.efi` monolithic + `x86_64-efi` modules) | Bootloader for UEFI + Multiboot2 boot | Fetched from Ubuntu noble `grub-efi-amd64-bin_2.12-1ubuntu7_amd64.deb`, extracted into git-ignored `build/boottools/grub/` | GPL-3.0-or-later (GRUB); package terms apply to the .deb distribution | External dependency, not copied; not built by this project; used only for QEMU/OVMF boot validation. Recorded per package below. |
| `grub-efi-amd64-bin` Ubuntu package | GRUB 2 EFI binary + modules source package | `2.12-1ubuntu7` from `https://archive.ubuntu.com/ubuntu/pool/main/g/grub2-unsigned/grub-efi-amd64-bin_2.12-1ubuntu7_amd64.deb`; SHA-256 `07EF0179D3CFA36ADC9F75F7710984AA5693CB587B319B2C7F48FCDA939BE703` (matches Ubuntu noble Packages index) | GPL-3.0-or-later (GRUB) | Extracted `usr/lib/grub/x86_64-efi/monolithic/grubx64.efi` plus `x86_64-efi/*.mod` modules and `command.lst`/`moddep.lst`/`fs.lst`/`partmap.lst` dependency lists |
| QEMU (`qemu-system-x86_64`, `qemu-img`) | Boot/integration validation VM | Installed, off `PATH`: 11.2.0 at `C:\Program Files\qemu\qemu-system-x86_64.exe` (selected via `-QemuPath`/`GLACIER_QEMU`) | GPL-2.0-only (QEMU) | External dependency, not copied; OVMF/edk2 firmware from the same installation (`share\edk2-x86_64-code.fd`, `share\edk2-i386-vars.fd`) |
| xorriso (MSYS2 `msys/xorriso` package + runtime DLLs) | ISO 9660 El Torito backend for UEFI bootable ISO | `xorriso 1.5.8.pl02` from MSYS2 package `xorriso-1.5.8.2-1-x86_64` (SHA-256 `D97AED8EA0BE8A247AF5487AA3FC0790FCF488DA9FC5C4964E7D73E5542B1036`) plus `msys2-runtime` 3.6.9-2, `libbz2` 1.0.8-5, `libiconv` 1.19.1-1, `libreadline` 8.3.006-2, `ncurses` 6.6-2, `zlib` 1.4-1 from `https://repo.msys2.org/msys/x86_64/`; extracted into git-ignored `build/boottools/xorriso/` | GPL-3.0-or-later (xorriso); MSYS runtime DLL terms apply to their packages | External dependency, not copied; run via `scripts/glacier.ps1 iso` with MSYS path conversion |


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
