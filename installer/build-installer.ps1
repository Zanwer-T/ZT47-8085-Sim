# SPDX-License-Identifier: GPL-2.0-or-later
# 100% Pure-Rust Reproducible Windows x64 Installer Builder for ZT47-8085-Sim
# Zero C/GTK3 DLLs, Zero .NET/WPF csc.exe, Zero WebView2.

param(
    [string]$OutputExe = ''
)

$ErrorActionPreference = 'Stop'
$RepoRoot = Split-Path -Parent $PSScriptRoot

if ([string]::IsNullOrWhiteSpace($OutputExe)) {
    $OutputExe = Join-Path $RepoRoot 'dist\ZT47-8085-Sim-Installer.exe'
}
$OutputExe = [System.IO.Path]::GetFullPath($OutputExe)
$OutputDir = Split-Path -Parent $OutputExe

# Configure local MinGW-w64 GNU Rust toolchain automatically if Scoop GCC is present and MSVC link.exe is absent
$ScoopGccDir = Join-Path $env:USERPROFILE 'scoop\apps\gcc\current\bin'
if (Test-Path -LiteralPath (Join-Path $ScoopGccDir 'gcc.exe')) {
    $env:PATH = "$ScoopGccDir;$env:USERPROFILE\.cargo\bin;$env:PATH"
    $Toolchains = & rustup toolchain list 2>$null
    if ($Toolchains -match 'stable-x86_64-pc-windows-gnu' -and -not $env:ZT47_FORCE_MSVC) {
        $env:RUSTUP_TOOLCHAIN = 'stable-x86_64-pc-windows-gnu'
        $GccSlash = ($ScoopGccDir -replace '\\', '/') + '/gcc.exe'
        $env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = $GccSlash
        $LibGccDir = Get-ChildItem (Join-Path $env:USERPROFILE 'scoop\apps\gcc\current\lib\gcc\x86_64-w64-mingw32') -Directory -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($LibGccDir -and (Test-Path (Join-Path $LibGccDir.FullName 'libgcc.a'))) {
            $ShimDir = Join-Path $RepoRoot 'target\mingw-shim'
            New-Item -ItemType Directory -Force -Path $ShimDir | Out-Null
            $EhLib = Join-Path $ShimDir 'libgcc_eh.a'
            if (-not (Test-Path -LiteralPath $EhLib)) {
                Copy-Item -Force -LiteralPath (Join-Path $LibGccDir.FullName 'libgcc.a') -Destination $EhLib
            }
            $env:LIBRARY_PATH = $ShimDir
            $env:RUSTFLAGS = "-L native=$ShimDir"
        }
    }
}

