//! Host-side validation of Glacier Kernel Fusion 1.0.0 boot logs.
//!
//! Module:
//! Purpose: parse serial/debugcon log text emitted by the kernel during boot
//!          and decide whether the Fusion 1.0.0 boot markers appeared in the
//!          expected order with valid PIT/heartbeat progression.
//! Status: IMPLEMENTED and TESTED on the host; used by the QEMU/OVMF UEFI
//!         boot harness for normal and controlled fault-injection logs.
//! Owner: Glacier Kernel maintainer
//! Public API: [`FATAL_MARKERS`], [`REQUIRED_MARKERS`], [`BANNER_MARKER`],
//!             [`CheckReport`], [`check_log`], [`check_debugcon`],
//!             [`check_fault_log`], [`check_fault_debugcon`]
//! Dependencies: `std` only; no third-party crates.
//! Security Invariants: `#![forbid(unsafe_code)]`; input is bounded by the
//!          caller (log files are read by the host CLI) and parsed as text
//!          without executing or interpreting log content.
//! Tests: unit tests in this file (`cargo test -p glacier-bootcheck`).

#![forbid(unsafe_code)]

/// Exact banner printed by `glacier_kernel_main` once serial is initialized.
pub const BANNER_MARKER: &str = "Glacier Kernel 1.0.0 (Fusion 1.0.0, x86_64, Multiboot2)";

/// Required markers in their expected boot order. Markers are matched as line
/// prefixes after trimming a trailing carriage return.
pub const REQUIRED_MARKERS: &[&str] = &[
    BANNER_MARKER,
    "GLACIER_CPU_OK",
    "GLACIER_GDT_OK",
    "GLACIER_IDT_OK",
    "GLACIER_SELFTEST_EXCEPTION_OK",
    "GLACIER_SELFTEST_EXCEPTION_RETURNED vector=3",
    "GLACIER_PIC_OK",
    "GLACIER_PIT_CONFIGURED",
    "GLACIER_BOOT_MAGIC_OK",
    "GLACIER_BOOTLOADER=GRUB 2",
    "GLACIER_BOOTINFO_OK",
    "GLACIER_MEMMAP_OK",
    "GLACIER_BOOT_OK",
    "GLACIER_IDLE_BEGIN",
    "GLACIER_PIT_OK ticks=",
    "GLACIER_HEARTBEAT ticks=",
];

/// Fatal markers that always fail a boot validation, even if other markers
/// also appeared before the failure.
pub const FATAL_MARKERS: &[&str] = &[
    "GLACIER_BOOT_FAIL",
    "GLACIER_PANIC",
    "GLACIER_EXCEPTION",
    "GLACIER_MEMMAP_ERROR",
];

/// Result of validating one log stream.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CheckReport {
    pub passed: bool,
    pub failures: Vec<String>,
    pub pit_ticks: Option<u64>,
    pub first_heartbeat_ticks: Option<u64>,
    pub last_heartbeat_ticks: Option<u64>,
    pub heartbeat_count: usize,
}

impl CheckReport {
    fn fail(&mut self, message: impl Into<String>) {
        self.failures.push(message.into());
        self.passed = false;
    }
}

fn normalized_lines(log: &str) -> Vec<&str> {
    log.lines().map(|line| line.trim_matches('\r')).collect()
}

fn parse_ticks(line: &str, prefix: &str) -> Option<u64> {
    let rest = line.strip_prefix(prefix)?;
    let token = rest.split_whitespace().next()?;
    token.strip_prefix("ticks=")?.parse::<u64>().ok()
}

