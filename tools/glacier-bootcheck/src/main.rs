//! `glacier-bootcheck` — validate Glacier Kernel Fusion 1.0.0 boot logs.
//!
//! Usage:
//!   glacier-bootcheck --serial <path> [--debugcon <path>] [--mode <mode>]
//!   glacier-bootcheck --help
//!
//! Exit codes:
//!   0  all validated logs passed
//!   1  validation failed
//!   2  invalid command line or unreadable input

#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::process::ExitCode;

use glacier_bootcheck::{
    CheckReport, check_debugcon, check_fault_debugcon, check_fault_log, check_log,
};

const HELP: &str = "\
glacier-bootcheck — Glacier Kernel boot log validator (Fusion 1.0.0)

USAGE:
    glacier-bootcheck --serial <path> [--debugcon <path>] [--mode <mode>]
    glacier-bootcheck --help

OPTIONS:
    --serial <path>     kernel COM1 log file to validate (required)
    --debugcon <path>   QEMU debugcon (port 0xE9) log file to validate (optional)
    --mode <mode>       normal (default), fault-exception, or fault-panic
    --help              show this help

EXIT CODES:
    0  all validated logs contain the required ordered markers and heartbeat
    1  validation failed (missing/fatal/out-of-order marker or bad ticks)
    2  invalid command line or unreadable input
";

fn read_lossy(path: &str) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|error| format!("cannot read {path}: {error}"))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn print_report(label: &str, report: &CheckReport) {
    println!(
        "{label}: {} (heartbeats={}, pit_ticks={}, first_heartbeat={}, last_heartbeat={})",
        if report.passed { "OK" } else { "FAILED" },
        report.heartbeat_count,
        report
            .pit_ticks
            .map_or_else(|| "none".to_string(), |value| value.to_string()),
        report
            .first_heartbeat_ticks
            .map_or_else(|| "none".to_string(), |value| value.to_string()),
        report
            .last_heartbeat_ticks
            .map_or_else(|| "none".to_string(), |value| value.to_string()),
    );
    for failure in &report.failures {
        println!("  - {failure}");
    }
}

fn main() -> ExitCode {
    let mut serial_path: Option<String> = None;
    let mut debugcon_path: Option<String> = None;
    let mut mode = String::from("normal");
    let mut args = env::args().skip(1);

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => {
                print!("{HELP}");
                return ExitCode::SUCCESS;
            }
            "--serial" => match args.next() {
                Some(path) => serial_path = Some(path),
                None => {
                    eprintln!("glacier-bootcheck: --serial requires a path");
                    return ExitCode::from(2);
                }
            },
            "--debugcon" => match args.next() {
                Some(path) => debugcon_path = Some(path),
                None => {
                    eprintln!("glacier-bootcheck: --debugcon requires a path");
                    return ExitCode::from(2);
                }
            },
            "--mode" => match args.next() {
                Some(value) => mode = value,
                None => {
                    eprintln!("glacier-bootcheck: --mode requires a value");
                    return ExitCode::from(2);
                }
            },
            other => {
                eprintln!("glacier-bootcheck: unknown argument '{other}'");
                return ExitCode::from(2);
            }
        }
    }

    let Some(serial_path) = serial_path else {
        eprintln!("glacier-bootcheck: --serial <path> is required");
        return ExitCode::from(2);
    };
    let fault_mode = match mode.as_str() {
        "normal" => None,
        "fault-exception" => Some("exception"),
        "fault-panic" => Some("panic"),
        other => {
            eprintln!("glacier-bootcheck: unsupported --mode '{other}'");
            return ExitCode::from(2);
        }
    };

    let serial_log = match read_lossy(&serial_path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("glacier-bootcheck: {error}");
            return ExitCode::from(2);
        }
    };
    let serial_report = match fault_mode {
        Some(fault) => check_fault_log(&serial_log, fault),
        None => check_log(&serial_log),
    };
    print_report("serial", &serial_report);

    let mut passed = serial_report.passed;

    if let Some(path) = debugcon_path {
        let debugcon_log = match read_lossy(&path) {
            Ok(text) => text,
            Err(error) => {
                eprintln!("glacier-bootcheck: {error}");
                return ExitCode::from(2);
            }
        };
        let debugcon_report = match fault_mode {
            Some(fault) => check_fault_debugcon(&debugcon_log, fault),
            None => check_debugcon(&debugcon_log),
        };
        print_report("debugcon", &debugcon_report);
        passed &= debugcon_report.passed;
    }

    if passed {
        println!("BOOT LOG CHECK: PASSED");
        ExitCode::SUCCESS
    } else {
        println!("BOOT LOG CHECK: FAILED");
        ExitCode::from(1)
    }
}
