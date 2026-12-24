# Glacier Kernel — Rewrite Audit (Epoch 0.0.0)

- **Date:** 2026-12-23
- **Auditor:** AI engineering agent (Epoch 0.0.0 execution)
- **Scope:** non-destructive audit of `C:\glacieros-package` before any modification
- **Method:** filesystem listing, `git` inspection, license check, toolchain probes

## 1. Repository state found

| Item | Finding |
|---|---|
| Workspace directory | `C:\glacieros-package` existed and was **completely empty** (0 files, 0 subdirectories) |
| Git repository | **None.** `git status` / `git log` / `git remote` failed with `not a git repository`; the harness metadata claimed the directory was a git repo, which was verified to be wrong |
| Branches / remotes / tags | None (no `.git`) |
| Submodules | None |
| `Cargo.toml` / `Cargo.lock` | None |
| `Makefile` / scripts | None |
| `LICENSE` | **Absent** — no existing license text to preserve |
| `README` / docs / assets | None |
| Code of any previous generation | None (no GBoot, no old kernel entry path, no legacy sources) |
| CI configuration | None |
| Generated artifacts / secrets | None (directory empty) |

### Consequence

This is a **greenfield** start, not a rewrite of an existing tree. There is no
legacy code to archive, no history to preserve, no remote to reconcile and no
user work at risk. The "legacy vs new" split and legacy archival plan in the
master prompt are therefore **not applicable** to this workspace; they remain
applicable if an old Glacier tree is ever imported into this repository.

## 2. Git operations performed (non-destructive)

- `git init -b main` in the empty workspace (local only; **no remote configured**).
- No commits existed before the Epoch 0.0.0 commit; no history was rewritten.
- No tags, no push, no force operations.
- Global git identity already configured on this machine (`Isaque <zackknynn@gmail.com>`); not modified.

## 3. License

- No `LICENSE` existed, so nothing could conflict with the planned direction.
- The project direction in the master prompt is **GPL-3.0-only**.
- Action taken in Epoch 0.0.0: added the verbatim GNU GPL v3 text (29 June 2007)
  from `https://www.gnu.org/licenses/gpl-3.0.txt`, fetched 2026-12-23
  (SHA-256 of `LICENSE`: `3972dc9744f6499f0f9b2dbf76696f2ae7ad8af9b23dde66d6af86c9dfb36986`).
- All original Glacier files use SPDX identifier `GPL-3.0-only` in package
  manifests; per-file SPDX headers are deferred until the maintainer confirms
  the policy (see `UPSTREAM_SOURCES.md`).
- **Open decision for maintainer:** confirm `GPL-3.0-only` as the repository
  license (the canonical GPL-3.0 text alone does not distinguish `only` from
  `or-later`; that is expressed in manifests and, later, in file headers).

## 4. Legacy inventory

No legacy files exist in the workspace. The only "historical" material is the
master engineering prompt itself, which lives outside the repository.

## 5. Environment and toolchain detected