/// Validate a kernel serial or debugcon log for the Fusion 1.0.0 boot contract.
pub fn check_log(log: &str) -> CheckReport {
    let lines = normalized_lines(log);
    let mut report = CheckReport {
        passed: true,
        ..CheckReport::default()
    };

    // Fatal conditions take precedence over any partial progress.
    for line in &lines {
        for fatal in FATAL_MARKERS {
            if line.starts_with(fatal) {
                report.fail(format!("fatal marker observed: {line}"));
            }
        }
    }

    // Every required marker must exist as a line prefix, in the expected order.
    let mut previous_index: Option<usize> = None;
    for marker in REQUIRED_MARKERS {
        let found = lines
            .iter()
            .enumerate()
            .find(|(_, line)| line.starts_with(marker))
            .map(|(index, _)| index);
        let Some(index) = found else {
            report.fail(format!("missing required marker: {marker}"));
            continue;
        };
        if let Some(previous) = previous_index
            && index <= previous
        {
            report.fail(format!(
                "marker out of order or duplicated: {marker} (line {})",
                index + 1
            ));
        }
        previous_index = Some(index);
    }

    // The bootinfo line must explicitly report that EFI boot services were
    // terminated and that no unrecognized tags were silently ignored.
    if let Some(line) = lines
        .iter()
        .find(|line| line.starts_with("GLACIER_BOOTINFO_OK"))
    {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if !tokens.contains(&"efi_bs_not_terminated=false") {
            report.fail(format!(
                "GLACIER_BOOTINFO_OK line lacks efi_bs_not_terminated=false: {line}"
            ));
        }
        if !tokens.contains(&"unknown_tags_ignored=0") {
            report.fail(format!(
                "GLACIER_BOOTINFO_OK line reports ignored boot tags: {line}"
            ));
        }
    }

    // PIT marker semantics: ticks must be >= 10 and the rate must be 100 Hz.
    if let Some(line) = lines
        .iter()
        .find(|line| line.starts_with("GLACIER_PIT_OK ticks="))
    {
        match parse_ticks(line, "GLACIER_PIT_OK ") {
            Some(ticks) if ticks >= 10 => report.pit_ticks = Some(ticks),
            Some(ticks) => report.fail(format!(
                "GLACIER_PIT_OK ticks={ticks} is below the expected minimum of 10"
            )),
            None => report.fail(format!("malformed GLACIER_PIT_OK line: {line}")),
        }
        let has_expected_rate = line.split_whitespace().any(|token| token == "hz=100");
        if !has_expected_rate {
            report.fail(format!("GLACIER_PIT_OK line lacks hz=100: {line}"));
        }
    }

    // Heartbeat semantics: at least one heartbeat, starting at >= 100 ticks,
    // monotonically increasing across lines.
    let mut last_ticks: Option<u64> = None;
    for line in lines
        .iter()
        .filter(|line| line.starts_with("GLACIER_HEARTBEAT ticks="))
    {
        match parse_ticks(line, "GLACIER_HEARTBEAT ") {
            Some(ticks) => {
                if report.first_heartbeat_ticks.is_none() {
                    report.first_heartbeat_ticks = Some(ticks);
                    if ticks < 100 {
                        report.fail(format!(
                            "first GLACIER_HEARTBEAT ticks={ticks} is below the expected minimum of 100"
                        ));
                    }
                }
                if let Some(previous) = last_ticks
                    && ticks <= previous
                {
                    report.fail(format!(
                        "GLACIER_HEARTBEAT ticks={ticks} did not advance past {previous}"
                    ));
                }
                last_ticks = Some(ticks);
                report.heartbeat_count += 1;
                report.last_heartbeat_ticks = Some(ticks);
            }
            None => report.fail(format!("malformed GLACIER_HEARTBEAT line: {line}")),
        }
    }

    if let Some(pit_ticks) = report.pit_ticks
        && let Some(first) = report.first_heartbeat_ticks
        && first <= pit_ticks
    {
        report.fail(format!(
            "first GLACIER_HEARTBEAT ticks={first} did not advance past GLACIER_PIT_OK ticks={pit_ticks}"
        ));
    }

    report
}

/// Validate the debugcon mirror of a serial log. The kernel mirrors every byte
/// to port 0xE9, so the same Fusion 1.0.0 markers must be present.
pub fn check_debugcon(log: &str) -> CheckReport {
    let mut report = check_log(log);
    if !log.contains("Glacier Kernel") {
        report.fail("debugcon log does not contain the kernel banner");
    }
    report
}

fn check_ordered(lines: &[&str], required: &[&str], report: &mut CheckReport) {
    let mut previous_index: Option<usize> = None;
    for marker in required {
        let found = lines
            .iter()
            .enumerate()
            .find(|(_, line)| line.starts_with(marker))
            .map(|(index, _)| index);
        let Some(index) = found else {
            report.fail(format!("missing required marker: {marker}"));
            continue;
        };
        if let Some(previous) = previous_index
            && index <= previous
        {
            report.fail(format!(
                "marker out of order or duplicated: {marker} (line {})",
                index + 1
            ));
        }
        previous_index = Some(index);
    }
}

