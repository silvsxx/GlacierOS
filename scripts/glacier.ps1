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

    [string]$BootMode = "normal",

    [string]$QemuPath = "",

    [string]$OvmfCode = "",

    [string]$OvmfVars = "",

    [string]$IsoPath = "",

    [int]$TimeoutSeconds = 20
)

Set-StrictMode -Version 2.0
$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
$BuildDir = Join-Path $Root "build"
$ReportDir = Join-Path $BuildDir "reports"
$ProbeDir = Join-Path $BuildDir "probe"
$BootToolsDir = Join-Path $BuildDir "boottools"
$ToolCacheDir = Join-Path $BuildDir "toolcache"
$script:ActiveLog = ""

# Pinned project-local boot tooling. Archives are downloaded into the
# git-ignored build/toolcache directory, SHA-256 verified, and extracted into
# build/boottools. No global installation or PATH modification is performed.
$GrubPackage = @{
    Name = "grub-efi-amd64-bin_2.12-1ubuntu7_amd64.deb"
    Url = "https://archive.ubuntu.com/ubuntu/pool/main/g/grub2-unsigned/grub-efi-amd64-bin_2.12-1ubuntu7_amd64.deb"
    Sha256 = "07EF0179D3CFA36ADC9F75F7710984AA5693CB587B319B2C7F48FCDA939BE703"
}
$XorrisoPackages = @(
    @{ Name = "xorriso-1.5.8.2-1-x86_64.pkg.tar.zst"; Sha256 = "D97AED8EA0BE8A247AF5487AA3FC0790FCF488DA9FC5C4964E7D73E5542B1036" },
    @{ Name = "msys2-runtime-3.6.9-2-x86_64.pkg.tar.zst"; Sha256 = "20F39AD6D0FD2AAE93CA84C2E9EFBE567D3D7F5D465DC0810B700D7CBAC0C3A4" },
    @{ Name = "libbz2-1.0.8-5-x86_64.pkg.tar.zst"; Sha256 = "B4A7394F5A93DC1596B6D46AA18C6365E2126A44E0355E48092C55E986833C0C" },
    @{ Name = "libiconv-1.19.1-1-x86_64.pkg.tar.zst"; Sha256 = "74EFD2897AAB2C68E465C6554E615D40C3C83D2E0A51A87309851030CA794CB9" },
    @{ Name = "libreadline-8.3.006-2-x86_64.pkg.tar.zst"; Sha256 = "E6C44CCA4DCFD3821A4BCFCA36BFEF244AF184E6963076BFCB15727001BFE8D2" },
    @{ Name = "ncurses-6.6-2-x86_64.pkg.tar.zst"; Sha256 = "828C92F09B17F00D3B49362FCFA4AFFA58E5E50E238F290EA36EB7A690DA3ACB" },
    @{ Name = "zlib-1.4-1-x86_64.pkg.tar.zst"; Sha256 = "BAFD3ABF8B773EC28B6571D465A53A4E7AFED4824CC1EEC52F3BFBD6FA556AB9" }
)
$MsysBaseUrl = "https://repo.msys2.org/msys/x86_64/"
$GrubModules = @("multiboot2", "relocator", "boot", "elf", "linux", "mmap", "net", "video", "acpi")
$GrubLists = @("command.lst", "moddep.lst", "fs.lst", "partmap.lst")
$XorrisoDlls = @("msys-2.0.dll", "msys-bz2-1.dll", "msys-iconv-2.dll", "msys-readline8.dll", "msys-ncursesw6.dll", "msys-z.dll")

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
    scripts/glacier.ps1 boottools
    scripts/glacier.ps1 iso [-IsoPath <path>] [-BootMode normal|fault-exception|fault-panic]
    scripts/glacier.ps1 qemu [-Profile qemu-minimal|qemu-debug] [-IsoPath <path>]
                              [-BootMode normal|fault-exception|fault-panic]
                              [-QemuPath <path>] [-OvmfCode <path>] [-OvmfVars <path>]
                              [-TimeoutSeconds <seconds>]
    make <command>

