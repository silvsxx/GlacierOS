//! `glacier-doctor` — host-side toolchain verifier for the Glacier Kernel.
//!
//! Usage:
//!   glacier-doctor [--boot] [--help]
//!
//! Exit codes:
//!   0  all required checks passed (with --boot: all boot tools too)
//!   1  at least one required check failed
//!   2  invalid command line

#![forbid(unsafe_code)]

use std::process::{Command, ExitCode};

use glacier_doctor::{
    Need, ProbeOutcome, RUST_KERNEL_TARGET, TOOLS, evaluate, first_line, target_installed,
};

const HELP: &str = "\
glacier-doctor — Glacier Kernel toolchain verifier

USAGE:
    glacier-doctor [--boot] [--help]

OPTIONS:
    --boot    also require QEMU (and its OVMF firmware) for Fusion 1.0.0 UEFI boot validation
    --help    show this help

EXIT CODES:
    0  required tools and the freestanding Rust target are available
    1  a required check failed
    2  invalid command line
";

fn run_capture(command: &str, args: &[&str]) -> Result<String, String> {
    match Command::new(command).args(args).output() {
        Ok(output) if output.status.success() => {
            let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
            let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
            if stdout.trim().is_empty() && !stderr.trim().is_empty() {
                Ok(stderr)
            } else {
                Ok(stdout)
            }
        }
        Ok(output) => Err(format!("exited with {}", output.status)),
        Err(err) => Err(err.to_string()),
    }
}

fn probe(command: &str, args: &[&str]) -> ProbeOutcome {
    match run_capture(command, args) {
        Ok(text) => ProbeOutcome::Found(
            first_line(&text)
                .unwrap_or("(no version output)")
                .to_owned(),
        ),
        Err(reason) => ProbeOutcome::Missing(reason),
    }
}

fn main() -> ExitCode {
    let mut strict_boot = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--boot" => strict_boot = true,
            "--help" | "-h" => {
                print!("{HELP}");
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("glacier-doctor: unknown argument '{other}'");
                eprintln!("Run 'glacier-doctor --help' for usage.");
                return ExitCode::from(2);
            }
        }
    }

    println!(
        "Glacier Kernel toolchain report (Fusion 1.0.0; toolchain pinned by rust-toolchain.toml)"
    );
    println!();

    let mut required_ok = 0usize;
    let mut required_failures: Vec<&str> = Vec::new();
    let mut boot_missing: Vec<&str> = Vec::new();
    let mut optional_missing: Vec<&str> = Vec::new();

    for spec in TOOLS {
        let outcome = probe(spec.command, spec.args);
        match &outcome {
            ProbeOutcome::Found(version) => {
                println!("[OK]      {:<22} {version}", spec.label);
                if spec.need == Need::Required {
                    required_ok += 1;
                }
            }
            ProbeOutcome::Missing(reason) => match spec.need {
                Need::Required => {
                    println!(
                        "[MISSING] {:<22} {reason} — required: {}",
                        spec.label, spec.purpose
                    );
                    required_failures.push(spec.label);
                }
                Need::BootEpoch => {
                    println!(
                        "[BOOT]    {:<22} {reason} — needed for Fusion 1.0.0 boot validation: {}",
                        spec.label, spec.purpose
                    );
                    boot_missing.push(spec.label);
                }
                Need::Optional => {
                    println!("[OPTIONAL]{:<22} {reason} — {}", spec.label, spec.purpose);
                    optional_missing.push(spec.label);
                }
            },
        }
    }

    // Verify the freestanding Rust target for the toolchain selected in the
    // current directory (respects rust-toolchain.toml).
    let target_label = format!("target {RUST_KERNEL_TARGET}");
    match run_capture("rustup", &["target", "list", "--installed"]) {
        Ok(text) if target_installed(&text, RUST_KERNEL_TARGET) => {
            println!("[OK]      {target_label:<22} installed");
            required_ok += 1;
        }
        Ok(_) => {
            println!(
                "[MISSING] {target_label:<22} not installed — run 'rustup target add {RUST_KERNEL_TARGET}'"
            );
            required_failures.push("target x86_64-unknown-none");
        }
        Err(reason) => {
            println!("[MISSING] {target_label:<22} {reason} — cannot verify target");
            required_failures.push("target x86_64-unknown-none");
        }
    }

    let eval = evaluate(
        required_ok,
        &required_failures,
        &boot_missing,
        &optional_missing,
        strict_boot,
    );

    println!();
    println!(
        "Summary: {} required checks passed, {} required failed, {} boot-tool missing, {} optional missing",
        eval.required_ok,
        eval.failures.len(),
        eval.boot_missing.len(),
        eval.optional_missing.len()
    );

    if eval.is_ok() {
        println!("Result: OK for Fusion 1.0.0 host workflow");
        if !eval.boot_missing.is_empty() {
            println!(
                "Note: QEMU is not on PATH ({}) so only host-side verification ran here. Select QEMU with -QemuPath/GLACIER_QEMU for 'scripts/glacier.ps1 qemu'; GRUB 2 EFI and xorriso are project-local boot tools fetched by 'scripts/glacier.ps1 boottools'. See docs/boot/GRUB_MULTIBOOT2.md.",
                eval.boot_missing.join(", ")
            );
        }
        ExitCode::SUCCESS
    } else {
        println!(
            "Result: FAILED — missing/failed: {}",
            eval.failures.join(", ")
        );
        ExitCode::FAILURE
    }
}