/// Validate a controlled fault-injection boot log (`glacier.selftest=exception`
/// or `glacier.selftest=panic`): normal boot markers up to `GLACIER_BOOT_OK`
/// must appear, followed by the requested fault marker and the matching fatal
/// exception or panic line, and never by idle/heartbeat output.
pub fn check_fault_log(log: &str, mode: &str) -> CheckReport {
    let lines = normalized_lines(log);
    let mut report = CheckReport {
        passed: true,
        ..CheckReport::default()
    };
    let (fault_marker, expected_fatal) = match mode {
        "exception" => (
            "GLACIER_SELFTEST_FAULT mode=exception",
            "GLACIER_EXCEPTION vector=6 name=invalid-opcode",
        ),
        "panic" => ("GLACIER_SELFTEST_FAULT mode=panic", "GLACIER_PANIC"),
        _ => {
            report.fail(format!("unsupported fault mode: {mode}"));
            return report;
        }
    };

    let base_required: &[&str] = &[
        BANNER_MARKER,
        "GLACIER_CPU_OK",
        "GLACIER_GDT_OK",
        "GLACIER_IDT_OK",
        "GLACIER_SELFTEST_EXCEPTION_OK",
        "GLACIER_SELFTEST_EXCEPTION_RETURNED vector=3",
        "GLACIER_PIC_OK",
        "GLACIER_PIT_CONFIGURED",
        "GLACIER_BOOT_MAGIC_OK",
        "GLACIER_BOOTLOADER=GRUB 2",
        "GLACIER_BOOTINFO_OK",
        "GLACIER_MEMMAP_OK",
        "GLACIER_BOOT_OK",
    ];
    check_ordered(&lines, base_required, &mut report);

    let boot_ok_index = lines
        .iter()
        .position(|line| line.starts_with("GLACIER_BOOT_OK"));
    let fault_index = lines.iter().position(|line| line.starts_with(fault_marker));
    let fatal_index = lines
        .iter()
        .position(|line| line.starts_with(expected_fatal));
    match fault_index {
        None => report.fail(format!("missing fault marker: {fault_marker}")),
        Some(index) => {
            if let Some(boot_ok) = boot_ok_index
                && index <= boot_ok
            {
                report.fail(format!(
                    "fault marker did not follow GLACIER_BOOT_OK: {fault_marker}"
                ));
            }
        }
    }
    match fatal_index {
        None => report.fail(format!("missing expected fault line: {expected_fatal}")),
        Some(index) => {
            if let Some(fault) = fault_index
                && index <= fault
            {
                report.fail(format!(
                    "expected fault line did not follow the fault marker: {expected_fatal}"
                ));
            }
        }
    }

    for line in &lines {
        if line.starts_with("GLACIER_IDLE_BEGIN")
            || line.starts_with("GLACIER_PIT_OK")
            || line.starts_with("GLACIER_HEARTBEAT")
        {
            report.fail(format!(
                "fault boot continued into idle/timer output: {line}"
            ));
        }
        match mode {
            "exception" if line.starts_with("GLACIER_PANIC") => {
                report.fail(format!(
                    "unexpected panic during exception fault boot: {line}"
                ));
            }
            "panic" if line.starts_with("GLACIER_EXCEPTION") => {
                report.fail(format!(
                    "unexpected exception during panic fault boot: {line}"
                ));
            }
            _ => {}
        }
    }

    report
}

