# Glacier Kernel — Versioning Policy

- **Status:** Active for the Fusion series.
- **Related:** `docs/releases/FUSION_ROADMAP.md`,
  `docs/releases/PATCH_POLICY.md`, `ROADMAP.md`, `CHANGELOG.md`.

## 1. Scheme

Glacier Kernel uses semantic-style `MAJOR.MINOR.PATCH` versions:

| Component | Meaning |
|---|---|
| `MAJOR` | Fusion milestone line: `1` Boot & CPU, `2` Memory, `3` Execution/Scheduler/SMP, `4` Isolation/Processes/Hardware, `5` Integration/Storage/Stabilization |
| `MINOR` | Backward-compatible additions within a Fusion line, only when authorized by the maintainer |
| `PATCH` | Corrections without architectural or contract change (see `PATCH_POLICY.md`) |

The workspace manifest (`Cargo.toml`, `[workspace.package].version`) is the
single source of truth. All workspace crates inherit it with
`version.workspace = true`, and `glacier-kernel` exposes it as
`KERNEL_VERSION` from `CARGO_PKG_VERSION`. Documentation, changelog and tested
artifact reports must agree with that value before a release is authorized.

## 2. Current version

- The workspace is at **`1.0.0`** (Fusion 1.0.0, Boot & CPU Foundation).
- **No `1.0.0` release or Git tag exists.** The version identifies the work in
  progress; Fusion 1.0.0 is incomplete until QEMU/GRUB boot validation is
  executed and recorded (see `FUSION_1.0.0.md`).
- The prior foundation release `0.0.0` is recorded in `CHANGELOG.md` and
  `docs/releases/EPOCH_0.0.0.md`; it is not reused or retagged.

## 3. Branch and release rules

- `aurora` is the permanent development branch until GlacierOS public launch.
- Development never targets `main`; `main` was removed locally and remotely and
  the GitHub default branch is `aurora`.
- Feature/scoped branches such as `fusion/x.y.z` are not created.
- `aurora` is never force-pushed, force-with-lease pushed, reset with
  `--hard`, or history-rewritten.
- Releases are annotated Git tags created only after explicit maintainer
  authorization. No script, CI job or milestone automatically creates a tag.
- Pushing development commits to `origin/aurora` follows review of the diff,
  passing tests and synchronized documentation; publishing a release/tag is a
  separate maintainer decision.

## 4. Version bump timing

- The workspace version is set when work on a Fusion milestone starts (as done
  for `1.0.0`), not only at release time.
- A version is not declared released until:
  1. all acceptance criteria for that Fusion line are met with recorded
     evidence (including QEMU boot evidence where applicable);
  2. `docs/releases/FUSION_<version>.md` and `CHANGELOG.md` are updated;
  3. hashes/artifact evidence are recorded;
  4. the maintainer authorizes the release.
- Patch-level version bumps follow `PATCH_POLICY.md`.

## 5. Status vocabulary and claims

This policy inherits the status vocabulary from `ROADMAP.md` and
`docs/testing/TEST_MATRIX.md`: `PLANNED`, `DESIGNED`, `SCAFFOLDED`,
`IMPLEMENTED`, `BUILT`, `TESTED`, `QEMU-VALIDATED`, `HARDWARE-VALIDATED`,
`BLOCKED`, `DEFERRED`. A version number is never evidence of completion, and
build success is never behavioral evidence.