COMMANDS
    help        Show this help
    toolcache   Download and verify pinned project-local boot tooling (GRUB EFI, xorriso)
    doctor      Verify toolchain and environment (-Boot also reports QEMU/OVMF status)
    fmt         Format the Rust workspace
    fmt-check   Check formatting without modifying files
    check       cargo check for host tools, boot library and freestanding kernel
    clippy      cargo clippy with warnings denied
    test        Run host-side unit tests (boot library and host tools)
    probes      Compile and inspect freestanding C++20 and assembly toolchain probes
    build       Build host tools and kernel ELF; validate ELF/Multiboot2/symbols
    verify      Full Fusion 1.0.0 host verification pipeline; log to build/reports/verify.log
    iso         Build UEFI bootable ISO (FAT16 ESP + GRUB 2 EFI + Multiboot2 kernel)
    qemu        Boot the ISO in QEMU with OVMF UEFI firmware, validate logs, classify
    qemu-debug  Same as qemu with a GDB stub (-s); logs still validated
    Fault boot modes add glacier.selftest=<exception|panic> to the GRUB command
    line and validate the expected fatal exception/panic log path.
    clean       Remove the build/ output directory

BOOT ENVIRONMENT NOTES
    QEMU: select qemu-system-x86_64 with -QemuPath or the GLACIER_QEMU environment
    variable when it is not on PATH. OVMF firmware defaults to the share directory
    of the selected QEMU installation; override with -OvmfCode/-OvmfVars or
    GLACIER_OVMF_CODE/GLACIER_OVMF_VARS.
    GRUB/xorriso: fetched as pinned, SHA-256-verified archives into the
    git-ignored build/toolcache cache and extracted to build/boottools. No
    global install or PATH change is required. See docs/boot/GRUB_MULTIBOOT2.md.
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

function Convert-ToMsysPath {
    param([Parameter(Mandatory = $true)][string]$Path)
    $full = [System.IO.Path]::GetFullPath($Path)
    if ($full -match '^([A-Za-z]):\\(.*)$') {
        $drive = $Matches[1].ToLowerInvariant()
        $rest = $Matches[2] -replace '\\', '/'
        return "/cygdrive/$drive/$rest"
    }
    return ($full -replace '\\', '/')
}

function Get-VerifiedDownload {
    param(
        [Parameter(Mandatory = $true)][string]$Name,
        [Parameter(Mandatory = $true)][string]$Url,
        [Parameter(Mandatory = $true)][string]$Sha256
    )
    $expected = $Sha256.ToUpperInvariant()
    $downloads = Join-Path $ToolCacheDir "downloads"
    New-Item -ItemType Directory -Force -Path $downloads | Out-Null
    $dest = Join-Path $downloads $Name
    if (Test-Path -Path $dest -PathType Leaf) {
        $current = (Get-FileHash -Path $dest -Algorithm SHA256).Hash
        if ($current -eq $expected) {
            Write-Host "toolcache: verified cached $Name"
            return $dest
        }
        Write-Host "toolcache: cached $Name hash mismatch; re-downloading"
        Remove-Item -Path $dest -Force
    }
    $part = $dest + ".part"
    if (Test-Path -Path $part) {
        Remove-Item -Path $part -Force
    }
    Write-Host "toolcache: downloading $Url"
    $prev = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    $global:LASTEXITCODE = 0
    try {
        & curl.exe -fsSL --retry 2 --retry-delay 1 -o $part $Url
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $prev
    }
    if ($code -ne 0) {
        if (Test-Path -Path $part) { Remove-Item -Path $part -Force }
        throw "download failed (exit $code): $Url"
    }
    $actual = (Get-FileHash -Path $part -Algorithm SHA256).Hash
    if ($actual -ne $expected) {
        Remove-Item -Path $part -Force
        throw "SHA-256 mismatch for $Name (expected $expected, got $actual)"
    }
    Move-Item -Path $part -Destination $dest -Force
    Write-Host "toolcache: verified $Name ($actual)"
    return $dest
}