/// Validate the debugcon mirror of a controlled fault-injection boot log.
pub fn check_fault_debugcon(log: &str, mode: &str) -> CheckReport {
    let mut report = check_fault_log(log, mode);
    if !log.contains("Glacier Kernel") {
        report.fail("debugcon log does not contain the kernel banner");
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_LOG: &str = "\
Glacier Kernel 1.0.0 (Fusion 1.0.0, x86_64, Multiboot2)
GLACIER_CPU max_basic_leaf=0x16 max_extended_leaf=0x80000008
GLACIER_CPU_OK
GLACIER_GDT_OK code=0x08 data=0x10 tss=0x18 ist1=double-fault
GLACIER_IDT_OK vectors=0..47 double_fault_ist=1
GLACIER_SELFTEST_EXCEPTION_OK vector=3 name=breakpoint error=0x0 rip=0x100123 cs=0x8 rflags=0x46
GLACIER_SELFTEST_EXCEPTION_RETURNED vector=3
GLACIER_PIC_OK remap=0x20/0x28 mask=0xfa/0xff
GLACIER_PIT_CONFIGURED hz=100 divisor=11931
GLACIER_BOOT_MAGIC_OK magic=0x36d76289 bootinfo=0x00010000 total_size=128
GLACIER_BOOTLOADER=GRUB 2.12-1ubuntu7
GLACIER_CMDLINE=<none>
GLACIER_BOOTINFO_OK modules=0 framebuffer=true acpi_rsdp_v1=true acpi_rsdp_v2=true efi_sys_i386=false efi_sys_amd64=true efi_mmap=true efi_bs_not_terminated=false unknown_tags_ignored=0
GLACIER_MEMMAP_OK entries=6 zero_length=0 normalized=6 usable_bytes=0x7fe0000 reserved_bytes=0x0 acpi_bytes=0x0 total_bytes=0x8000000
GLACIER_BOOT_OK
GLACIER_IDLE_BEGIN
GLACIER_PIT_OK ticks=10 hz=100
GLACIER_HEARTBEAT ticks=100
GLACIER_HEARTBEAT ticks=200
";

    #[test]
    fn valid_log_passes_with_metrics() {
        let report = check_log(VALID_LOG);
        assert!(report.passed, "failures: {:?}", report.failures);
        assert_eq!(report.pit_ticks, Some(10));
        assert_eq!(report.first_heartbeat_ticks, Some(100));
        assert_eq!(report.last_heartbeat_ticks, Some(200));
        assert_eq!(report.heartbeat_count, 2);
    }

    #[test]
    fn valid_debugcon_mirror_passes() {
        let report = check_debugcon(VALID_LOG);
        assert!(report.passed, "failures: {:?}", report.failures);
    }

    #[test]
    fn missing_heartbeat_fails() {
        let log = VALID_LOG
            .lines()
            .filter(|line| !line.starts_with("GLACIER_HEARTBEAT"))
            .collect::<Vec<_>>()
            .join("\n");
        let report = check_log(&log);
        assert!(!report.passed);
        assert!(
            report
                .failures
                .iter()
                .any(|failure| failure.contains("GLACIER_HEARTBEAT"))
        );
    }

    #[test]
    fn incomplete_timeout_log_fails() {
        let log = "\
Glacier Kernel 1.0.0 (Fusion 1.0.0, x86_64, Multiboot2)
GLACIER_CPU_OK
GLACIER_GDT_OK
";
        let report = check_log(log);
        assert!(!report.passed);
        assert!(
            report
                .failures
                .iter()
                .any(|failure| failure.contains("GLACIER_IDT_OK"))
        );
    }

    #[test]
    fn out_of_order_markers_fail() {
        let log = VALID_LOG
            .replace("GLACIER_GDT_OK code=0x08 data=0x10 tss=0x18 ist1=double-fault\n", "")
            .replace(
                "GLACIER_IDT_OK vectors=0..47 double_fault_ist=1\n",
                "GLACIER_IDT_OK vectors=0..47 double_fault_ist=1\nGLACIER_GDT_OK code=0x08 data=0x10 tss=0x18 ist1=double-fault\n",
            );
        let report = check_log(&log);
        assert!(!report.passed);
        assert!(
            report
                .failures
                .iter()
                .any(|failure| failure.contains("out of order"))
        );
    }

    #[test]
    fn fatal_markers_take_precedence() {
        for fatal in [
            "GLACIER_BOOT_FAIL stage=bootinfo error=bad-magic",
            "GLACIER_PANIC panicked at test",
            "GLACIER_EXCEPTION vector=14 name=page-fault error=0x2",
            "GLACIER_MEMMAP_ERROR entries=1 error=bad-map",
        ] {
            let log = format!("{VALID_LOG}{fatal}\n");
            let report = check_log(&log);
            assert!(!report.passed, "fatal marker should fail: {fatal}");
            assert!(
                report
                    .failures
                    .iter()
                    .any(|failure| failure.contains("fatal marker"))
            );
        }
    }

    #[test]
    fn pit_ticks_and_rate_are_validated() {
        let too_low = VALID_LOG.replace(
            "GLACIER_PIT_OK ticks=10 hz=100",
            "GLACIER_PIT_OK ticks=9 hz=100",
        );
        assert!(!check_log(&too_low).passed);

        let wrong_rate = VALID_LOG.replace(
            "GLACIER_PIT_OK ticks=10 hz=100",
            "GLACIER_PIT_OK ticks=10 hz=50",
        );
        assert!(!check_log(&wrong_rate).passed);

        let malformed = VALID_LOG.replace(
            "GLACIER_PIT_OK ticks=10 hz=100",
            "GLACIER_PIT_OK ticks=abc hz=100",
        );
        assert!(!check_log(&malformed).passed);
    }

    #[test]
    fn heartbeat_must_start_and_advance() {
        let early = VALID_LOG.replace("GLACIER_HEARTBEAT ticks=100", "GLACIER_HEARTBEAT ticks=99");
        assert!(!check_log(&early).passed);

        let stuck = VALID_LOG.replace("GLACIER_HEARTBEAT ticks=200", "GLACIER_HEARTBEAT ticks=100");
        assert!(!check_log(&stuck).passed);
    }

    #[test]
    fn debugcon_without_kernel_banner_fails() {
        let report = check_debugcon("BIOS debug noise only\n");
        assert!(!report.passed);
        assert!(
            report
                .failures
                .iter()
                .any(|failure| failure.contains("banner"))
        );
    }

    #[test]
    fn missing_exception_selftest_fails() {
        let log = VALID_LOG
            .lines()
            .filter(|line| !line.starts_with("GLACIER_SELFTEST_EXCEPTION"))
            .collect::<Vec<_>>()
            .join("\n");
        let report = check_log(&log);
        assert!(!report.passed);
        assert!(
            report
                .failures
                .iter()
                .any(|failure| failure.contains("GLACIER_SELFTEST_EXCEPTION"))
        );
    }

    #[test]
    fn missing_grub_bootloader_identity_fails() {
        let log = VALID_LOG.replace("GLACIER_BOOTLOADER=GRUB 2.12-1ubuntu7\n", "");
        let report = check_log(&log);
        assert!(!report.passed);
        assert!(
            report
                .failures
                .iter()
                .any(|failure| failure.contains("GLACIER_BOOTLOADER"))
        );
    }

    #[test]
    fn bootinfo_must_report_terminated_efi_services_and_no_ignored_tags() {
        let services =
            VALID_LOG.replace("efi_bs_not_terminated=false", "efi_bs_not_terminated=true");
        assert!(!check_log(&services).passed);

        let ignored = VALID_LOG.replace("unknown_tags_ignored=0", "unknown_tags_ignored=1");
        assert!(!check_log(&ignored).passed);
    }

    fn fault_base() -> String {
        VALID_LOG
            .lines()
            .filter(|line| {
                !line.starts_with("GLACIER_IDLE_BEGIN")
                    && !line.starts_with("GLACIER_PIT_OK")
                    && !line.starts_with("GLACIER_HEARTBEAT")
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn exception_fault_log_passes_only_with_expected_exception() {
        let log = format!(
            "{}\nGLACIER_SELFTEST_FAULT mode=exception\nGLACIER_EXCEPTION vector=6 name=invalid-opcode error=0x0 rip=0x101234 cs=0x8 rflags=0x2 cr2=0x0\n",
            fault_base()
        );
        let report = check_fault_log(&log, "exception");
        assert!(report.passed, "failures: {:?}", report.failures);

        let missing = fault_base() + "\nGLACIER_SELFTEST_FAULT mode=exception\n";
        assert!(!check_fault_log(&missing, "exception").passed);

        let wrong_fault = format!(
            "{}GLACIER_SELFTEST_FAULT mode=exception\nGLACIER_PANIC panicked at wrong\n",
            VALID_LOG
                .split("GLACIER_IDLE_BEGIN")
                .next()
                .unwrap_or_default()
        );
        assert!(!check_fault_log(&wrong_fault, "exception").passed);
    }

    #[test]
    fn panic_fault_log_passes_only_with_expected_panic() {
        let log = format!(
            "{}\nGLACIER_SELFTEST_FAULT mode=panic\nGLACIER_PANIC panicked at glacier panic selftest\n",
            fault_base()
        );
        let report = check_fault_log(&log, "panic");
        assert!(report.passed, "failures: {:?}", report.failures);
        assert!(!check_fault_log(&log, "exception").passed);

        let continued = format!("{log}\nGLACIER_HEARTBEAT ticks=100\n");
        assert!(!check_fault_log(&continued, "panic").passed);
    }

    #[test]
    fn crlf_line_endings_are_accepted() {
        let log = VALID_LOG.replace('\n', "\r\n");
        let report = check_log(&log);
        assert!(report.passed, "failures: {:?}", report.failures);
    }

    #[test]
    fn leading_carriage_return_from_firmware_serial_is_tolerated() {
        let log = VALID_LOG.replacen('\n', "\n\r", 1);
        let report = check_log(&log);
        assert!(report.passed, "failures: {:?}", report.failures);
    }
}