| Tool | Status | Version / path |
|---|---|---|
| OS | OK | Windows, PowerShell 5.1 compatible script; `C:\glacieros-package` |
| Host default Rust (`stable`) | **BROKEN** | `stable-x86_64-pc-windows-msvc` fails with "the 'rustc.exe' binary ... is not applicable to the toolchain"; not repaired (host-global state left untouched) |
| Rust `1.95.0-x86_64-pc-windows-msvc` | OK | rustc 1.95.0 (59807616e 2026-04-14), cargo 1.95.0; has `rust-std-x86_64-unknown-none`, `rustfmt`, `clippy` |
| Rust `1.85.1-x86_64-pc-windows-msvc` | OK | older fallback; unused |
| Rust target `x86_64-unknown-none` | OK for 1.95.0 | pinned via repo `rust-toolchain.toml` |
| clang / clang++ (LLVM-MinGW 20261020) | OK | clang 23.1.4; cross-compiles ELF64 bare-metal objects with `--target=x86_64-unknown-none-elf` |
| readelf / objdump (LLVM-MinGW) | OK | LLVM 23.1.4 |
| `g++` (LLVM-MinGW) | Present but **not suitable** | targets `x86_64-w64-windows-gnu` (COFF/PE), not bare-metal ELF; C++ probe uses `clang++ --target=x86_64-unknown-none-elf` |
| GNU Make | OK | 4.4.1 (ezwinports); Makefile delegates to PowerShell |
| git | OK | 2.55.0.windows.3 |
| Python | Present (WindowsApps alias) | not used by build; version not probed |
| `qemu-system-x86_64` | **MISSING** | needed from Epoch 0.1.0 |
| `grub-mkrescue`, `grub-file` | **MISSING** | needed from Epoch 0.1.0 |
| `xorriso` | **MISSING** | needed from Epoch 0.1.0 |
| `mtools` / `mformat` | Not found | optional; needed only if GRUB ISO tooling requires it |
| WSL | Not checked / not required | the workflow runs natively on Windows |

The verification tool `tools/glacier-doctor` reproduces this table
(`scripts/glacier.ps1 doctor`).

## 6. Risks and divergences

| ID | Risk / divergence | Impact | Mitigation in Epoch 0.0.0 |
|---|---|---|---|
| R-01 | Harness metadata said "is a git repo", but directory was empty and had no `.git` | None if handled explicitly | Documented here; fresh `git init -b main`; no assumption of prior history |
| R-02 | Default `stable` Rust toolchain on this host is corrupt | Builds could fail or use the wrong compiler | Repo pins `1.95.0` via `rust-toolchain.toml`; `glacier-doctor` checks active toolchain + target |
| R-03 | No QEMU / GRUB / xorriso installed | Epoch 0.1.0 boot validation cannot run yet | Declared as boot-epoch missing in `glacier-doctor`; Epoch 0.1.0 is blocked until these are installed or supplied |
| R-04 | No `LICENSE` existed | "Preserve license" cannot be satisfied literally | Verbatim GPL-3.0 text added; maintainer must confirm `GPL-3.0-only` |
| R-05 | LLVM-MinGW `g++` produces PE/COFF, not ELF | Would silently produce wrong objects if used as kernel C++ compiler | C++ probe explicitly uses `clang++ --target=x86_64-unknown-none-elf` and verifies ELF64/x86-64 |
| R-06 | No physical hardware validation possible here | Cannot claim hardware support | Nothing claimed; hardware campaign is separate and post-1.0.0 |
| R-07 | Windows PowerShell 5.1 reads UTF-8 without BOM as ANSI | Non-ASCII characters in `.ps1` break parsing (observed once with an em-dash) | `scripts/glacier.ps1` kept strictly ASCII; failure fixed and verified |
| R-08 | No remote / CI configured | No automated remote verification | Local `verify` pipeline is authoritative for Epoch 0.0.0; CI deferred |

## 7. Planned directory tree

The target tree from the master prompt is adopted as the long-term structure.
Only directories with real content are created; no empty placeholder folders are
committed.

