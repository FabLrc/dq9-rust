# Checks the environment a contributor or an agent needs before the verification loop.
# Read-only: it changes nothing and installs nothing.
#
# Required checks (a failure exits 1):
#   rustc/cargo            installed, and the version matches rust-toolchain.toml
#   wasm target            wasm32-unknown-unknown installed through rustup
#   components             rustfmt and clippy installed
#   build tools            cc; on Linux pkg-config and the ALSA headers (cpal/alsa-sys)
#   ROM                    found with DQ9_ROM / rom/*.nds / ./*.nds and the game code is YDQP
#                          (without -RequireRom a missing ROM is reported, not a failure)
# Optional checks (informational, never fail):
#   MinGW-w64 on the Windows GNU host, Ghidra, JDK, melonDS, Node (the Web driver).
#
# Usage:
#   powershell -ExecutionPolicy Bypass -File scripts/doctor.ps1
#   pwsh ./scripts/doctor.ps1
#   powershell -ExecutionPolicy Bypass -File scripts/doctor.ps1 -RequireRom
param(
    [switch] $RequireRom
)
$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $PSScriptRoot
$onWindows = [System.Environment]::OSVersion.Platform -eq [System.PlatformID]::Win32NT
$onMac = $false
if (-not $onWindows) {
    $uname = Get-Command 'uname' -ErrorAction SilentlyContinue
    if ($uname) { $onMac = ((& $uname.Source -s 2>$null) -eq 'Darwin') }
}
$script:Required = 0
$script:RequiredFailed = 0
$script:Optional = 0
$script:Warnings = 0

function Write-Check([string] $Kind, [string] $Name, [string] $Detail) {
    switch ($Kind) {
        'ok' { Write-Output ("  ok    {0,-22} {1}" -f $Name, $Detail) }
        'fail' { Write-Output ("  FAIL  {0,-22} {1}" -f $Name, $Detail) }
        'warn' { Write-Output ("  warn  {0,-22} {1}" -f $Name, $Detail) }
        default { Write-Output ("  info  {0,-22} {1}" -f $Name, $Detail) }
    }
}

function Add-Required([bool] $Ok, [string] $Name, [string] $Detail) {
    $script:Required++
    if ($Ok) { Write-Check 'ok' $Name $Detail } else { $script:RequiredFailed++; Write-Check 'fail' $Name $Detail }
}

function Add-Optional([bool] $Ok, [string] $Name, [string] $Detail, [string] $Missing) {
    $script:Optional++
    if ($Ok) { Write-Check 'ok' $Name $Detail }
    else { $script:Warnings++; Write-Check 'warn' $Name $Missing }
}

function Read-FileBytes([string] $Path, [int] $Count) {
    $stream = [System.IO.File]::OpenRead($Path)
    try {
        $buffer = New-Object byte[] $Count
        $read = $stream.Read($buffer, 0, $Count)
        if ($read -lt $Count) { throw "the file is shorter than $Count bytes" }
        return $buffer
    } finally {
        $stream.Dispose()
    }
}

function Get-CommandOutput([string] $Command, [string[]] $Arguments) {
    $exe = Get-Command $Command -ErrorAction SilentlyContinue
    if (-not $exe) { return $null }
    try {
        return (& $exe.Source @Arguments 2>$null | Out-String).Trim()
    } catch {
        return $null
    }
}

