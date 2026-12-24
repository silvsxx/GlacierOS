# Glacier Kernel task runner (Fusion 1.0.0).
#
# This script is the single source of truth for host-side build and
# verification tasks on Windows. The Makefile delegates to it.
# Compatible with Windows PowerShell 5.1+ and PowerShell 7+.
# Keep this file ASCII-only to avoid PowerShell 5.1 encoding pitfalls.
#
# Usage: powershell -NoProfile -ExecutionPolicy Bypass -File scripts/glacier.ps1 <command>
#
# See docs/architecture/BUILD_SYSTEM.md for the rationale and toolchain policy.

[CmdletBinding()]
param(
    [Parameter(Position = 0)]
    [string]$Command = "help",

    [switch]$Boot,

    [string]$Profile = "qemu-minimal",

    [string]$QemuPath = "",

    [string]$IsoPath = "",

    [int]$TimeoutSeconds = 20
)

Set-StrictMode -Version 2.0
$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
$BuildDir = Join-Path $Root "build"
$ReportDir = Join-Path $BuildDir "reports"
$ProbeDir = Join-Path $BuildDir "probe"
$script:ActiveLog = ""

function Invoke-Native {
    param(
        [Parameter(Mandatory = $true)][string]$Exe,
        [Parameter(Mandatory = $true)][string[]]$Arguments,
        [string]$Title = ""
    )

    if ($Title -ne "") {
        Write-Host ""
        Write-Host "== $Title =="
    }

    $prev = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    $global:LASTEXITCODE = 0
    try {
        $lines = & $Exe @Arguments 2>&1
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $prev
    }

    foreach ($line in @($lines)) {
        $text = "$line"
        Write-Host $text
        if ($script:ActiveLog -ne "") {
            Add-Content -Path $script:ActiveLog -Value $text -Encoding UTF8
        }
    }

    if ($code -ne 0) {
        $msg = "command failed (exit $code): $Exe $($Arguments -join ' ')"
        if ($script:ActiveLog -ne "") {
            Add-Content -Path $script:ActiveLog -Value $msg -Encoding UTF8
        }
        throw $msg
    }
}

function Show-Help {
    @"
Glacier Kernel task runner (Fusion 1.0.0 boot & CPU foundation)

USAGE
    scripts/glacier.ps1 <command> [-Boot]
    scripts/glacier.ps1 iso [-IsoPath <path>]
    scripts/glacier.ps1 qemu [-Profile qemu-minimal|qemu-debug] [-IsoPath <path>]
                              [-QemuPath <path>] [-TimeoutSeconds <seconds>]
    make <command>

COMMANDS
    help        Show this help
    doctor      Verify toolchain and environment (-Boot also requires GRUB/QEMU tools)
    fmt         Format the Rust workspace
    fmt-check   Check formatting without modifying files
    check       cargo check for host tools, boot library and freestanding kernel
    clippy      cargo clippy with warnings denied
    test        Run host-side unit tests (boot library and host tools)
    probes      Compile and inspect freestanding C++20 and assembly toolchain probes
    build       Build host tools and kernel ELF; validate ELF/Multiboot2/symbols
    verify      Full Fusion 1.0.0 host verification pipeline; log to build/reports/verify.log
    iso         Build GRUB 2 test ISO; FAILS with missing-tool report until GRUB/xorriso exist
    qemu        Boot the test ISO in QEMU, validate serial/debugcon logs, classify result
    qemu-debug  Same as qemu with a GDB stub (-s); logs still validated
    clean       Remove the build/ output directory

BOOT ENVIRONMENT NOTES
    QEMU: an existing qemu-system-x86_64 can be selected with -QemuPath or the
    GLACIER_QEMU environment variable when it is not on PATH.
    GRUB: grub-mkrescue, grub-file and xorriso are required for iso/qemu and are
    currently missing on the development host; those commands fail honestly
    without creating an ISO. See docs/boot/GRUB_MULTIBOOT2.md for setup steps.
"@ | Write-Host
}