Push-Location $RepoRoot
try {
    Write-Host '==> 1. Building pure-Rust release binaries (ZT47-Simulator.exe & Uninstall-ZT47.exe)...'
    Remove-Item Env:\ZT47_PAYLOAD_TGZ -ErrorAction SilentlyContinue
    & cargo build --release -p zt47-app --bin ZT47-Simulator
    if ($LASTEXITCODE -ne 0) { throw "cargo build ZT47-Simulator failed ($LASTEXITCODE)" }

    & cargo build --release -p zt47-installer --bin Uninstall-ZT47
    if ($LASTEXITCODE -ne 0) { throw "cargo build Uninstall-ZT47 failed ($LASTEXITCODE)" }

    $SimExe    = Join-Path $RepoRoot 'target\release\ZT47-Simulator.exe'
    $UninstExe = Join-Path $RepoRoot 'target\release\Uninstall-ZT47.exe'
    foreach ($req in @($SimExe, $UninstExe)) {
        if (-not (Test-Path -LiteralPath $req)) {
            throw "Expected release binary missing: $req"
        }
    }

    $WorkDir  = Join-Path $RepoRoot 'target\installer-stage'
    $StageDir = Join-Path $WorkDir  'payload-root'
    if (Test-Path -LiteralPath $WorkDir) {
        Remove-Item -LiteralPath $WorkDir -Recurse -Force
    }
    New-Item -ItemType Directory -Force -Path (Join-Path $StageDir 'bin') | Out-Null
    New-Item -ItemType Directory -Force -Path (Join-Path $StageDir 'share\doc\gnusim8085\help') | Out-Null
    New-Item -ItemType Directory -Force -Path (Join-Path $StageDir 'share\doc\gnusim8085\examples') | Out-Null
    New-Item -ItemType Directory -Force -Path (Join-Path $StageDir 'share\doc\gnusim8085\pixmaps') | Out-Null
    New-Item -ItemType Directory -Force -Path (Join-Path $StageDir 'share\icons') | Out-Null
    New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null

    Write-Host '==> 2. Staging pure-Rust application payload (0 GTK DLLs)...'
    Copy-Item -Force -LiteralPath $SimExe    -Destination (Join-Path $StageDir 'bin\ZT47-Simulator.exe')
    Copy-Item -Force -LiteralPath $UninstExe -Destination (Join-Path $StageDir 'Uninstall-ZT47.exe')
    Copy-Item -Force -LiteralPath (Join-Path $RepoRoot 'COPYING') -Destination (Join-Path $StageDir 'COPYING')
    Copy-Item -Force -LiteralPath (Join-Path $RepoRoot 'doc\help\userguide.htm') -Destination (Join-Path $StageDir 'share\doc\gnusim8085\help\userguide.htm')
    Copy-Item -Force -Path (Join-Path $RepoRoot 'doc\examples\*.asm') -Destination (Join-Path $StageDir 'share\doc\gnusim8085\examples')
    Copy-Item -Force -LiteralPath (Join-Path $RepoRoot 'pixmaps\gnusim8085.svg') -Destination (Join-Path $StageDir 'share\doc\gnusim8085\pixmaps\gnusim8085.svg')
    Copy-Item -Force -LiteralPath (Join-Path $RepoRoot 'pixmaps\gnusim8085.png') -Destination (Join-Path $StageDir 'share\doc\gnusim8085\pixmaps\gnusim8085.png')
    Copy-Item -Force -LiteralPath (Join-Path $RepoRoot 'pixmaps\gnusim8085.ico') -Destination (Join-Path $StageDir 'share\icons\zt47-logo.ico')

    $PayloadTgz = Join-Path $WorkDir 'payload.tar.gz'
    Write-Host '==> 3. Compressing payload.tar.gz archive...'
    & tar.exe -czf $PayloadTgz -C $StageDir .
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $PayloadTgz)) {
        throw "tar.exe compression failed ($LASTEXITCODE)"
    }

    Write-Host '==> 4. Compiling pure-Rust graphical Setup Wizard (ZT47-8085-Sim-Installer.exe)...'
    $env:ZT47_PAYLOAD_TGZ = $PayloadTgz
    & cargo build --release -p zt47-installer --bin ZT47-8085-Sim-Installer
    if ($LASTEXITCODE -ne 0) { throw "cargo build ZT47-8085-Sim-Installer failed ($LASTEXITCODE)" }

    $BuiltInstaller = Join-Path $RepoRoot 'target\release\ZT47-8085-Sim-Installer.exe'
    Copy-Item -Force -LiteralPath $BuiltInstaller -Destination $OutputExe
    Remove-Item Env:\ZT47_PAYLOAD_TGZ -ErrorAction SilentlyContinue

    $Ie4u = Join-Path $env:SystemRoot 'System32\ie4uinit.exe'
    if (Test-Path -LiteralPath $Ie4u) {
        Start-Process -FilePath $Ie4u -ArgumentList '-ClearIconCache' -WindowStyle Hidden -Wait -ErrorAction SilentlyContinue
    }

    $SimInfo = Get-Item -LiteralPath $SimExe
    $OutInfo = Get-Item -LiteralPath $OutputExe
    $Sha256  = (Get-FileHash -LiteralPath $OutputExe -Algorithm SHA256).Hash

    Write-Host ''
    Write-Host '==> Pure-Rust Windows Build Succeeded!'
    Write-Host ("    ZT47-Simulator.exe : {0:N2} MB ({1:N0} bytes)" -f ($SimInfo.Length / 1MB), $SimInfo.Length)
    Write-Host ("    Installer .exe     : {0}" -f $OutInfo.FullName)
    Write-Host ("    Installer Size     : {0:N2} MB ({1:N0} bytes)" -f ($OutInfo.Length / 1MB), $OutInfo.Length)
    Write-Host ("    SHA-256            : {0}" -f $Sha256)
} finally {
    Remove-Item Env:\ZT47_PAYLOAD_TGZ -ErrorAction SilentlyContinue
    Pop-Location
}