```text
glacier-kernel/                     (this repository)
├── .cargo/config.toml              [exists] build dir = build/cargo
├── .gitignore                      [exists]
├── Cargo.toml                      [exists] workspace: core/kernel + tools/glacier-doctor
├── Cargo.lock                      [exists] generated, committed
├── LICENSE                         [exists] GPL-3.0 verbatim text
├── Makefile                        [exists] delegates to scripts/glacier.ps1
├── README.md                       [exists]
├── ARCHITECTURE.md                 [exists]
├── ROADMAP.md                      [exists]
├── CHANGELOG.md                    [exists]
├── CONTRIBUTING.md                 [exists]
├── SECURITY.md                     [exists]
├── UPSTREAM_SOURCES.md             [exists]
├── REWRITE_AUDIT.md                [exists] this file
├── rust-toolchain.toml             [exists] pins Rust 1.95.0 + x86_64-unknown-none
├── core/
│   └── kernel/                     [exists] glacier-kernel crate (no_std, rlib, SCAFFOLDED)
├── tools/
│   └── glacier-doctor/             [exists] host toolchain verifier + unit tests
├── scripts/
│   └── glacier.ps1                 [exists] primary task runner
├── tests/
│   └── toolchain/                  [exists] cpp_probe.cpp, asm_probe.S (toolchain probes only)
├── docs/
│   ├── architecture/               [exists] ABI, DRIVER_MODEL, MEMORY_MODEL, BUILD_SYSTEM, BOOT_HANDOFF_CONTRACT
│   ├── boot/                       [exists] GRUB_MULTIBOOT2.md, MULTIBOOT2.md
│   ├── decisions/                  [exists] ADR-0001..ADR-0004
│   ├── testing/                    [exists] TEST_STRATEGY.md, TEST_MATRIX.md
│   ├── requirements/               [exists] TRACEABILITY.md
│   └── releases/                   [exists] EPOCH_0.0.0.md
├── boot/                           [planned] grub/, multiboot2/, entry/   (Epoch 0.1.0)
├── arch/x86_64/                    [planned] cpu/, descriptors/, ...      (Epoch 0.1.0+)
├── memory/                         [planned]                             (Epoch 0.4.0)
├── hardware/                       [planned]                             (Epoch 0.5.0)
├── drivers/                        [planned]                             (Epoch 0.6.0+)
├── subsystems/                     [planned]                             (Epoch 0.9.0+)
├── interfaces/                     [planned]                             (Epoch 0.8.0+)
└── lib/ config/                    [planned] when consumed by real code
```

## 8. Transition plan (Epoch 0.0.0 → 0.1.0)

1. Maintainer reviews this audit and `docs/releases/EPOCH_0.0.0.md`.
2. Maintainer confirms license policy (`GPL-3.0-only`).
3. Install or provide QEMU and GRUB 2 ISO tooling (`grub-mkrescue`, `grub-file`,
   `xorriso`); record versions and package origins in `UPSTREAM_SOURCES.md`.
4. Only then start Epoch 0.1.0: Multiboot2 header + i386 protected-mode entry
   trampoline to long mode, linker script, serial/debugcon log, QEMU smoke test.
5. No code from other kernels will be imported; any future third-party code
   requires an `UPSTREAM_SOURCES.md` entry and maintainer approval.

## 9. Rollback plan

- The workspace was empty before this Epoch, so there is no prior state to lose.
- To discard Epoch 0.0.0 entirely: remove the created files and `.git`
  directory (or `git checkout` / delete the local commit). No remote exists, so
  nothing external is affected.
- Generated artifacts live only under `build/` (git-ignored) and can be removed
  with `scripts/glacier.ps1 clean`.
- Host-global state was not modified (no toolchain reinstall, no PATH changes,
  no global git config changes, no new global packages).

## 10. Decisions still needing maintainer validation

| ID | Decision | Current position |
|---|---|---|
| D-01 | License identifier `GPL-3.0-only` | Adopted in manifests; canonical text added; needs explicit maintainer confirmation |
| D-02 | First boot path: Multiboot2 i386 protected-mode + trampoline, BIOS/GRUB2 first | Recommended in ADR-0003; UEFI amd64 path deferred |
| D-03 | Toolchain pin to Rust 1.95.0 | Implemented in `rust-toolchain.toml` due to broken host default |
| D-04 | C++ compiler: `clang++ --target=x86_64-unknown-none-elf` | Implemented for probes; LLVM-MinGW `g++` rejected for kernel objects |
| D-05 | Physical frame allocator / heap algorithms | Deferred to Epoch 0.4.0 with a dedicated ADR (see `MEMORY_MODEL.md`) |
| D-06 | GlacierConfig format | Documented model only; implementation deferred |
| D-07 | CI provider/workflow | Deferred until a remote exists |
