# Security Policy — Glacier Kernel

- **Fusion 1.0.0 status:** the kernel image is implemented and host-validated
  but has **not** been boot-validated in QEMU/GRUB and there is no released
  version (see `docs/releases/FUSION_1.0.0.md`); no supported release exists
  yet; this document defines how security issues will be handled from now on.

## 1. Reporting a vulnerability

- **Do not** publish exploit details, crash dumps containing sensitive data, or
  proof-of-concept code in public issues, discussions or logs before a fix and
  coordinated disclosure.
- A private reporting channel (e.g. private vulnerability reporting on the
  eventual hosting platform or a maintainer security contact) must be
  established by the maintainer. **No security contact address or repository
  remote is configured at Epoch 0.0.0**; until one exists, contact the
  maintainer directly through the channel used for project coordination.
- Include: affected version/commit, component, environment (QEMU version and
  profile, or physical hardware model/firmware if applicable), reproduction
  steps, observed vs expected result, relevant serial/debugcon logs, and
  whether the issue is already public.

## 2. What counts as sensitive

- Secrets of any kind: tokens, passwords, private keys, signing keys,
  credentials, `.env` contents, private certificates.
- Unfixed vulnerability details or exploit code.
- Personal data from logs or hardware inventories.
- Do not include secrets or credentials in issues, commits, logs or build
  artifacts. Never commit real secrets; the repository must stay free of them.

## 3. Handling process

1. Maintainer acknowledges the report and restricts access to details.
2. Triage: severity, affected versions/commits, component, preconditions,
   impact, attack surface.
3. Root-cause analysis and fix on a private branch if needed; regression test
   added where feasible.
4. Validation evidence recorded; advisory text prepared without exposing
   unrelated secrets.
5. Coordinated disclosure after a fix is available; affected versions and
   remaining risk are documented.
6. Security findings are recorded with the report template (Finding ID,
   Severity, Component, Affected Versions, Preconditions, Impact, Root Cause,
   Attack Surface, Mitigation, Regression Test, Remaining Risk, Disclosure
   Status).

Response timelines will be defined by the maintainer once a private channel and
release process exist; no specific SLA is promised at Epoch 0.0.0.

## 4. Scope and security requirements for kernel work

Security is a first-class requirement of Glacier Kernel. In-scope classes
include (non-exhaustive): boot-information parsing flaws (out-of-bounds,
integer overflow, use of unvalidated pointers), memory-safety bugs in `unsafe`
code, page-permission/isolation errors, user-pointer validation and TOCTOU
issues in syscalls, driver resource-conflict or use-after-free bugs, and ELF
loader validation gaps.

Project security rules:

- Validate all external structures (Multiboot2, ACPI, PCI config, ELF, user
  pointers): magic/signature, size, alignment, bounds, overflow.
- Explicit page permissions; kernel memory never mapped accessible to user;
  W^X where viable; NX applied when supported and detected.
- DMA: never assume virtual addresses are device-usable; document coherency
  and device addressing limits; no IOMMU claim without integration and tests.
- No arbitrary allocation or blocking work inside interrupt handlers; panic
  path avoids allocation and held locks.
- Dependencies are minimal, audited and listed in `UPSTREAM_SOURCES.md`; no
  third-party code without recorded provenance and license.
- Tests must not be fabricated: timeout/panic/triple fault are failures.

## 5. Supported versions

| Version | Status | Notes |
|---|---|---|
| 0.0.0 | Development (not bootable) | Epoch 0.0.0 foundation only; no runtime attack surface in the kernel crate |
| 1.0.0 (unreleased) | Development (host-built; boot validation blocked) | Fusion 1.0.0 Boot & CPU image exists but is unreleased and unvalidated at runtime; ring 0 single-core only |
| > 1.0.0 (future Fusion lines) | Future | Support policy defined by maintainer before the first authorized release |

## 6. Safe harbor

Good-faith research that follows this policy, avoids privacy violations,
service disruption and data destruction, and gives reasonable time to fix before
disclosure will not be pursued by the project. Nothing in this policy
authorizes testing systems you do not own or have permission to test.

## 7. Audit status of Epoch 0.0.0 and Fusion 1.0.0

Fusion 1.0.0 adds privileged kernel `unsafe` code (assembly/port I/O/static
mut tables) and a host-tested pure parser library (`#![forbid(unsafe_code)]`).
The kernel `unsafe` blocks are documented and were statically reviewed; runtime
exception/memory-safety behavior has not been validated in QEMU. No supported
release or runtime security guarantee is claimed until boot validation and the
first authorized release.


- No `unsafe` block exists in the workspace; host tools use
  `#![forbid(unsafe_code)]`.
- No third-party code is bundled; only the verbatim GPL-3.0 license text was
  added (`UPSTREAM_SOURCES.md`).
- No secrets are present; the repository started empty.
- No kernel runtime code exists yet, so there are no kernel vulnerabilities to
  report at this Epoch; the policy applies to all future work.