function Expand-DebData {
    param(
        [Parameter(Mandatory = $true)][string]$Deb,
        [Parameter(Mandatory = $true)][string]$DestDir
    )
    if (Test-Path -Path $DestDir) {
        Remove-Item -Path $DestDir -Recurse -Force
    }
    New-Item -ItemType Directory -Force -Path $DestDir | Out-Null
    $tmp = Join-Path $ToolCacheDir "tmp"
    New-Item -ItemType Directory -Force -Path $tmp | Out-Null
    $dataTar = $null
    $stream = [System.IO.File]::OpenRead($Deb)
    try {
        $magic = New-Object byte[] 8
        if ($stream.Read($magic, 0, 8) -ne 8) { throw "invalid .deb archive: $Deb" }
        if ([System.Text.Encoding]::ASCII.GetString($magic) -ne "!<arch>`n") {
            throw "invalid .deb ar magic: $Deb"
        }
        while ($stream.Position -lt $stream.Length) {
            $header = New-Object byte[] 60
            if ($stream.Read($header, 0, 60) -ne 60) { break }
            $name = [System.Text.Encoding]::ASCII.GetString($header, 0, 16).Trim()
            $sizeText = [System.Text.Encoding]::ASCII.GetString($header, 48, 10).Trim()
            $size = [int64]::Parse($sizeText)
            if ($name.StartsWith("data.tar")) {
                $dataTar = Join-Path $tmp $name
                if (Test-Path -Path $dataTar) { Remove-Item -Path $dataTar -Force }
                $out = [System.IO.File]::Create($dataTar)
                try {
                    $buffer = New-Object byte[] 81920
                    $remaining = $size
                    while ($remaining -gt 0) {
                        $want = [int][Math]::Min($buffer.Length, $remaining)
                        $got = $stream.Read($buffer, 0, $want)
                        if ($got -le 0) { throw "unexpected end of .deb data member: $Deb" }
                        $out.Write($buffer, 0, $got)
                        $remaining -= $got
                    }
                } finally {
                    $out.Dispose()
                }
                $skip = $size
                if (($skip % 2) -ne 0) { $skip++ }
                $stream.Position = $stream.Position + $skip
            } else {
                $skip = $size
                if (($skip % 2) -ne 0) { $skip++ }
                $stream.Position = $stream.Position + $skip
            }
        }
    } finally {
        $stream.Dispose()
    }
    if ($null -eq $dataTar) {
        throw "no data.tar member found in $Deb"
    }
    $prev = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    $global:LASTEXITCODE = 0
    try {
        & tar.exe -xf $dataTar -C $DestDir
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $prev
    }
    Remove-Item -Path $dataTar -Force -ErrorAction SilentlyContinue
    if ($code -ne 0) { throw "tar extraction failed (exit $code): $dataTar" }
}

function Expand-PkgTarZst {
    param(
        [Parameter(Mandatory = $true)][string]$Archive,
        [Parameter(Mandatory = $true)][string]$DestDir
    )
    if (Test-Path -Path $DestDir) {
        Remove-Item -Path $DestDir -Recurse -Force
    }
    New-Item -ItemType Directory -Force -Path $DestDir | Out-Null
    $prev = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    $global:LASTEXITCODE = 0
    try {
        & tar.exe -xf $Archive -C $DestDir
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $prev
    }
    if ($code -ne 0) { throw "tar extraction failed (exit $code): $Archive" }
}

