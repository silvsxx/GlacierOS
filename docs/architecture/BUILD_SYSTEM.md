# Glacier Kernel — Build System and Toolchain

- **Status:** IMPLEMENTED for Epoch 0.0.0 (host tooling, freestanding kernel
  crate build, probes, verification pipeline). Boot/ISO/QEMU targets planned for
  Epoch 0.1.0.
- **Related:** ADR-0004, `REWRITE_AUDIT.md`, `scripts/glacier.ps1`, `Makefile`

## 1. Toolchain

| Component | Requirement | Notes |
|---|---|---|
| Rust | `1.95.0`, edition 2024 | Pinned in `rust-toolchain.toml` with `rustfmt`, `clippy`, target `x86_64-unknown-none` |
| Kernel target | `x86_64-unknown-none` | freestanding, no `std`, no host runtime, no allocator |
| Host tool target | host triple (Windows MSVC on this machine) | only `tools/glacier-doctor` |
| C++ cross-compiler | `clang++` with `--target=x86_64-unknown-none-elf` | LLVM-MinGW `g++` produces PE/COFF and is rejected for kernel objects |
| Assembly | `clang --target=x86_64-unknown-none-elf` | AT&T syntax probes |
| ELF inspection | `readelf`, `objdump` | LLVM-MinGW provides them; binutils also works |
| Task runner | PowerShell 5.1+ (`scripts/glacier.ps1`); GNU Make 4.x delegation | Script kept ASCII-only for PS 5.1 |
| Boot tools (Epoch 0.1.0) | `qemu-system-x86_64`, `grub-mkrescue`, `grub-file`, `xorriso` | **Currently missing on this host** |

Why pin 1.95.0: the host's default `stable` Rust toolchain is broken
("rustc.exe ... is not applicable to the toolchain"); pinning is required for
reproducibility regardless. `rustup` resolves the pinned toolchain from
`rust-toolchain.toml`; if it is not installed, `rustup` downloads it (network
required once) or the developer installs `rustup toolchain install 1.95.0`.

### 1.1 Kernel build flags (Rust)

- Target: `x86_64-unknown-none` (explicitly passed; never a global default so
  host tools are not affected).
- Release profile: `panic = "abort"`, `opt-level = "s"` (workspace root
  `Cargo.toml`). Debug builds use default unwind; the bootable profile and
  linker script are introduced in Epoch 0.1.0.
- No `std`, no `alloc`, no external crates. `unsafe` forbidden in host tooling.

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
Cargo.toml            workspace: core/kernel, tools/glacier-doctor
rust-toolchain.toml   pinned toolchain
.cargo/config.toml    target-dir = build/cargo
Cargo.lock            committed lockfile (no third-party deps in 0.0.0)
build/                git-ignored outputs
  cargo/              Cargo target directory (host + kernel artifacts)
  probe/              toolchain probe objects
  reports/verify.log  recorded verification output
  iso/, qemu/         planned (Epoch 0.1.0)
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
| `scripts/glacier.ps1 check` | `make check` | `cargo check` host tool + kernel (target `x86_64-unknown-none`) |
| `scripts/glacier.ps1 clippy` | `make clippy` | clippy `-D warnings` for host tool and kernel |
| `scripts/glacier.ps1 test` | `make test` | `cargo test -p glacier-doctor` (host unit tests) |
| `scripts/glacier.ps1 probes` | `make probes` | C++20/asm freestanding compile + ELF inspection |
| `scripts/glacier.ps1 build` | `make build` | release build of tool + kernel crate for `x86_64-unknown-none` |
| `scripts/glacier.ps1 verify` | `make verify` | doctor → fmt-check → check → clippy → test → build → probes; logs to `build/reports/verify.log` |
| `scripts/glacier.ps1 clean` | `make clean` | removes `build/` only |

Windows invocation: `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/glacier.ps1 <command>`.

Targets that must **not** exist yet: `iso`, `qemu`, `qemu-debug` (only created
when they actually work in Epoch 0.1.0).

## 4. CI

No remote/CI provider is configured yet. The `verify` pipeline is designed to
map directly onto CI jobs (fmt, clippy, check, host test, freestanding build,
ELF probe inspection). QEMU jobs will be added in Epoch 0.1.0 and must be marked
skipped-with-reason when virtualization is unavailable — never simulated as
passing. CI deferred (see `REWRITE_AUDIT.md` R-08, D-07).

## 5. GlacierConfig (model only — not implemented)

`GlacierConfig` is the planned project-owned configuration mechanism, inspired
conceptually by Kconfig but with its own format/parser. It is **not implemented
in Epoch 0.0.0**; no config parser or generated config header exists.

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

Until then, Epoch 0.0.0 has no configurable options beyond the fixed workspace
profiles.

## 6. Toolchain verifier (`tools/glacier-doctor`)

Host-only Rust binary (std, no third-party crates) that probes external tools
and the active Rust target:

- Required for Epoch 0.0.0: `rustup`, `rustc`, `cargo`, `cargo fmt`,
  `cargo clippy`, `clang++`, `readelf`, target `x86_64-unknown-none`.
- Optional: `make`, `git`.
- Boot-epoch (reported missing until installed; failure with `--boot`):
  `qemu-system-x86_64`, `grub-mkrescue`, `grub-file`, `xorriso`.
- Exit codes: 0 all required pass; 1 required failure; 2 bad CLI.
- Unit tests cover output parsing, target detection, evaluation/strict mode and
  the tool table.
