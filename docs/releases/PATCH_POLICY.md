# Glacier Kernel — Patch Policy

- **Status:** Active for the Fusion series.
- **Related:** `VERSIONING.md`, `FUSION_ROADMAP.md`, `CONTRIBUTING.md`,
  `docs/testing/TEST_STRATEGY.md`.

## 1. What a patch release is

A patch release increments `PATCH` only (`MAJOR.MINOR.PATCH`):

- Example: `1.0.0` -> `1.0.1` for a correction on the Fusion 1.x Boot & CPU
  line.
- Patches fix defects, safety/robustness issues, build or test harness bugs,
  documentation errors that affect correctness, or missing evidence/tests for
  existing behavior.
- Patches do **not** add new subsystems, change the architecture, break the
  documented contracts, or claim functionality that was previously out of
  scope. Such work belongs to a minor/major milestone authorized by the
  maintainer.

## 2. When a patch is required

A patch is appropriate when:

- a host test, build check or (when tooling exists) QEMU boot test that should
  pass fails;
- a boundary/overflow/validation defect is found in the Multiboot2 parser, CPU
  policy, ELF/image checker or boot path;
- the kernel image no longer satisfies the documented ELF/Multiboot2 invariants;
- an exception/panic/serial path produces incorrect or misleading diagnostics;
- documentation contradicts the implementation or claims unsupported status.

A crash or boot failure without a reproducible case is first investigated and
documented; a patch is created only once the fix can be verified.

## 3. Patch process

1. Reproduce and record the failure (command, input/fixture, log or hash).
2. Implement the smallest fix consistent with surrounding code and contracts.
3. Add or extend a regression test where the defect is testable without missing
   hardware/boot tooling. For boot-only defects, document the QEMU scenario and
   mark it `NOT RUN`/`BLOCKED` until the tooling is available.
4. Run the full host verification pipeline:
   `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/glacier.ps1 verify`.
5. When QEMU/GRUB tooling is available, run the boot matrix and archive
   serial/debugcon logs, commands, versions and SHA-256 hashes.
6. Update `CHANGELOG.md` under the relevant version and, when a version is
   being prepared for authorization, the corresponding report in
   `docs/releases/`.
7. Review the diff for secrets, generated files and unrelated changes.
8. Commit on `aurora`; push to `origin/aurora` after review and passing tests.
9. Only with explicit maintainer authorization, bump the workspace version,
   update lock/evidence and create the annotated tag.

## 4. Rules and prohibitions

- Never force-push, force-with-lease, reset `--hard`, or rewrite published
  history to deliver a patch.
- Never create `fusion/x.y.z` branches; work stays on `aurora`.
- Never merge `aurora` into `main` or recreate `main`.
- Never install tooling or change machine-wide configuration without
  maintainer authorization; if boot tooling is missing, continue host-side
  work and keep boot tests honestly marked `BLOCKED`.
- Never claim QEMU or hardware validation without an actual recorded run; never
  claim physical-hardware validation from QEMU results.
- No empty placeholder directories, no fake subsystems, no silent fallbacks
  that turn validation failures into apparent success.
- Scripts must remain ASCII-only and PowerShell 5.1 compatible.
- Preserve the license (`GPL-3.0-only` pending maintainer confirmation) and
  third-party provenance in `UPSTREAM_SOURCES.md`.

## 5. Security and robustness fixes

Safety defects in parser bounds, integer overflow, descriptor tables,
interrupt frames, page-table setup or formatting must be treated as patch
candidates regardless of how small the trigger is. If a fix changes a public
contract or requires a new subsystem, it is promoted to the appropriate
Fusion milestone instead of being forced into a patch.