function Ensure-BootTools {
    $grubDir = Join-Path $BootToolsDir "grub"
    $grubModulesDir = Join-Path $grubDir "x86_64-efi"
    $xorrisoDir = Join-Path $BootToolsDir "xorriso"
    $grubEfi = Join-Path $grubDir "grubx64.efi"
    $xorrisoExe = Join-Path $xorrisoDir "xorriso.exe"

    $modulesOk = Test-Path -Path $grubEfi -PathType Leaf
    if ($modulesOk) {
        foreach ($mod in $GrubModules) {
            if (-not (Test-Path -Path (Join-Path $grubModulesDir ($mod + ".mod")) -PathType Leaf)) {
                $modulesOk = $false
                break
            }
        }
    }
    if ($modulesOk) {
        foreach ($list in $GrubLists) {
            if (-not (Test-Path -Path (Join-Path $grubModulesDir $list) -PathType Leaf)) {
                $modulesOk = $false
                break
            }
        }
    }
    $xorrisoOk = Test-Path -Path $xorrisoExe -PathType Leaf
    if ($xorrisoOk) {
        foreach ($dll in $XorrisoDlls) {
            if (-not (Test-Path -Path (Join-Path $xorrisoDir $dll) -PathType Leaf)) {
                $xorrisoOk = $false
                break
            }
        }
    }

    if (-not ($modulesOk -and $xorrisoOk)) {
        Write-Host "== Boot tool cache (project-local, SHA-256 verified) =="
        if (-not $modulesOk) {
            $deb = Get-VerifiedDownload -Name $GrubPackage.Name -Url $GrubPackage.Url -Sha256 $GrubPackage.Sha256
            $grubExtract = Join-Path $ToolCacheDir "grub"
            Expand-DebData -Deb $deb -DestDir $grubExtract
            $srcEfi = Join-Path $grubExtract "usr/lib/grub/x86_64-efi/monolithic/grubx64.efi"
            if (-not (Test-Path -Path $srcEfi -PathType Leaf)) {
                throw "GRUB EFI monolithic image not found after extraction: $srcEfi"
            }
            if (Test-Path -Path $grubDir) { Remove-Item -Path $grubDir -Recurse -Force }
            New-Item -ItemType Directory -Force -Path $grubModulesDir | Out-Null
            Copy-Item -Path $srcEfi -Destination $grubEfi -Force
            $modsSource = Join-Path $grubExtract "usr/lib/grub/x86_64-efi"
            foreach ($mod in $GrubModules) {
                $src = Join-Path $modsSource ($mod + ".mod")
                if (-not (Test-Path -Path $src -PathType Leaf)) {
                    throw "GRUB module missing from package: $mod.mod"
                }
                Copy-Item -Path $src -Destination (Join-Path $grubModulesDir ($mod + ".mod")) -Force
            }
            foreach ($list in $GrubLists) {
                $src = Join-Path $modsSource $list
                if (-not (Test-Path -Path $src -PathType Leaf)) {
                    throw "GRUB list file missing from package: $list"
                }
                Copy-Item -Path $src -Destination (Join-Path $grubModulesDir $list) -Force
            }
        }
        if (-not $xorrisoOk) {
            if (Test-Path -Path $xorrisoDir) { Remove-Item -Path $xorrisoDir -Recurse -Force }
            New-Item -ItemType Directory -Force -Path $xorrisoDir | Out-Null
            foreach ($pkg in $XorrisoPackages) {
                $url = $MsysBaseUrl + $pkg.Name
                $archive = Get-VerifiedDownload -Name $pkg.Name -Url $url -Sha256 $pkg.Sha256
                $extract = Join-Path $ToolCacheDir ("msys/" + $pkg.Name)
                Expand-PkgTarZst -Archive $archive -DestDir $extract
                $binDir = Join-Path $extract "usr/bin"
                if ($pkg.Name.StartsWith("xorriso-")) {
                    $srcExe = Join-Path $binDir "xorriso.exe"
                    if (-not (Test-Path -Path $srcExe -PathType Leaf)) {
                        throw "xorriso.exe not found in package: $archive"
                    }
                    Copy-Item -Path $srcExe -Destination $xorrisoExe -Force
                }
                foreach ($dll in $XorrisoDlls) {
                    $candidate = Join-Path $binDir $dll
                    if (Test-Path -Path $candidate -PathType Leaf) {
                        Copy-Item -Path $candidate -Destination (Join-Path $xorrisoDir $dll) -Force
                    }
                }
            }
        }
    }

    if (-not (Test-Path -Path $grubEfi -PathType Leaf)) {
        throw "GRUB EFI image missing after boot tool setup: $grubEfi"
    }
    if (-not (Test-Path -Path $xorrisoExe -PathType Leaf)) {
        throw "xorriso missing after boot tool setup: $xorrisoExe"
    }

    $prev = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    $global:LASTEXITCODE = 0
    try {
        $versionText = (& cmd.exe /c ('"' + $xorrisoExe + '" --version 2>&1') | Out-String)
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $prev
    }
    if ($code -ne 0) {
        throw "project-local xorriso failed to execute (exit $code): $xorrisoExe"
    }
    $versionLine = ($versionText -split "`r?`n" | Where-Object { $_.Trim() -ne "" } | Select-Object -First 1)
    if ($null -eq $versionLine) { $versionLine = "(no version output)" }
    $versionLine = $versionLine.Trim()
    return @{
        GrubEfi = $grubEfi
        GrubModulesDir = $grubModulesDir
        Xorriso = $xorrisoExe
        XorrisoVersion = $versionLine
    }
}