function Find-Tool {
    param(
        [Parameter(Mandatory = $true)][string]$Name,
        [string]$Override = ""
    )

    if ($Override -ne "") {
        if (-not (Test-Path -Path $Override -PathType Leaf)) {
            throw "configured tool path does not exist: $Override"
        }
        return $Override
    }
    $cmd = Get-Command $Name -ErrorAction SilentlyContinue
    if ($null -eq $cmd) {
        return $null
    }
    return $cmd.Source
}

function Format-ProcessArg {
    param([Parameter(Mandatory = $true)][string]$Value)
    if ($Value -match '[\s"]') {
        return '"' + ($Value -replace '"', '\"') + '"'
    }
    return $Value
}

function Invoke-Doctor {
    $cargoArgs = @("run", "--quiet", "-p", "glacier-doctor", "--")
    if ($Boot) { $cargoArgs += "--boot" }
    Invoke-Native -Exe "cargo" -Arguments $cargoArgs -Title "Toolchain doctor"
}

function Invoke-Fmt {
    Invoke-Native -Exe "cargo" -Arguments @("fmt", "--all") -Title "cargo fmt"
}

function Invoke-FmtCheck {
    Invoke-Native -Exe "cargo" -Arguments @("fmt", "--all", "--", "--check") -Title "cargo fmt --check"
}

function Invoke-Check {
    Invoke-Native -Exe "cargo" -Arguments @("check", "-p", "glacier-boot") `
        -Title "cargo check (boot library)"
    Invoke-Native -Exe "cargo" -Arguments @("check", "-p", "glacier-doctor") `
        -Title "cargo check (host tool: glacier-doctor)"
    Invoke-Native -Exe "cargo" -Arguments @("check", "-p", "glacier-imagecheck") `
        -Title "cargo check (host tool: glacier-imagecheck)"
    Invoke-Native -Exe "cargo" -Arguments @("check", "-p", "glacier-bootcheck") `
        -Title "cargo check (host tool: glacier-bootcheck)"
    Invoke-Native -Exe "cargo" -Arguments @("check", "-p", "glacier-kernel", "--target", "x86_64-unknown-none") `
        -Title "cargo check (kernel: x86_64-unknown-none)"
}

function Invoke-Clippy {
    Invoke-Native -Exe "cargo" -Arguments @("clippy", "-p", "glacier-boot", "-p", "glacier-doctor", "-p", "glacier-imagecheck", "-p", "glacier-bootcheck", "--all-targets", "--", "-D", "warnings") `
        -Title "cargo clippy (boot library + host tools)"
    Invoke-Native -Exe "cargo" -Arguments @("clippy", "-p", "glacier-kernel", "--target", "x86_64-unknown-none", "--", "-D", "warnings") `
        -Title "cargo clippy (kernel)"
}

function Invoke-Test {
    Invoke-Native -Exe "cargo" -Arguments @("test", "-p", "glacier-boot") -Title "host unit tests (glacier-boot)"
    Invoke-Native -Exe "cargo" -Arguments @("test", "-p", "glacier-doctor") -Title "host unit tests (glacier-doctor)"
    Invoke-Native -Exe "cargo" -Arguments @("test", "-p", "glacier-imagecheck") -Title "host unit tests (glacier-imagecheck)"
    Invoke-Native -Exe "cargo" -Arguments @("test", "-p", "glacier-bootcheck") -Title "host unit tests (glacier-bootcheck)"
}

function Assert-KernelImage {
    param(
        [Parameter(Mandatory = $true)][string]$Elf
    )

    if (-not (Test-Path -Path $Elf -PathType Leaf)) {
        throw "expected kernel ELF not found: $Elf"
    }
    $size = (Get-Item -Path $Elf).Length
    if ($size -le 0) {
        throw "kernel ELF is empty: $Elf"
    }

    Write-Host ""
    Write-Host "== Kernel ELF inspection =="
    $global:LASTEXITCODE = 0
    $hdr = (& readelf -h $Elf | Out-String)
    if ($LASTEXITCODE -ne 0) { throw "readelf -h failed for $Elf" }
    if ($hdr -notmatch "ELF64") { throw "kernel image is not ELF64: $Elf" }
    if ($hdr -notmatch "EXEC") { throw "kernel image is not an EXEC executable: $Elf" }
    if ($hdr -notmatch "X86-64") { throw "kernel image is not x86-64: $Elf" }

    $global:LASTEXITCODE = 0
    $secs = (& readelf -SW $Elf | Out-String)
    if ($LASTEXITCODE -ne 0) { throw "readelf -SW failed for $Elf" }
    foreach ($section in @(".text", ".rodata", ".bss")) {
        if ($secs -notmatch [regex]::Escape($section)) {
            throw "required section $section not found in $Elf"
        }
    }

    $global:LASTEXITCODE = 0
    $syms = (& readelf -sW $Elf | Out-String)
    if ($LASTEXITCODE -ne 0) { throw "readelf -sW failed for $Elf" }
    foreach ($symbol in @("_start32", "entry64", "glacier_kernel_main", "isr_stub_table")) {
        if ($syms -notmatch ("(?m)\b" + [regex]::Escape($symbol) + "\b")) {
            throw "required symbol $symbol not found in $Elf"
        }
    }
    if ($syms -match "(?m)^[ \t]*\d+:[ \t]+\S+[ \t]+\S+[ \t]+\S+[ \t]+\S+[ \t]+\S+[ \t]+UND[ \t]+\S+") {
        throw "kernel ELF has undefined symbols: $Elf"
    }

    $global:LASTEXITCODE = 0
    $relocs = (& readelf -rW $Elf | Out-String)
    if ($LASTEXITCODE -ne 0) { throw "readelf -rW failed for $Elf" }
    if ($relocs -notmatch "There are no relocations") {
        throw "kernel ELF still contains relocations (static image expected): $Elf"
    }

    $hash = (Get-FileHash -Path $Elf -Algorithm SHA256).Hash
    Write-Host "kernel ELF: $Elf ($size bytes)"
    Write-Host "kernel ELF SHA-256: $hash"

    Invoke-Native -Exe "cargo" -Arguments @("run", "--quiet", "-p", "glacier-imagecheck", "--", $Elf) `
        -Title "kernel image validation (ELF64 + Multiboot2)"
}

