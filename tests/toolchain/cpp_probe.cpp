// Freestanding C++20 toolchain probe for the Glacier Kernel.
//
// This file is NOT a kernel component. It exists only so the build
// verification (`scripts/glacier.ps1 probes`) can prove that the configured
// cross-compiler produces a self-contained ELF64 x86_64 relocatable object
// using the project's freestanding C++ policy:
//   - no exceptions, no RTTI
//   - no hosted standard library headers
//   - no global constructors / static initializers
//   - no implicit runtime calls
//
// See docs/architecture/ABI.md and docs/architecture/BUILD_SYSTEM.md.

namespace {

constexpr unsigned long glacier_probe_mask(unsigned long value) {
    return value ^ 0UL;
}

} // namespace

extern "C" unsigned long glacier_probe_add(unsigned long a, unsigned long b) {
    return glacier_probe_mask(a + b);
}