function Invoke-BootTools {
    $tools = Ensure-BootTools
    $grubHash = (Get-FileHash -Path $tools.GrubEfi -Algorithm SHA256).Hash
    $xorrisoHash = (Get-FileHash -Path $tools.Xorriso -Algorithm SHA256).Hash
    $grubSize = (Get-Item -Path $tools.GrubEfi).Length
    $xorrisoSize = (Get-Item -Path $tools.Xorriso).Length
    Write-Host "GRUB EFI (monolithic): $($tools.GrubEfi) ($grubSize bytes) SHA-256=$grubHash"
    Write-Host "xorriso: $($tools.Xorriso) ($xorrisoSize bytes) SHA-256=$xorrisoHash"
    Write-Host "xorriso version: $($tools.XorrisoVersion)"
    Write-Host "Boot tooling ready (project-local under build/boottools)."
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
    Invoke-Native -Exe "cargo" -Arguments @("check", "-p", "glacier-mkesp") `
        -Title "cargo check (host tool: glacier-mkesp)"
    Invoke-Native -Exe "cargo" -Arguments @("check", "-p", "glacier-kernel", "--target", "x86_64-unknown-none") `
        -Title "cargo check (kernel: x86_64-unknown-none)"
}

function Invoke-Clippy {
    Invoke-Native -Exe "cargo" -Arguments @("clippy", "-p", "glacier-boot", "-p", "glacier-doctor", "-p", "glacier-imagecheck", "-p", "glacier-bootcheck", "-p", "glacier-mkesp", "--all-targets", "--", "-D", "warnings") `
        -Title "cargo clippy (boot library + host tools)"
    Invoke-Native -Exe "cargo" -Arguments @("clippy", "-p", "glacier-kernel", "--target", "x86_64-unknown-none", "--", "-D", "warnings") `
        -Title "cargo clippy (kernel)"
}

function Invoke-Test {
    Invoke-Native -Exe "cargo" -Arguments @("test", "-p", "glacier-boot") -Title "host unit tests (glacier-boot)"
    Invoke-Native -Exe "cargo" -Arguments @("test", "-p", "glacier-doctor") -Title "host unit tests (glacier-doctor)"
    Invoke-Native -Exe "cargo" -Arguments @("test", "-p", "glacier-imagecheck") -Title "host unit tests (glacier-imagecheck)"
    Invoke-Native -Exe "cargo" -Arguments @("test", "-p", "glacier-bootcheck") -Title "host unit tests (glacier-bootcheck)"
    Invoke-Native -Exe "cargo" -Arguments @("test", "-p", "glacier-mkesp") -Title "host unit tests (glacier-mkesp)"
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
    Invoke-Native -Exe "cargo" -Arguments @("build", "-p", "glacier-mkesp", "--release") `
        -Title "cargo build (host tool: glacier-mkesp, release)"
    Invoke-Native -Exe "cargo" -Arguments @("build", "-p", "glacier-kernel", "--target", "x86_64-unknown-none", "--release") `
        -Title "cargo build (kernel ELF, release, x86_64-unknown-none)"

    $elf = Join-Path $BuildDir "cargo/x86_64-unknown-none/release/glacier-kernel"
    Assert-KernelImage -Elf $elf
    Write-Host "NOTE: build validates the static ELF/Multiboot2 image; UEFI QEMU boot validation is the separate iso/qemu step."
}

function Get-BootModeSettings {
    param([Parameter(Mandatory = $true)][string]$Mode)
    switch ($Mode) {
        "normal" {
            return @{ IsoName = "glacier.iso"; Cmdline = ""; BootcheckMode = "normal"; FaultPrefix = "" }
        }
        "fault-exception" {
            return @{ IsoName = "glacier-fault-exception.iso"; Cmdline = "glacier.selftest=exception"; BootcheckMode = "fault-exception"; FaultPrefix = "GLACIER_SELFTEST_FAULT mode=exception" }
        }
        "fault-panic" {
            return @{ IsoName = "glacier-fault-panic.iso"; Cmdline = "glacier.selftest=panic"; BootcheckMode = "fault-panic"; FaultPrefix = "GLACIER_SELFTEST_FAULT mode=panic" }
        }
        default {
            throw "unsupported BootMode '$Mode' (supported: normal, fault-exception, fault-panic)"
        }
    }
}