function Invoke-Build {
    Invoke-Native -Exe "cargo" -Arguments @("build", "-p", "glacier-doctor", "--release") `
        -Title "cargo build (host tool: glacier-doctor, release)"
    Invoke-Native -Exe "cargo" -Arguments @("build", "-p", "glacier-imagecheck", "--release") `
        -Title "cargo build (host tool: glacier-imagecheck, release)"
    Invoke-Native -Exe "cargo" -Arguments @("build", "-p", "glacier-bootcheck", "--release") `
        -Title "cargo build (host tool: glacier-bootcheck, release)"
    Invoke-Native -Exe "cargo" -Arguments @("build", "-p", "glacier-kernel", "--target", "x86_64-unknown-none", "--release") `
        -Title "cargo build (kernel ELF, release, x86_64-unknown-none)"

    $elf = Join-Path $BuildDir "cargo/x86_64-unknown-none/release/glacier-kernel"
    Assert-KernelImage -Elf $elf
    Write-Host "NOTE: build validates the static ELF/Multiboot2 image; QEMU boot validation is NOT performed."
}

function Invoke-Iso {
    $grubMkrescue = Find-Tool -Name "grub-mkrescue"
    $grubFile = Find-Tool -Name "grub-file"
    $xorriso = Find-Tool -Name "xorriso"
    $missing = @()
    if ($null -eq $grubMkrescue) { $missing += "grub-mkrescue" }
    if ($null -eq $grubFile) { $missing += "grub-file" }
    if ($null -eq $xorriso) { $missing += "xorriso" }
    if ($missing.Count -gt 0) {
        throw ("ISO build BLOCKED: missing boot tool(s): " + ($missing -join ", ") + ". No ISO was created. Install GRUB 2 ISO tooling and xorriso, verify with 'scripts/glacier.ps1 doctor -Boot', and see docs/boot/GRUB_MULTIBOOT2.md.")
    }

    Invoke-Build
    $elf = Join-Path $BuildDir "cargo/x86_64-unknown-none/release/glacier-kernel"
    $isoRoot = Join-Path $BuildDir "iso/root"
    $isoBoot = Join-Path $isoRoot "boot"
    $isoBootGrub = Join-Path $isoRoot "boot/grub"
    if (Test-Path -Path $isoRoot) {
        Remove-Item -Path $isoRoot -Recurse -Force
    }
    New-Item -ItemType Directory -Force -Path $isoBootGrub | Out-Null
    Copy-Item -Path (Join-Path $Root "boot/grub/grub.cfg") -Destination (Join-Path $isoBootGrub "grub.cfg")
    Copy-Item -Path $elf -Destination (Join-Path $isoBoot "glacier-kernel.elf")

    Invoke-Native -Exe $grubFile -Arguments @("--is-x86-multiboot2", $elf) -Title "GRUB Multiboot2 header validation"

    $isoOut = $IsoPath
    if ($isoOut -eq "") {
        $isoOut = Join-Path $BuildDir "iso/glacier.iso"
    }
    $isoParent = Split-Path -Parent $isoOut
    if ($isoParent -ne "" -and -not (Test-Path -Path $isoParent)) {
        New-Item -ItemType Directory -Force -Path $isoParent | Out-Null
    }
    if (Test-Path -Path $isoOut) {
        Remove-Item -Path $isoOut -Force
    }
    Invoke-Native -Exe $grubMkrescue -Arguments @("-o", $isoOut, $isoRoot) -Title "Build GRUB 2 test ISO"
    if (-not (Test-Path -Path $isoOut -PathType Leaf)) {
        throw "grub-mkrescue returned success but the ISO file was not created: $isoOut"
    }
    $isoInfo = Get-Item -Path $isoOut
    if ($isoInfo.Length -le 0) {
        throw "GRUB test ISO is empty: $isoOut"
    }
    $hash = (Get-FileHash -Path $isoOut -Algorithm SHA256).Hash
    Write-Host "ISO built: $isoOut ($($isoInfo.Length) bytes)"
    Write-Host "ISO SHA-256: $hash"
    Write-Host "Next: scripts/glacier.ps1 qemu -IsoPath `"$isoOut`""
}

function Get-QemuProfile {
    param([Parameter(Mandatory = $true)][string]$Name)
    switch ($Name) {
        "qemu-minimal" {
            return @{
                Name = "qemu-minimal"
                Machine = "q35"
                Cpu = "qemu64"
                Smp = "1"
                Memory = "256M"
                ExtraArgs = @()
            }
        }
        "qemu-debug" {
            return @{
                Name = "qemu-debug"
                Machine = "q35"
                Cpu = "qemu64"
                Smp = "1"
                Memory = "256M"
                ExtraArgs = @("-s")
            }
        }
        default {
            throw "unsupported QEMU profile '$Name' (supported: qemu-minimal, qemu-debug)"
        }
    }
}

function Invoke-Qemu {
    param([Parameter(Mandatory = $true)][string]$ProfileName)

    $qemuProfile = Get-QemuProfile -Name $ProfileName
    $qemuOverride = $QemuPath
    if ($qemuOverride -eq "" -and $env:GLACIER_QEMU) {
        $qemuOverride = $env:GLACIER_QEMU
    }
    $qemu = Find-Tool -Name "qemu-system-x86_64" -Override $qemuOverride
    if ($null -eq $qemu) {
        throw "QEMU validation BLOCKED: qemu-system-x86_64 not found on PATH and no -QemuPath/GLACIER_QEMU was provided. See docs/boot/GRUB_MULTIBOOT2.md."
    }

    $iso = $IsoPath
    if ($iso -eq "") {
        $iso = Join-Path $BuildDir "iso/glacier.iso"
    }
    if (-not (Test-Path -Path $iso -PathType Leaf)) {
        throw "test ISO not found: $iso. Build it with 'scripts/glacier.ps1 iso' (currently blocked while GRUB/xorriso are missing); no QEMU boot was attempted."
    }
    $elf = Join-Path $BuildDir "cargo/x86_64-unknown-none/release/glacier-kernel"
    if (-not (Test-Path -Path $elf -PathType Leaf)) {
        throw "kernel ELF not found: $elf; run 'scripts/glacier.ps1 build' first"
    }

    $timestamp = Get-Date -Format "yyyyMMdd-HHmmss"
    $runDir = Join-Path $BuildDir ("qemu/" + $ProfileName + "/" + $timestamp)
    New-Item -ItemType Directory -Force -Path $runDir | Out-Null
    $serialLog = Join-Path $runDir "serial.log"
    $debugconLog = Join-Path $runDir "debugcon.log"
    $bootcheckLog = Join-Path $runDir "bootcheck.log"
    $runJson = Join-Path $runDir "run.json"

    $qemuVersion = ""
    $prev = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    $global:LASTEXITCODE = 0
    try {
        $qemuVersion = (@(& $qemu --version 2>&1) | Select-Object -First 1 | Out-String).Trim()
    } finally {
        $ErrorActionPreference = $prev
    }
    $isoHash = (Get-FileHash -Path $iso -Algorithm SHA256).Hash
    $elfHash = (Get-FileHash -Path $elf -Algorithm SHA256).Hash

    $qemuArgs = @(
        "-machine", $qemuProfile.Machine,
        "-cpu", $qemuProfile.Cpu,
        "-smp", $qemuProfile.Smp,
        "-m", $qemuProfile.Memory,
        "-accel", "tcg",
        "-boot", "d",
        "-cdrom", $iso,
        "-display", "none",
        "-no-reboot",
        "-monitor", "none",
        "-serial", ("file:" + $serialLog),
        "-debugcon", ("file:" + $debugconLog),
        "-global", "isa-debugcon.iobase=0xE9"
    )
    if ($qemuProfile.ExtraArgs.Count -gt 0) {
        $qemuArgs += $qemuProfile.ExtraArgs
    }

    Write-Host ""
    Write-Host "== QEMU boot validation ($ProfileName) =="
    Write-Host ("QEMU: " + $qemu)
    Write-Host ("QEMU version: " + $qemuVersion)
    Write-Host ("ISO: " + $iso + " SHA-256=" + $isoHash)
    Write-Host ("Timeout: " + $TimeoutSeconds + "s")
    Write-Host ("Run dir: " + $runDir)

    $argString = (($qemuArgs | ForEach-Object { Format-ProcessArg -Value $_ }) -join " ")
    $proc = Start-Process -FilePath $qemu -ArgumentList $argString -PassThru -WindowStyle Hidden
    $started = Get-Date
    $stoppedByHarness = $false
    $timedOut = $false
    $exitedEarly = $false
    $evidenceReady = $false

    try {
        while ($true) {
            Start-Sleep -Milliseconds 200
            if ($proc.HasExited) {
                $exitedEarly = $true
                break
            }
            $elapsed = ((Get-Date) - $started).TotalSeconds
            if ($elapsed -ge $TimeoutSeconds) {
                $timedOut = $true
                break
            }
            if (Test-Path -Path $serialLog -PathType Leaf) {
                $text = ""
                try {
                    $text = [System.IO.File]::ReadAllText($serialLog)
                } catch {
                    $text = ""
                }
                if ($text -match "(?m)^(GLACIER_BOOT_FAIL|GLACIER_PANIC|GLACIER_EXCEPTION|GLACIER_MEMMAP_ERROR)\b") {
                    break
                }
                $heartbeatMatches = [regex]::Matches($text, "(?m)^GLACIER_HEARTBEAT ticks=")
                if ($heartbeatMatches.Count -ge 2) {
                    $evidenceReady = $true
                    break
                }
            }
        }
    } finally {
        if ($null -ne $proc -and -not $proc.HasExited) {
            try {
                Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
            } catch {
            }
            $stoppedByHarness = $true
            try {
                $proc.WaitForExit(3000) | Out-Null
            } catch {
            }
        }
    }
    Start-Sleep -Milliseconds 200

    $exitCode = $null
    if ($proc.HasExited) {
        try {
            $exitCode = $proc.ExitCode
        } catch {
            $exitCode = $null
        }
    }

    $classification = ""
    if ($timedOut) {
        $classification = "TIMEOUT"
    } elseif ($exitedEarly) {
        $classification = "EARLY_EXIT"
    } elseif (-not $evidenceReady) {
        $classification = "KERNEL_FAILURE"
    }

    $bootcheckOutput = @()
    $bootcheckExit = 1
    $prev = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    $global:LASTEXITCODE = 0
    try {
        $bootcheckArgs = @("run", "--quiet", "-p", "glacier-bootcheck", "--", "--serial", $serialLog)
        if (Test-Path -Path $debugconLog -PathType Leaf) {
            $bootcheckArgs += @("--debugcon", $debugconLog)
        }
        $bootcheckOutput = & cargo @bootcheckArgs 2>&1
        $bootcheckExit = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $prev
    }
    $bootcheckText = (@($bootcheckOutput) | ForEach-Object { "$_" }) -join [Environment]::NewLine
    if ($bootcheckText -ne "") {
        Set-Content -Path $bootcheckLog -Value $bootcheckText -Encoding UTF8
    }
    Write-Host "--- bootcheck ---"
    if ($bootcheckText -ne "") {
        Write-Host $bootcheckText
    }

    if ($classification -eq "") {
        if ($bootcheckExit -eq 0) {
            $classification = "PASS"
        } else {
            $classification = "BOOTCHECK_FAILED"
        }
    }
    $passed = ($classification -eq "PASS")

    $summary = [ordered]@{
        profile = $qemuProfile.Name
        qemu_path = $qemu
        qemu_version = $qemuVersion
        iso_path = $iso
        iso_sha256 = $isoHash
        kernel_elf_sha256 = $elfHash
        timeout_seconds = $TimeoutSeconds
        command = $qemuArgs
        serial_log = $serialLog
        debugcon_log = $debugconLog
        bootcheck_log = $bootcheckLog
        bootcheck_exit = $bootcheckExit
        classification = $classification
        passed = $passed
        stopped_by_harness = $stoppedByHarness
        timed_out = $timedOut
        exited_early = $exitedEarly
        qemu_exit_code = $exitCode
    }
    $summary | ConvertTo-Json -Depth 4 | Set-Content -Path $runJson -Encoding UTF8

    Write-Host ("QEMU validation result: " + $classification + " (run.json: " + $runJson + ")")
    if (-not $passed) {
        throw ("QEMU boot validation FAILED: classification=" + $classification + "; logs preserved in " + $runDir)
    }
    Write-Host "QEMU BOOT VALIDATION: PASSED (serial/debugcon markers and periodic heartbeat observed)"
}

function Invoke-Probes {
    New-Item -ItemType Directory -Force -Path $ProbeDir | Out-Null
    $cppSrc = Join-Path $Root "tests/toolchain/cpp_probe.cpp"
    $cppObj = Join-Path $ProbeDir "cpp_probe.o"
    $asmSrc = Join-Path $Root "tests/toolchain/asm_probe.S"
    $asmObj = Join-Path $ProbeDir "asm_probe.o"

    $cppFlags = @(
        "--target=x86_64-unknown-none-elf",
        "-std=c++20",
        "-ffreestanding",
        "-fno-exceptions",
        "-fno-rtti",
        "-fno-use-cxa-atexit",
        "-fno-threadsafe-statics",
        "-mno-red-zone",
        "-mcmodel=kernel",
        "-Wall",
        "-Wextra",
        "-Werror",
        "-c"
    )
    Invoke-Native -Exe "clang++" -Arguments ($cppFlags + @($cppSrc, "-o", $cppObj)) `
        -Title "freestanding C++20 probe compile"

    $asmFlags = @("--target=x86_64-unknown-none-elf", "-c")
    Invoke-Native -Exe "clang" -Arguments ($asmFlags + @($asmSrc, "-o", $asmObj)) `
        -Title "freestanding x86_64 assembly probe compile"

    foreach ($obj in @($cppObj, $asmObj)) {
        $global:LASTEXITCODE = 0
        $hdr = (& readelf -h $obj | Out-String)
        if ($LASTEXITCODE -ne 0) { throw "readelf -h failed for $obj" }
        if ($hdr -notmatch "ELF64") { throw "not an ELF64 object: $obj" }
        if ($hdr -notmatch "X86-64") { throw "not an x86_64 object: $obj" }
    }

    # The C++ object must be self-contained: no undefined symbols, no global
    # constructor/destructor arrays, no implicit runtime startup.
    $global:LASTEXITCODE = 0
    $cppSyms = (& readelf -sW $cppObj | Out-String)
    if ($LASTEXITCODE -ne 0) { throw "readelf -sW failed for $cppObj" }
    if ($cppSyms -match "(?m)^[ \t]*\d+:[ \t]+\S+[ \t]+\S+[ \t]+\S+[ \t]+\S+[ \t]+\S+[ \t]+UND[ \t]+\S+") {
        throw "C++ probe has undefined symbols (hosted runtime dependency?):`n$cppSyms"
    }
    $global:LASTEXITCODE = 0
    $cppSecs = (& readelf -SW $cppObj | Out-String)
    if ($LASTEXITCODE -ne 0) { throw "readelf -SW failed for $cppObj" }
    if ($cppSecs -match "\.init_array|\.ctors|\.dtors") {
        throw "C++ probe has static initialization sections: $cppObj"
    }

    $global:LASTEXITCODE = 0
    $asmSyms = (& readelf -sW $asmObj | Out-String)
    if ($LASTEXITCODE -ne 0) { throw "readelf -sW failed for $asmObj" }
    if ($asmSyms -notmatch "glacier_asm_probe") {
        throw "assembly probe symbol not found: glacier_asm_probe"
    }

    Write-Host "probe objects OK: cpp_probe.o, asm_probe.o (ELF64 x86_64, self-contained)"
}

