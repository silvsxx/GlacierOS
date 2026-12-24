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
Glacier Kernel task runner (Fusion 1.0.0 boot & CPU foundation)

USAGE
    scripts/glacier.ps1 <command> [-Boot]
    make <command>

COMMANDS
    help        Show this help
    doctor      Verify toolchain and environment (-Boot also requires GRUB/QEMU tools)
    fmt         Format the Rust workspace
    fmt-check   Check formatting without modifying files
    check       cargo check for host tools, boot library and freestanding kernel
    clippy      cargo clippy with warnings denied
    test        Run host-side unit tests (glacier-doctor, glacier-boot)
    probes      Compile and inspect freestanding C++20 and assembly toolchain probes
    build       Build host tools and kernel ELF; validate ELF/Multiboot2/symbols
    verify      Full Fusion 1.0.0 host verification pipeline; log to build/reports/verify.log
    clean       Remove the build/ output directory

NOT AVAILABLE ON THIS HOST
    iso, qemu, qemu-debug: require grub-mkrescue, grub-file, xorriso and
    qemu-system-x86_64, which are absent on the development host. QEMU boot
    validation for Fusion 1.0.0 is BLOCKED until those tools are available.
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
    Invoke-Native -Exe "cargo" -Arguments @("check", "-p", "glacier-boot") `
        -Title "cargo check (boot library)"
    Invoke-Native -Exe "cargo" -Arguments @("check", "-p", "glacier-doctor") `
        -Title "cargo check (host tool: glacier-doctor)"
    Invoke-Native -Exe "cargo" -Arguments @("check", "-p", "glacier-imagecheck") `
        -Title "cargo check (host tool: glacier-imagecheck)"
    Invoke-Native -Exe "cargo" -Arguments @("check", "-p", "glacier-kernel", "--target", "x86_64-unknown-none") `
        -Title "cargo check (kernel: x86_64-unknown-none)"
}

function Invoke-Clippy {
    Invoke-Native -Exe "cargo" -Arguments @("clippy", "-p", "glacier-boot", "-p", "glacier-doctor", "-p", "glacier-imagecheck", "--all-targets", "--", "-D", "warnings") `
        -Title "cargo clippy (boot library + host tools)"
    Invoke-Native -Exe "cargo" -Arguments @("clippy", "-p", "glacier-kernel", "--target", "x86_64-unknown-none", "--", "-D", "warnings") `
        -Title "cargo clippy (kernel)"
}

function Invoke-Test {
    Invoke-Native -Exe "cargo" -Arguments @("test", "-p", "glacier-boot") -Title "host unit tests (glacier-boot)"
    Invoke-Native -Exe "cargo" -Arguments @("test", "-p", "glacier-doctor") -Title "host unit tests (glacier-doctor)"
    Invoke-Native -Exe "cargo" -Arguments @("test", "-p", "glacier-imagecheck") -Title "host unit tests (glacier-imagecheck)"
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
    Invoke-Native -Exe "cargo" -Arguments @("build", "-p", "glacier-kernel", "--target", "x86_64-unknown-none", "--release") `
        -Title "cargo build (kernel ELF, release, x86_64-unknown-none)"

    $elf = Join-Path $BuildDir "cargo/x86_64-unknown-none/release/glacier-kernel"
    Assert-KernelImage -Elf $elf
    Write-Host "NOTE: build validates the static ELF/Multiboot2 image; QEMU boot validation is NOT performed."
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
