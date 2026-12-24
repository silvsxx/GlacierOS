//! Host-side toolchain verification logic for the Glacier Kernel.
//!
//! Module:
//! Purpose: describe which external tools the project needs, classify how
//!          critical each tool is, and evaluate probe results consistently.
//! Version: 0.0.0 (initial), updated for Fusion 1.0.0 tool descriptions
//! Status: IMPLEMENTED
//! Owner: Glacier Kernel maintainer
//! Public API: [`TOOLS`], [`RUST_KERNEL_TARGET`], [`Need`], [`ToolSpec`],
//!             [`ProbeOutcome`], [`Evaluation`], [`first_line`],
//!             [`target_installed`], [`evaluate`]
//! Dependencies: none (std only, no third-party crates)
//! Execution Context: host process only — never linked into the kernel
//! Security Invariants: `#![forbid(unsafe_code)]`; no shell interpolation —
//!                     commands are spawned directly with fixed arguments
//! Tests: unit tests in this file (`cargo test -p glacier-doctor`)
//!
//! This crate is a host utility. It is not part of the glacier-kernel crate and
//! must never be used by freestanding kernel code.

#![forbid(unsafe_code)]

/// Freestanding Rust target used for the kernel crate.
pub const RUST_KERNEL_TARGET: &str = "x86_64-unknown-none";

/// How strongly the Epoch 0.0.0 workflow depends on a tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
    /// Needed for the host check/build/verify workflow.
    Required,
    /// Needed for GRUB/Multiboot2/QEMU boot validation (Fusion 1.0.0);
    /// missing tools block boot validation but not host-side verification.
    BootEpoch,
    /// Useful for development but not required by the verification workflow.
    Optional,
}

/// Description of one external tool probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolSpec {
    /// Executable name looked up on `PATH`.
    pub command: &'static str,
    /// Fixed argument list used to request version output.
    pub args: &'static [&'static str],
    /// Human-readable label shown in the report.
    pub label: &'static str,
    /// Criticality for the current Epoch workflow.
    pub need: Need,
    /// Short statement of why the project needs the tool.
    pub purpose: &'static str,
}

/// Tools probed by `glacier-doctor`, in report order.
pub const TOOLS: &[ToolSpec] = &[
    ToolSpec {
        command: "rustup",
        args: &["--version"],
        label: "rustup",
        need: Need::Required,
        purpose: "installs and selects the pinned Rust toolchain",
    },
    ToolSpec {
        command: "rustc",
        args: &["--version"],
        label: "rustc",
        need: Need::Required,
        purpose: "compiles the freestanding kernel crate",
    },
    ToolSpec {
        command: "cargo",
        args: &["--version"],
        label: "cargo",
        need: Need::Required,
        purpose: "builds the Cargo workspace",
    },
    ToolSpec {
        command: "cargo",
        args: &["fmt", "--version"],
        label: "cargo-fmt",
        need: Need::Required,
        purpose: "formatting check",
    },
    ToolSpec {
        command: "cargo",
        args: &["clippy", "--version"],
        label: "cargo-clippy",
        need: Need::Required,
        purpose: "lint check",
    },
    ToolSpec {
        command: "clang++",
        args: &["--version"],
        label: "clang++",
        need: Need::Required,
        purpose: "freestanding C++20 cross-compiler (x86_64-unknown-none-elf probe)",
    },
    ToolSpec {
        command: "readelf",
        args: &["--version"],
        label: "readelf",
        need: Need::Required,
        purpose: "ELF inspection of kernel artifacts and probes",
    },
    ToolSpec {
        command: "make",
        args: &["--version"],
        label: "make",
        need: Need::Optional,
        purpose: "optional Makefile task front-end (PowerShell script is primary)",
    },
    ToolSpec {
        command: "git",
        args: &["--version"],
        label: "git",
        need: Need::Optional,
        purpose: "version control",
    },
    ToolSpec {
        command: "qemu-system-x86_64",
        args: &["--version"],
        label: "qemu-system-x86_64",
        need: Need::BootEpoch,
        purpose: "QEMU boot validation (Fusion 1.0.0)",
    },
    ToolSpec {
        command: "grub-mkrescue",
        args: &["--version"],
        label: "grub-mkrescue",
        need: Need::BootEpoch,
        purpose: "builds the GRUB 2 test ISO (Fusion 1.0.0)",
    },
    ToolSpec {
        command: "grub-file",
        args: &["--version"],
        label: "grub-file",
        need: Need::BootEpoch,
        purpose: "validates the Multiboot2 header (Fusion 1.0.0)",
    },
    ToolSpec {
        command: "xorriso",
        args: &["-version"],
        label: "xorriso",
        need: Need::BootEpoch,
        purpose: "ISO 9660 image creation backend for grub-mkrescue (Fusion 1.0.0)",
    },
];

