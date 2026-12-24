# Glacier Kernel — Build System and Toolchain

- **Status:** IMPLEMENTED for Fusion 1.0.0 (host tooling, boot library,
  image checker, boot-log validator, linked x86_64 kernel ELF, GRUB config,
  ISO/QEMU script commands, probes, verification pipeline). ISO/QEMU execution
  remains **BLOCKED** on missing GRUB/xorriso tooling (QEMU 11.2.0 exists off
  `PATH`); no Make target or successful ISO/QEMU run exists yet.
- **Related:** ADR-0004, `REWRITE_AUDIT.md`, `scripts/glacier.ps1`, `Makefile`,
  `docs/releases/FUSION_1.0.0.md`

## 1. Toolchain

| Component | Requirement | Notes |
|---|---|---|
| Rust | `1.95.0`, edition 2024 | Pinned in `rust-toolchain.toml` with `rustfmt`, `clippy`, target `x86_64-unknown-none` |
| Kernel target | `x86_64-unknown-none` | freestanding, no `std`, no host runtime, no allocator |
| Boot library | `x86_64-unknown-none` and host tests | `lib/glacier-boot` (`#![no_std]`, `#![forbid(unsafe_code)]`) |
| Host tool targets | host triple (Windows MSVC on this machine) | `tools/glacier-doctor`, `tools/glacier-imagecheck`, `tools/glacier-bootcheck` |
| C++ cross-compiler | `clang++` with `--target=x86_64-unknown-none-elf` | LLVM-MinGW `g++` produces PE/COFF and is rejected for kernel objects |
| Assembly | `clang --target=x86_64-unknown-none-elf` | AT&T syntax probes; kernel entry/stubs use Rust `global_asm!` |
| ELF inspection | `readelf`, `objdump` | LLVM-MinGW provides them; binutils also works. Use sibling `llvm-objdump.exe` from PowerShell because the PATH `objdump` wrapper is not executable there |
| Task runner | PowerShell 5.1+ (`scripts/glacier.ps1`); GNU Make 4.x delegation | Script kept ASCII-only for PS 5.1 |
| Boot tools (Fusion 1.0.0) | `qemu-system-x86_64`, `grub-mkrescue`, `grub-file`, `xorriso` | QEMU 11.2.0 installed at `C:\Program Files\qemu\` but **off `PATH`**; `grub-mkrescue`, `grub-file`, `xorriso` **missing** (`mcopy`, `mformat` optional and absent) |

Why pin 1.95.0: the host's default `stable` Rust toolchain is broken
("rustc.exe ... is not applicable to the toolchain"); pinning is required for
reproducibility regardless. `rustup` resolves the pinned toolchain from
`rust-toolchain.toml`; if it is not installed, `rustup` downloads it (network
required once) or the developer installs `rustup toolchain install 1.95.0`.

### 1.1 Kernel build flags (Rust)

- Target: `x86_64-unknown-none` (explicitly passed; never a global default so
  host tools are not affected).
- Release profile: `panic = "abort"`, `opt-level = "s"` (workspace root
  `Cargo.toml`).
- `.cargo/config.toml` for `x86_64-unknown-none`: `-C relocation-model=static`,
  `-C panic=abort`, `-C force-frame-pointers=yes`,
  `-C link-arg=-Tcore/kernel/linker.ld`. The kernel crate builds both an rlib
  anchor and the linked binary `glacier-kernel` (entry `_start32`, loaded at
  1 MiB).
- No `std`, no `alloc`, no external crates. `unsafe` forbidden in host tools and
  the boot library; kernel `unsafe` blocks are documented and confined to
  privileged boot/CPU/serial code.

### 1.2 C++20 freestanding flags (probe-validated)

```text
clang++ --target=x86_64-unknown-none-elf -std=c++20 -ffreestanding
        -fno-exceptions -fno-rtti -fno-use-cxa-atexit -fno-threadsafe-statics
        -mno-red-zone -mcmodel=kernel -Wall -Wextra -Werror -c
```

Assembly probe:

```text
clang --target=x86_64-unknown-none-elf -c
```

The `probes` task compiles `tests/toolchain/cpp_probe.cpp` and
`tests/toolchain/asm_probe.S` into `build/probe/`, then uses `readelf` to assert:
ELF64 x86-64 relocatable objects; C++ object has no undefined symbols, no
`.init_array`/`.ctors`/`.dtors`; assembly probe defines `glacier_asm_probe`.
These files are toolchain probes only and are never linked into the kernel.

## 2. Workspace and outputs

```text
Cargo.toml            workspace: core/kernel, lib/glacier-boot,
                      tools/glacier-doctor, tools/glacier-imagecheck,
                      tools/glacier-bootcheck
boot/grub/grub.cfg    GRUB 2 test configuration (external GRUB not bundled)
rust-toolchain.toml   pinned toolchain (Rust 1.95.0)
.cargo/config.toml    target-dir = build/cargo; kernel target rustflags + linker script
Cargo.lock            committed lockfile (zero third-party crates)
build/                git-ignored outputs
  cargo/              Cargo target directory (host + kernel artifacts)
  probe/              toolchain probe objects
  reports/verify.log  recorded verification output
  reports/kernel-disasm.txt, kernel-entry32-disasm.txt  inspection outputs (not committed)
  iso/                staged GRUB tree + glacier.iso (blocked: GRUB/xorriso missing)
  qemu/<profile>/<timestamp>/  serial.log, debugcon.log, bootcheck.log, run.json
