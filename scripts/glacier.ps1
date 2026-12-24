# Glacier Kernel task runner (Epoch 0.0.0).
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

    [switch]$Boot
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
Glacier Kernel task runner (Epoch 0.0.0 foundation; no bootable kernel yet)

USAGE
    scripts/glacier.ps1 <command> [-Boot]
    make <command>

COMMANDS
    help        Show this help
    doctor      Verify toolchain and environment (-Boot also requires GRUB/QEMU tools)
    fmt         Format the Rust workspace
    fmt-check   Check formatting without modifying files
    check       cargo check for host tool and freestanding kernel crate
    clippy      cargo clippy with warnings denied
    test        Run host-side unit tests
    probes      Compile and inspect freestanding C++20 and assembly toolchain probes
    build       Build host tool (release) and kernel crate (release, x86_64-unknown-none)
    verify      Run the full Epoch 0.0.0 verification pipeline; log to build/reports/verify.log
    clean       Remove the build/ output directory

NOT AVAILABLE IN EPOCH 0.0.0
    iso, qemu, qemu-debug: the kernel is not bootable yet; these arrive in Epoch 0.1.0.
"@ | Write-Host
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
    Invoke-Native -Exe "cargo" -Arguments @("check", "-p", "glacier-doctor") `
        -Title "cargo check (host tool: glacier-doctor)"
    Invoke-Native -Exe "cargo" -Arguments @("check", "-p", "glacier-kernel", "--target", "x86_64-unknown-none") `
        -Title "cargo check (kernel: x86_64-unknown-none)"
}

function Invoke-Clippy {
    Invoke-Native -Exe "cargo" -Arguments @("clippy", "-p", "glacier-doctor", "--all-targets", "--", "-D", "warnings") `
        -Title "cargo clippy (host tool)"
    Invoke-Native -Exe "cargo" -Arguments @("clippy", "-p", "glacier-kernel", "--target", "x86_64-unknown-none", "--", "-D", "warnings") `
        -Title "cargo clippy (kernel)"
}

function Invoke-Test {
    Invoke-Native -Exe "cargo" -Arguments @("test", "-p", "glacier-doctor") -Title "host unit tests"
}

function Invoke-Build {
    Invoke-Native -Exe "cargo" -Arguments @("build", "-p", "glacier-doctor", "--release") `
        -Title "cargo build (host tool, release)"
    Invoke-Native -Exe "cargo" -Arguments @("build", "-p", "glacier-kernel", "--target", "x86_64-unknown-none", "--release") `
        -Title "cargo build (kernel crate, release, x86_64-unknown-none)"

    $rlib = Join-Path $BuildDir "cargo/x86_64-unknown-none/release/libglacier_kernel.rlib"
    if (-not (Test-Path -Path $rlib -PathType Leaf)) {
        throw "expected kernel artifact not found: $rlib"
    }
    $size = (Get-Item -Path $rlib).Length
    if ($size -le 0) {
        throw "kernel artifact is empty: $rlib"
    }
    Write-Host "kernel artifact: $rlib ($size bytes)"
    Write-Host "NOTE: rlib only; no linked bootable ELF exists in Epoch 0.0.0."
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
        $done = "VERIFY: PASSED"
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