/// Result of probing one tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProbeOutcome {
    /// Tool executed and reported a version line.
    Found(String),
    /// Tool could not be executed or exited unsuccessfully.
    Missing(String),
}

/// Aggregated evaluation of all probe results.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Evaluation {
    /// Number of required tools that probed successfully.
    pub required_ok: usize,
    /// Labels of required tools that failed (or the Rust target failure).
    pub failures: Vec<String>,
    /// Labels of boot-epoch tools that are missing.
    pub boot_missing: Vec<String>,
    /// Labels of optional tools that are missing.
    pub optional_missing: Vec<String>,
}

impl Evaluation {
    /// True when no required check failed.
    pub fn is_ok(&self) -> bool {
        self.failures.is_empty()
    }
}

/// Returns the first non-empty trimmed line of `text`, if any.
pub fn first_line(text: &str) -> Option<&str> {
    text.lines().map(str::trim).find(|line| !line.is_empty())
}

/// Checks whether `rustup target list --installed` output lists `target`.
pub fn target_installed(output: &str, target: &str) -> bool {
    output.lines().any(|line| line.trim() == target)
}

/// Evaluates probe outcomes.
///
/// `required_failures` lists required tools that were missing.
/// `boot_missing` lists missing tools of [`Need::BootEpoch`].
/// `optional_missing` lists missing tools of [`Need::Optional`].
/// `required_ok` counts required tools that probed successfully.
/// `strict_boot` promotes missing boot-epoch tools to failures.
pub fn evaluate(
    required_ok: usize,
    required_failures: &[&str],
    boot_missing: &[&str],
    optional_missing: &[&str],
    strict_boot: bool,
) -> Evaluation {
    let mut failures: Vec<String> = required_failures.iter().map(|s| (*s).to_owned()).collect();
    if strict_boot {
        failures.extend(boot_missing.iter().map(|s| (*s).to_owned()));
    }
    Evaluation {
        required_ok,
        failures,
        boot_missing: boot_missing.iter().map(|s| (*s).to_owned()).collect(),
        optional_missing: optional_missing.iter().map(|s| (*s).to_owned()).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_line_skips_blank_leading_lines() {
        assert_eq!(
            first_line("\n\n  rustc 1.95.0  \nsecond"),
            Some("rustc 1.95.0")
        );
        assert_eq!(first_line("   \n\t\n"), None);
        assert_eq!(first_line(""), None);
    }

    #[test]
    fn target_installed_matches_exact_line_only() {
        let output = "x86_64-pc-windows-msvc\nx86_64-unknown-none\n";
        assert!(target_installed(output, RUST_KERNEL_TARGET));
        assert!(!target_installed(output, "x86_64-unknown-none-extra"));
        assert!(!target_installed(
            "x86_64-unknown-uefi\n",
            RUST_KERNEL_TARGET
        ));
    }

    #[test]
    fn evaluate_reports_required_failures() {
        let eval = evaluate(5, &["clang++"], &["qemu-system-x86_64"], &["make"], false);
        assert!(!eval.is_ok());
        assert_eq!(eval.required_ok, 5);
        assert_eq!(eval.failures, vec!["clang++".to_string()]);
        assert_eq!(eval.boot_missing, vec!["qemu-system-x86_64".to_string()]);
        assert_eq!(eval.optional_missing, vec!["make".to_string()]);
    }

    #[test]
    fn evaluate_strict_boot_promotes_boot_epoch_tools() {
        let eval = evaluate(9, &[], &["grub-mkrescue"], &[], true);
        assert!(!eval.is_ok());
        assert_eq!(eval.failures, vec!["grub-mkrescue".to_string()]);
    }

    #[test]
    fn evaluate_without_failures_is_ok() {
        let eval = evaluate(9, &[], &["qemu-system-x86_64"], &[], false);
        assert!(eval.is_ok());
        assert!(eval.failures.is_empty());
    }

    #[test]
    fn tool_table_is_well_formed() {
        assert!(!TOOLS.is_empty());
        for spec in TOOLS {
            assert!(!spec.command.is_empty());
            assert!(!spec.label.is_empty());
            assert!(!spec.args.is_empty());
            assert!(!spec.purpose.is_empty());
        }
        assert!(TOOLS.iter().any(|t| t.need == Need::BootEpoch));
        assert!(TOOLS.iter().any(|t| t.need == Need::Required));
    }
}