```

Reproducibility rules:

- pinned toolchain and committed `Cargo.lock`;
- all compiler flags in one script (`scripts/glacier.ps1`) and documented here;
- no hard-coded absolute developer paths in project files; the script resolves
  the repository root from its own location;
- missing tools are reported by `glacier-doctor` with a clear message; the
  verification pipeline fails rather than skipping required checks;
- build does not require WSL.

## 3. Commands

Single source of truth: `scripts/glacier.ps1`. `Makefile` delegates every
target to it (no duplicated logic).

| Command | Make target | What it runs |
|---|---|---|
| `scripts/glacier.ps1 help` | `make help` | usage |
| `scripts/glacier.ps1 doctor` | `make doctor` | `cargo run -p glacier-doctor` (`-Boot` also requires GRUB/QEMU) |
| `scripts/glacier.ps1 fmt` | `make fmt` | `cargo fmt --all` |
| `scripts/glacier.ps1 fmt-check` | `make fmt-check` | `cargo fmt --all -- --check` |
| `scripts/glacier.ps1 check` | `make check` | `cargo check` boot library + host tools + kernel (target `x86_64-unknown-none`) |
| `scripts/glacier.ps1 clippy` | `make clippy` | clippy `-D warnings` for boot library/host tools and kernel |
| `scripts/glacier.ps1 test` | `make test` | `cargo test` for `glacier-boot` (27 tests), `glacier-doctor` (6 tests), `glacier-imagecheck` (0 tests), `glacier-bootcheck` (10 tests) |
| `scripts/glacier.ps1 probes` | `make probes` | C++20/asm freestanding compile + ELF inspection |
| `scripts/glacier.ps1 build` | `make build` | release build of host tools + linked kernel ELF for `x86_64-unknown-none`; `readelf` audit and `glacier-imagecheck` |
| `scripts/glacier.ps1 iso` | — (Make target absent until boot works) | checks GRUB/xorriso tooling; if present stages `build/iso/root/`, runs `grub-file --is-x86-multiboot2`, `grub-mkrescue`; currently fails honestly with missing-tool list and creates no ISO |
| `scripts/glacier.ps1 qemu` / `qemu-debug` | — (Make targets absent until boot works) | boots an existing ISO with profile `qemu-minimal` / `qemu-debug`, captures serial/debugcon, validates via `glacier-bootcheck`, classifies result, writes `run.json`; accepts `-QemuPath`, `-IsoPath`, `-TimeoutSeconds` (fails honestly if ISO/tool missing); currently unexecuted |
| `scripts/glacier.ps1 verify` | `make verify` | doctor -> fmt-check -> check -> clippy -> test -> build -> probes; logs to `build/reports/verify.log` |
| `scripts/glacier.ps1 clean` | `make clean` | removes `build/` only |

Windows invocation: `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/glacier.ps1 <command>`.

Make targets that must **not** exist yet: `iso`, `qemu`, `qemu-debug` (only
added when boot tooling is installed and they actually work end-to-end).
`verify` passes host-side and explicitly notes that QEMU boot validation is
**not** performed.

## 4. CI

No CI provider is configured yet (origin exists at `origin/aurora`, but no CI
workflow exists). The `verify` pipeline maps directly onto CI jobs (fmt, clippy,
check, host tests, freestanding build, ELF/Multiboot2 image checks, probes).
QEMU jobs must be added only when they actually run and must be marked
skipped-with-reason when tooling/virtualization is unavailable — never
simulated as passing. CI remains deferred (see `REWRITE_AUDIT.md` R-08, D-07).

## 5. GlacierConfig (model only — not implemented)

`GlacierConfig` is the planned project-owned configuration mechanism, inspired
conceptually by Kconfig but with its own format/parser. It is **not implemented
in Fusion 1.0.0**; no config parser or generated config header exists.

Planned properties:

- Input: a repository-tracked configuration file (format chosen in the Epoch
  that first needs compile-time options; requires ADR before implementation).
- Options: architecture selection (initially only `x86_64`), feature toggles
  (drivers, subsystems), log level, debug options, test options.
- Validation: dependency rules (`select`/`depends on`-like constraints) checked
  with clear error messages; invalid or conflicting combinations fail the build.
- Output: generated Rust `cfg`/constants (and C/C++ header if shared symbols
  need them) under `build/generated/`, never hand-edited in source.
- Reproducibility: resolved configuration recorded in the build report; unknown
  options rejected.

Until then, Fusion 1.0.0 has no configurable options beyond the fixed workspace
profiles and target rustflags.

## 6. Toolchain verifier (`tools/glacier-doctor`)

Host-only Rust binary (std, no third-party crates) that probes external tools
and the active Rust target:

- Required for Fusion 1.0.0 host workflow: `rustup`, `rustc`, `cargo`,
  `cargo fmt`, `cargo clippy`, `clang++`, `readelf`, target
  `x86_64-unknown-none`.
- Optional: `make`, `git`.
- Boot validation (reported missing until resolvable on `PATH`; failure with
  `--boot`): `qemu-system-x86_64`, `grub-mkrescue`, `grub-file`, `xorriso`.
  On the current host QEMU 11.2.0 exists off `PATH`; the other three are not
  installed. The QEMU harness can use `-QemuPath`/`GLACIER_QEMU` instead of
  modifying `PATH`.
- Exit codes: 0 all required pass; 1 required failure; 2 bad CLI.
- Unit tests cover output parsing, target detection, evaluation/strict mode and
  the tool table.