function Invoke-Iso {
    $modeSettings = Get-BootModeSettings -Mode $BootMode
    $tools = Ensure-BootTools
    Invoke-Build
    $elf = Join-Path $BuildDir "cargo/x86_64-unknown-none/release/glacier-kernel"
    $mkesp = Join-Path $BuildDir "cargo/release/glacier-mkesp.exe"
    if (-not (Test-Path -Path $mkesp -PathType Leaf)) {
        throw "host tool glacier-mkesp not found: $mkesp"
    }

    # Stage the FAT16 ESP tree. The Ubuntu monolithic GRUB EFI image uses
    # /EFI/ubuntu as its built-in prefix, so config and modules live there even
    # though firmware loads /EFI/BOOT/BOOTX64.EFI.
    $espRoot = Join-Path $BuildDir "iso/esp"
    if (Test-Path -Path $espRoot) {
        Remove-Item -Path $espRoot -Recurse -Force
    }
    $espBoot = Join-Path $espRoot "EFI/BOOT"
    $espUbuntu = Join-Path $espRoot "EFI/ubuntu"
    $espUbuntuModules = Join-Path $espUbuntu "x86_64-efi"
    $espKernelDir = Join-Path $espRoot "boot"
    New-Item -ItemType Directory -Force -Path $espBoot, $espUbuntuModules, $espKernelDir | Out-Null
    Copy-Item -Path $tools.GrubEfi -Destination (Join-Path $espBoot "BOOTX64.EFI") -Force
    Copy-Item -Path $tools.GrubEfi -Destination (Join-Path $espUbuntu "grubx64.efi") -Force
    $grubCfgText = [System.IO.File]::ReadAllText((Join-Path $Root "boot/grub/grub.cfg"))
    if ($modeSettings.Cmdline -ne "") {
        $grubCfgText = $grubCfgText.Replace("multiboot2 /boot/glacier-kernel.elf", ("multiboot2 /boot/glacier-kernel.elf " + $modeSettings.Cmdline))
    }
    $grubCfgEnc = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText((Join-Path $espUbuntu "grub.cfg"), $grubCfgText, $grubCfgEnc)
    foreach ($mod in $GrubModules) {
        Copy-Item -Path (Join-Path $tools.GrubModulesDir ($mod + ".mod")) `
            -Destination (Join-Path $espUbuntuModules ($mod + ".mod")) -Force
    }
    foreach ($list in $GrubLists) {
        Copy-Item -Path (Join-Path $tools.GrubModulesDir $list) `
            -Destination (Join-Path $espUbuntuModules $list) -Force
    }
    Copy-Item -Path $elf -Destination (Join-Path $espKernelDir "glacier-kernel.elf") -Force

    $efiImg = Join-Path $BuildDir "iso/efi.img"
    if (Test-Path -Path $efiImg) { Remove-Item -Path $efiImg -Force }
    Invoke-Native -Exe $mkesp -Arguments @("--source", $espRoot, "--output", $efiImg) `
        -Title "Build deterministic FAT16 ESP image (8 MiB, spc=2)"

    # The ISO root carries the same ESP tree (GRUB's FAT/ISO drivers read the
    # prefix /EFI/ubuntu and /boot/glacier-kernel.elf from the CD filesystem)
    # plus the El Torito EFI boot image.
    $isoRoot = Join-Path $BuildDir "iso/root"
    if (Test-Path -Path $isoRoot) {
        Remove-Item -Path $isoRoot -Recurse -Force
    }
    New-Item -ItemType Directory -Force -Path $isoRoot | Out-Null
    Copy-Item -Path (Join-Path $espRoot "*") -Destination $isoRoot -Recurse -Force
    Copy-Item -Path $efiImg -Destination (Join-Path $isoRoot "boot/efi.img") -Force

    $isoOut = $IsoPath
    if ($isoOut -eq "") {
        $isoOut = Join-Path $BuildDir ("iso/" + $modeSettings.IsoName)
    }
    $isoParent = Split-Path -Parent $isoOut
    if ($isoParent -ne "" -and -not (Test-Path -Path $isoParent)) {
        New-Item -ItemType Directory -Force -Path $isoParent | Out-Null
    }
    $fullIsoOut = [System.IO.Path]::GetFullPath($isoOut)
    if (Test-Path -Path $fullIsoOut) {
        Remove-Item -Path $fullIsoOut -Force
    }
    $xorrisoArgs = @(
        "-as", "mkisofs",
        "-R", "-J",
        "-V", "GLACIER",
        "--efi-boot", "boot/efi.img",
        "-o", (Convert-ToMsysPath -Path $fullIsoOut),
        (Convert-ToMsysPath -Path $isoRoot)
    )
    Write-Host ("xorriso version: " + $tools.XorrisoVersion)
    Invoke-Native -Exe $tools.Xorriso -Arguments $xorrisoArgs -Title "Build UEFI bootable ISO (El Torito EFI + FAT16 ESP)"

    if (-not (Test-Path -Path $fullIsoOut -PathType Leaf)) {
        throw "xorriso returned success but the ISO file was not created: $fullIsoOut"
    }
    $isoInfo = Get-Item -Path $fullIsoOut
    if ($isoInfo.Length -le 0) {
        throw "UEFI test ISO is empty: $fullIsoOut"
    }
    $efiHash = (Get-FileHash -Path $efiImg -Algorithm SHA256).Hash
    $grubHash = (Get-FileHash -Path $tools.GrubEfi -Algorithm SHA256).Hash
    $elfHash = (Get-FileHash -Path $elf -Algorithm SHA256).Hash
    $hash = (Get-FileHash -Path $fullIsoOut -Algorithm SHA256).Hash
    Write-Host "ESP image: $efiImg SHA-256: $efiHash"
    Write-Host "GRUB EFI SHA-256: $grubHash"
    Write-Host "Kernel ELF SHA-256: $elfHash"
    Write-Host "ISO built (UEFI + GRUB 2 EFI): $fullIsoOut ($($isoInfo.Length) bytes)"
    Write-Host "ISO SHA-256: $hash"
    Write-Host "Next: scripts/glacier.ps1 qemu -IsoPath `"$fullIsoOut`" -QemuPath <qemu-system-x86_64>"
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

    $modeSettings = Get-BootModeSettings -Mode $BootMode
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
        $iso = Join-Path $BuildDir ("iso/" + $modeSettings.IsoName)
    }
    if (-not (Test-Path -Path $iso -PathType Leaf)) {
        throw "test ISO not found: $iso. Build it with 'scripts/glacier.ps1 iso -BootMode $BootMode'; no QEMU boot was attempted."
    }
    $elf = Join-Path $BuildDir "cargo/x86_64-unknown-none/release/glacier-kernel"
    if (-not (Test-Path -Path $elf -PathType Leaf)) {
        throw "kernel ELF not found: $elf; run 'scripts/glacier.ps1 build' first"
    }

    # Resolve OVMF/edk2 UEFI firmware: explicit override, environment, then the
    # share directory of the selected QEMU installation.
    $qemuDir = Split-Path -Parent $qemu
    $ovmfCodePath = $OvmfCode
    if ($ovmfCodePath -eq "" -and $env:GLACIER_OVMF_CODE) { $ovmfCodePath = $env:GLACIER_OVMF_CODE }
    if ($ovmfCodePath -eq "") {
        $ovmfCodePath = Join-Path $qemuDir "share\edk2-x86_64-code.fd"
    }
    $ovmfVarsPath = $OvmfVars
    if ($ovmfVarsPath -eq "" -and $env:GLACIER_OVMF_VARS) { $ovmfVarsPath = $env:GLACIER_OVMF_VARS }
    if ($ovmfVarsPath -eq "") {
        $ovmfVarsPath = Join-Path $qemuDir "share\edk2-i386-vars.fd"
    }
    if (-not (Test-Path -Path $ovmfCodePath -PathType Leaf)) {
        throw "OVMF code firmware not found: $ovmfCodePath (use -OvmfCode or GLACIER_OVMF_CODE)"
    }
    if (-not (Test-Path -Path $ovmfVarsPath -PathType Leaf)) {
        throw "OVMF vars firmware not found: $ovmfVarsPath (use -OvmfVars or GLACIER_OVMF_VARS)"
    }
    $ovmfCodePath = [System.IO.Path]::GetFullPath($ovmfCodePath)
    $ovmfVarsPath = [System.IO.Path]::GetFullPath($ovmfVarsPath)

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
    $ovmfCodeHash = (Get-FileHash -Path $ovmfCodePath -Algorithm SHA256).Hash
    $ovmfVarsHash = (Get-FileHash -Path $ovmfVarsPath -Algorithm SHA256).Hash
    $ovmfVarsRun = Join-Path $runDir "ovmf-vars.fd"
    Copy-Item -Path $ovmfVarsPath -Destination $ovmfVarsRun -Force

    $qemuArgs = @(
        "-machine", $qemuProfile.Machine,
        "-cpu", $qemuProfile.Cpu,
        "-smp", $qemuProfile.Smp,
        "-m", $qemuProfile.Memory,
        "-accel", "tcg",
        "-drive", ("if=pflash,format=raw,readonly=on,file=" + $ovmfCodePath),
        "-drive", ("if=pflash,format=raw,file=" + $ovmfVarsRun),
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
    Write-Host "== QEMU UEFI boot validation ($ProfileName) =="
    Write-Host ("QEMU: " + $qemu)
    Write-Host ("QEMU version: " + $qemuVersion)
    Write-Host ("OVMF code: " + $ovmfCodePath + " SHA-256=" + $ovmfCodeHash)
    Write-Host ("OVMF vars: " + $ovmfVarsPath + " SHA-256=" + $ovmfVarsHash)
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
    $faultObserved = $false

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
                    # QEMU keeps the log open for writing; share read access.
                    $fs = [System.IO.File]::Open($serialLog, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, [System.IO.FileShare]::ReadWrite)
                    try {
                        $reader = New-Object System.IO.StreamReader -ArgumentList @($fs)
                        $text = $reader.ReadToEnd()
                    } finally {
                        $fs.Dispose()
                    }
                } catch {
                    $text = ""
                }
                if ($text -match "(?m)^\r?(GLACIER_BOOT_FAIL|GLACIER_PANIC|GLACIER_EXCEPTION|GLACIER_MEMMAP_ERROR)\b") {
                    if ($BootMode -ne "normal") {
                        $faultObserved = $true
                        $evidenceReady = $true
                    }
                    break
                }
                if ($BootMode -eq "normal") {
                    $heartbeatMatches = [regex]::Matches($text, "(?m)^\r?GLACIER_HEARTBEAT ticks=")
                    if ($heartbeatMatches.Count -ge 2) {
                        $evidenceReady = $true
                        break
                    }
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
    } elseif ($BootMode -eq "normal" -and -not $evidenceReady) {
        $classification = "KERNEL_FAILURE"
    } elseif ($BootMode -ne "normal" -and -not $faultObserved) {
        $classification = "KERNEL_FAILURE"
    }

    $bootcheckOutput = @()
    $bootcheckExit = 1
    $prev = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    $global:LASTEXITCODE = 0
    try {
        $bootcheckArgs = @("run", "--quiet", "-p", "glacier-bootcheck", "--", "--serial", $serialLog, "--mode", $modeSettings.BootcheckMode)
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
        boot_mode = $BootMode
        firmware_mode = "UEFI (OVMF/edk2) + GRUB 2 EFI"
        machine = $qemuProfile.Machine
        cpu = $qemuProfile.Cpu
        smp = $qemuProfile.Smp
        memory = $qemuProfile.Memory
        accel = "tcg"
        qemu_path = $qemu
        qemu_version = $qemuVersion
        ovmf_code_path = $ovmfCodePath
        ovmf_code_sha256 = $ovmfCodeHash
        ovmf_vars_source_path = $ovmfVarsPath
        ovmf_vars_source_sha256 = $ovmfVarsHash
        ovmf_vars_run_copy = $ovmfVarsRun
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
    if ($BootMode -eq "normal") {
        Write-Host "QEMU UEFI BOOT VALIDATION: PASSED (serial/debugcon markers and periodic heartbeat observed)"
    } else {
        Write-Host ("QEMU UEFI FAULT VALIDATION: PASSED (expected fault path observed: " + $BootMode + ")")
    }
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
        $done = "VERIFY: PASSED (host-side Fusion 1.0.0; UEFI QEMU boot validation is a separate iso/qemu step)"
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
        "boottools" { Invoke-BootTools }
        "toolcache" { Invoke-BootTools }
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