Write-Output 'DQ9 Rust environment'
Write-Output ("  host                  {0} {1}; {2}" -f [System.Environment]::OSVersion.Platform, [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture, "PowerShell $($PSVersionTable.PSVersion)")

# --- toolchain ---------------------------------------------------------------
$channel = 'unknown'
$toolchainFile = Join-Path $Root 'rust-toolchain.toml'
if (Test-Path -LiteralPath $toolchainFile) {
    $match = [regex]::Match((Get-Content -LiteralPath $toolchainFile -Raw), 'channel\s*=\s*"([^"]+)"')
    if ($match.Success) { $channel = $match.Groups[1].Value }
}
$rustcVersion = Get-CommandOutput 'rustc' @('--version')
if ($rustcVersion -and $rustcVersion -match '^rustc (\S+)') {
    $version = $Matches[1]
    $matchesPinned = ($channel -eq 'unknown') -or $version.StartsWith("$channel.") -or ($version -eq $channel)
    Add-Required $matchesPinned 'rustc' ("{0} (rust-toolchain.toml: {1})" -f $version, $channel)
} else {
    Add-Required $false 'rustc' 'not found: install Rust with https://rustup.rs'
}
$cargoVersion = Get-CommandOutput 'cargo' @('--version')
Add-Required ([bool] $cargoVersion) 'cargo' ($(if ($cargoVersion) { $cargoVersion } else { 'not found: install Rust with https://rustup.rs' }))

$rustup = Get-Command 'rustup' -ErrorAction SilentlyContinue
if ($rustup) {
    $lines = @((Get-CommandOutput 'rustup' @('target', 'list', '--installed')) -split "\r?\n" | ForEach-Object { $_.Trim() })
    $hasWasm = $lines -contains 'wasm32-unknown-unknown'
    Add-Required $hasWasm 'wasm target' `
        ($(if ($hasWasm) { 'wasm32-unknown-unknown installed' } else { 'missing: rustup target add wasm32-unknown-unknown' }))
    $lines = @((Get-CommandOutput 'rustup' @('component', 'list', '--installed')) -split "\r?\n" | ForEach-Object { $_.Trim() })
    $hasFmt = @($lines | Where-Object { $_ -eq 'rustfmt' -or $_ -like 'rustfmt-*' }).Count -gt 0
    $hasClippy = @($lines | Where-Object { $_ -eq 'clippy' -or $_ -like 'clippy-*' }).Count -gt 0
    Add-Required ($hasFmt -and $hasClippy) 'components' `
        ("rustfmt {0}, clippy {1}" -f $(if ($hasFmt) { 'ok' } else { 'missing' }), $(if ($hasClippy) { 'ok' } else { 'missing' }))
} else {
    Write-Check 'warn' 'rustup' 'not found; the toolchain and wasm target checks are skipped'
    $script:Warnings++
}

# --- ROM ---------------------------------------------------------------------
$rom = $null
$romCandidates = @()
$romEnvMissing = $false
if ($env:DQ9_ROM) {
    if (Test-Path -LiteralPath $env:DQ9_ROM -PathType Leaf) { $rom = (Resolve-Path -LiteralPath $env:DQ9_ROM).Path }
    else { $romEnvMissing = $true }
} else {
    $romDir = Join-Path $Root 'rom'
    if (Test-Path -LiteralPath $romDir) { $romCandidates += @(Get-ChildItem -LiteralPath $romDir -Filter '*.nds' -File -ErrorAction SilentlyContinue) }
    $romCandidates += @(Get-ChildItem -LiteralPath $Root -Filter '*.nds' -File -ErrorAction SilentlyContinue)
    if ($romCandidates.Count -eq 1) { $rom = $romCandidates[0].FullName }
}
if ($romCandidates.Count -gt 1) {
    Add-Required $false 'ROM' ("several ROMs found, select one with DQ9_ROM: {0}" -f (($romCandidates | ForEach-Object { $_.FullName }) -join ', '))
} elseif ($rom) {
    $header = Read-FileBytes $rom 16
    $gameCode = [System.Text.Encoding]::ASCII.GetString($header, 12, 4)
    $ok = $gameCode -eq 'YDQP'
    if ($ok) { Add-Required $true 'ROM' ("{0} (game code {1})" -f $rom, $gameCode) }
    else {
        $detail = "{0}: game code '{1}', expected 'YDQP' (European release)" -f $rom, $gameCode
        if ($RequireRom) { Add-Required $false 'ROM' $detail } else { Add-Optional $false 'ROM' $detail $detail }
    }
} elseif ($romEnvMissing) {
    # Same distinction as verify.ps1: a set but wrong DQ9_ROM is a mistake, not "no ROM".
    $detail = "DQ9_ROM points to a missing file: {0}" -f $env:DQ9_ROM
    if ($RequireRom) { Add-Required $false 'ROM' $detail } else { Add-Optional $false 'ROM' $detail $detail }
} elseif ($RequireRom) {
    Add-Required $false 'ROM' 'not found: put the European ROM in rom/, or set DQ9_ROM'
} else {
    Add-Optional $false 'ROM' '' 'not found (optional): put the European ROM in rom/, or set DQ9_ROM'
}

# --- platform extras ---------------------------------------------------------
$hostInfo = Get-CommandOutput 'rustc' @('-vV')
if ($hostInfo -and $hostInfo -match 'host: (\S+)') {
    $hostTriple = $Matches[1]
    if ($hostTriple -match 'windows-gnu') {
        $gcc = Get-Command 'gcc' -ErrorAction SilentlyContinue
        if ($gcc) { Write-Check 'ok' 'MinGW-w64' (((Get-CommandOutput 'gcc' @('--version')) -split "\r?\n" | Select-Object -First 1).Trim()) }
        else { $script:Warnings++; Write-Check 'warn' 'MinGW-w64' 'gcc not found in PATH: install WinLibs (see README Setup)' }
    }
}
if (-not $onWindows) {
    $cc = Get-Command 'cc' -ErrorAction SilentlyContinue
    Add-Required ([bool] $cc) 'cc' `
        ($(if ($cc) { 'C compiler and linker found' } else { 'not found: sudo apt-get install -y build-essential (or the Xcode command line tools)' }))
}
if (-not $onWindows -and -not $onMac) {
    $pkgConfig = Get-Command 'pkg-config' -ErrorAction SilentlyContinue
    Add-Required ([bool] $pkgConfig) 'pkg-config' `
        ($(if ($pkgConfig) { 'found' } else { 'not found: sudo apt-get install -y pkg-config' }))
    # cpal's alsa-sys needs alsa.pc at build time (CI installs libasound2-dev too).
    $hasAlsa = $false
    if ($pkgConfig) {
        & $pkgConfig.Source --exists alsa 2>$null
        $hasAlsa = ($LASTEXITCODE -eq 0)
    }
    Add-Required $hasAlsa 'ALSA headers' `
        ($(if ($hasAlsa) { 'pkg-config finds alsa' } else { 'missing: sudo apt-get install -y libasound2-dev (needed by cpal)' }))
}

# --- optional reverse-engineering and Web tools ------------------------------
$ghidra = if ($env:GHIDRA_INSTALL_DIR) { $env:GHIDRA_INSTALL_DIR } else { Join-Path $Root 'tools/ghidra' }
$ghidraProps = Join-Path $ghidra 'Ghidra/application.properties'
if (Test-Path -LiteralPath $ghidraProps) {
    $version = ([regex]::Match((Get-Content -LiteralPath $ghidraProps -Raw), 'application\.version=(\S+)')).Groups[1].Value
    Write-Check 'ok' 'Ghidra' ("{0} ({1})" -f $version, $ghidra)
} else {
    $script:Warnings++; Write-Check 'warn' 'Ghidra' 'not found (optional: scripts/setup-re-tools.ps1 on Windows)'
}
$jdk = if ($env:JAVA_HOME) { $env:JAVA_HOME } else { Join-Path $Root 'tools/jdk' }
$java = Join-Path $jdk $(if ($onWindows) { 'bin/java.exe' } else { 'bin/java' })
if (Test-Path -LiteralPath $java) { Write-Check 'ok' 'JDK' $jdk }
else { $script:Warnings++; Write-Check 'warn' 'JDK' 'not found (optional; Ghidra needs a JDK 25)' }
$melon = Join-Path $Root 'tools/melonds'
if (Test-Path -LiteralPath $melon) { Write-Check 'ok' 'melonDS' $melon }
else { $script:Warnings++; Write-Check 'warn' 'melonDS' 'not found (optional: original-state oracle)' }
$node = Get-CommandOutput 'node' @('--version')
if ($node) { Write-Check 'ok' 'Node' $node }
else { $script:Warnings++; Write-Check 'warn' 'Node' 'not found (optional: the Web driver uses Node and Playwright)' }

# --- summary -----------------------------------------------------------------
Write-Output ''
if ($script:RequiredFailed -gt 0) {
    Write-Output ("{0} of {1} required checks failed; fix them before running scripts/verify.ps1" -f $script:RequiredFailed, $script:Required)
    exit 1
}
Write-Output ("required checks passed ({0}); {1} optional warning(s)" -f $script:Required, $script:Warnings)
Write-Output 'next: scripts/verify.ps1 -Fast, then scripts/verify.ps1 or -RequireRom'
exit 0