function Invoke-Verify {
    New-Item -ItemType Directory -Force -Path $ReportDir | Out-Null
    $log = Join-Path $ReportDir "verify.log"
    Set-Content -Path $log -Value ("Glacier Kernel verify log - " + (Get-Date -Format "yyyy-MM-dd HH:mm:ss")) -Encoding UTF8
    $script:ActiveLog = $log
    try {
        Invoke-Doctor
        Invoke-FmtCheck
        Invoke-Check
        Invoke-Clippy
        Invoke-Test
        Invoke-Build
        Invoke-Probes
        $done = "VERIFY: PASSED (host-side Fusion 1.0.0; QEMU boot validation not performed)"
        Write-Host ""
        Write-Host $done
        Add-Content -Path $log -Value $done -Encoding UTF8
    } catch {
        $failed = "VERIFY: FAILED - $($_.Exception.Message)"
        Add-Content -Path $log -Value $failed -Encoding UTF8
        Write-Host ""
        Write-Host $failed
        throw
    } finally {
        $script:ActiveLog = ""
    }
}

function Invoke-Clean {
    if (Test-Path -Path $BuildDir) {
        Remove-Item -Path $BuildDir -Recurse -Force
        Write-Host "removed $BuildDir"
    } else {
        Write-Host "nothing to clean ($BuildDir does not exist)"
    }
}

Push-Location $Root
try {
    switch ($Command) {
        "help"      { Show-Help }
        "doctor"    { Invoke-Doctor }
        "fmt"       { Invoke-Fmt }
        "fmt-check" { Invoke-FmtCheck }
        "check"     { Invoke-Check }
        "clippy"    { Invoke-Clippy }
        "test"      { Invoke-Test }
        "probes"    { Invoke-Probes }
        "build"     { Invoke-Build }
        "iso"       { Invoke-Iso }
        "qemu"      { Invoke-Qemu -ProfileName $Profile }
        "qemu-debug" { Invoke-Qemu -ProfileName "qemu-debug" }
        "verify"    { Invoke-Verify }
        "clean"     { Invoke-Clean }
        default {
            Write-Host "glacier.ps1: unknown command '$Command'"
            Write-Host "Run 'scripts/glacier.ps1 help' or 'make help' for usage."
            exit 2
        }
    }
} catch {
    Write-Host ""
    Write-Host ("ERROR: " + $_.Exception.Message)
    exit 1
} finally {
    Pop-Location
}
