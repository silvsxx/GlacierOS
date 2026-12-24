# Glacier Kernel — Device, Bus, Driver and Resource Model

- **Status:** DESIGNED (specification only; implementation begins in Epoch
  0.6.0, with PCI enumeration prerequisites in Epoch 0.5.0)
- **Epoch:** 0.0.0
- **Naming:** starts in Epoch 0.5.0/0.6.0; see `GLK-DEV-*` requirements in
  `docs/requirements/TRACEABILITY.md`

## 1. Goals

Provide a uniform, original representation for hardware and drivers inside the
monolithic modular kernel:

- Devices have identity, hierarchy, lifecycle, resources and capabilities.
- Buses discover devices and define bus-specific matching.
- Drivers declare supported IDs, required resources and lifecycle callbacks.
- Classes group devices with a common functional interface.
- Resources have a single identifiable owner; conflicts are reported, never
  silently ignored.
- Probe failures roll back completely; remove respects ownership and lifetime.

This model is conceptually informed by well-known driver-model ideas but is an
original design for Rust/C++/Assembly kernels. No Linux code is used or copied.

## 2. Entities

### 2.1 Device

| Field | Meaning |
|---|---|
| `id` | Unique internal device identifier (stable while registered) |
| `name` | Human-readable name for diagnostics |
| `kind` | Device kind/category (descriptive) |
| `state` | Lifecycle state (see §4) |
| `parent` | Parent device reference (optional; hierarchy root) |
| `bus` | Bus association that discovered/owns enumeration |
| `resources` | Set of granted resources (see 2.5) |
| `driver` | Currently bound driver (optional) |
| `class` | Functional class registration (optional) |
| `capabilities` | Declared capability flags/attributes |
| `bus_data` | Bus-specific identity (e.g. PCI address/IDs), type-safe per bus |

### 2.2 Bus

- Registers itself with the device registry.
- Enumerates devices (repeatable; no duplicates) and reports discovery events.
- Performs bus-specific matching (e.g. PCI vendor/device/class IDs).
- Maintains hierarchy for bridges (subordinate buses).
- Defines callbacks for enumerate/probe orchestration as needed.
- Does not hard-code vendor-specific behavior; that belongs to drivers.

### 2.3 Driver

| Field | Meaning |
|---|---|
| name | Driver name |
| API version | Driver framework interface version supported |
| ID table | Bus-specific supported IDs (matching rules) |
| `probe` | Initialization callback |
| `remove` | Teardown callback |
| `suspend` / `resume` | Optional; only supported once the core has suspend semantics |
| capabilities | Declared capabilities/limitations |

### 2.4 Class

Functional grouping (e.g. block, input) providing a common interface to upper
subsystems; device discovery by class. Classes are added only when a consumer
exists (e.g. block class in Epoch 0.9.0).

### 2.5 Resource

Resource types: MMIO range, I/O port range, IRQ line, DMA constraint/region,
optionally bus-specific windows.

Every resource has: type, start+length (or IRQ number), alignment, origin
(bus/firmware), current owner, state (free/reserved/assigned), sharing policy
(exclusive unless documented otherwise), release rules, conflict policy.

Rules:

- Only the resource manager grants resources; drivers request, never self-grant.
- No driver may silently claim a resource already owned by another.
- MMIO must be mapped through the mapping/VMM contract with device memory
  attributes; no raw pointer `volatile` access outside the platform abstraction.
- DMA requires explicit device-visible addressing, alignment/limit checks and
  cache-coherency policy; no assumption that a virtual address is device-usable;
  no claim of IOMMU support without integration and tests.
- Release happens once; stale handles are rejected or inert.

## 3. GHD, GDM, GDS, GHP separation

| Component | Meaning | In kernel 1.0.0? |
|---|---|---|
| **GHD** — Glacier Hardware Discovery | Collect/enumerate hardware information (ACPI, PCI, CPUID, memory map) | Yes (Epoch 0.5.0) |
| **GDM** — Glacier Driver Manager | Matching, registration, driver lifecycle orchestration | Yes (Epoch 0.6.0) |
| **GDS** — Glacier Driver Store | Catalog/distribution of driver packages | No — userland/future; never a kernel download manager |
| **GHP** — Glacier Hardware Profile | Persistent/exportable hardware inventory | No — future; must not block boot |

## 4. Device lifecycle state machine

```text
Discovered -> Registered -> Matched -> Probing -> Active
                                  \-> Failed
Active -> Removing -> Removed
Probing -> (failure) -> cleanup -> Failed
```

- `Discovered`: bus observed the device; identity recorded.
- `Registered`: device present in registry with resources described (not yet
  granted).
- `Matched`: a driver candidate selected by deterministic bus-specific rules.
- `Probing`: driver `probe` is executing with granted resources.
- `Active`: probe succeeded; device usable.
- `Failed`: probe or runtime setup failed; **all partially acquired resources
  released**, device remains observable without an active driver.
- `Removing` / `Removed`: teardown; once removing starts, no new access paths
  may be opened; after removal, handles are invalid.

Illegal transitions are rejected (and asserted in debug builds once a debug
assert framework exists).

## 5. Matching

- Deterministic and bus-specific. PCI matching uses vendor ID, device ID,
  optional subsystem vendor/device IDs, class/subclass/prog-if, revision, and
  explicit compatibility entries. Never match only by device name.
- Multiple candidate drivers require a documented precedence rule (e.g.
  specificity, registration order); ambiguous ties are reported, not resolved
  randomly.
- No driver binds twice to the same device; a device has at most one active
  driver.

## 6. Probe and remove contract (to be finalized when implemented)

`probe` runs in a documented context (thread context, may allocate/block only
if the framework guarantees it — finalized in Epoch 0.6.0; no probe from
interrupt context). Preconditions, allowed operations, failure cleanup and
return codes must be specified in the driver API header before the first
driver is written. `probe` failure must release every resource it acquired and
return a defined error code. `remove` is called only for an active device,
tears down in reverse order, and rejects duplicate removal safely.

## 7. Concurrency and lifetime

- The registry owns device records; drivers receive handles/references with a
  documented lifetime, never free-standing raw pointers to registry entries.
- Registry lock vs driver callbacks lock ordering is documented before
  implementation; callbacks are not invoked while holding an undocumented
  registry lock.
- Removal vs concurrent access is defined: removal prevents new references and
  waits for or invalidates existing users according to the handle design.
- Resource grant/release and registry mutations are atomic with respect to
  other management operations.

## 8. Security invariants

- Resources validated before grant (range validity, alignment, overlap,
  firmware reservation conflicts).
- Failed probe leaves no partially active device.
- No use-after-free of device/driver records; handle validity is checked.
- No arbitrary allocation in interrupt context.
- Logging includes device path/identity for every lifecycle transition.

## 9. Implementation plan

| Epoch | Deliverable |
|---|---|
| 0.5.0 | Resource model preconditions, ACPI/PCI discovery (GHD), device registry skeleton with validated enumeration |
| 0.6.0 | Full Device/Bus/Driver/Class lifecycle, matching, probe/remove, rollback, GDM, test/virtual drivers, host unit tests for matching and state transitions |
| 0.9.0 | Block class + storage driver integration on top of this model |

Nothing in this document is implemented in Epoch 0.0.0; the status is
`DESIGNED`.
