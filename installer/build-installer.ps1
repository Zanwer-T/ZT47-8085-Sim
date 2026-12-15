# SPDX-License-Identifier: GPL-2.0-or-later
# Reproducible Windows x64 Dark-Emerald DWM Acrylic Glass Installer Builder for ZT47-8085-Sim
# Compiles the 100% Pure-Rust ZT47-Simulator.exe (0 GTK DLLs!) and packages it into the exact
# M4++-style Windows 11 DWM Desktop Acrylic Setup Wizard & Uninstaller (makecab LZX:21 + WPF).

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

$IconIco  = Join-Path $RepoRoot    'pixmaps\gnusim8085.ico'
$IconPng  = Join-Path $RepoRoot    'pixmaps\gnusim8085.png'
$IconSvg  = Join-Path $RepoRoot    'pixmaps\gnusim8085.svg'
$Copying  = Join-Path $RepoRoot    'COPYING'
$SetupCs  = Join-Path $PSScriptRoot 'Setup.cs'
$UninstCs = Join-Path $PSScriptRoot 'Uninstaller.cs'
$CscExe   = 'C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe'
$MakeCab  = 'C:\Windows\System32\makecab.exe'

foreach ($req in @($IconIco, $IconPng, $IconSvg, $Copying, $SetupCs, $UninstCs, $CscExe, $MakeCab)) {
    if (-not (Test-Path -LiteralPath $req)) {
        throw "Required build input or tool not found: $req"
    }
}

Push-Location $RepoRoot
$WorkDir = Join-Path $RepoRoot 'target\installer-work'
try {
    Write-Host '==> 1. Building 100% Pure-Rust ZT47-Simulator.exe (Zero GTK/C DLLs)...'
    & cargo build --release -p zt47-app --bin ZT47-Simulator
    if ($LASTEXITCODE -ne 0) { throw "cargo build ZT47-Simulator failed ($LASTEXITCODE)" }

    $SimExe = Join-Path $RepoRoot 'target\release\ZT47-Simulator.exe'
    if (-not (Test-Path -LiteralPath $SimExe)) {
        throw "Expected release binary missing: $SimExe"
    }

    if (Test-Path -LiteralPath $WorkDir) {
        Remove-Item -LiteralPath $WorkDir -Recurse -Force
    }
    $StageDir = Join-Path $WorkDir 'bundle'
    New-Item -ItemType Directory -Force -Path (Join-Path $StageDir 'bin') | Out-Null
    New-Item -ItemType Directory -Force -Path (Join-Path $StageDir 'share\doc\gnusim8085\help') | Out-Null
    New-Item -ItemType Directory -Force -Path (Join-Path $StageDir 'share\doc\gnusim8085\examples') | Out-Null
    New-Item -ItemType Directory -Force -Path (Join-Path $StageDir 'share\doc\gnusim8085\pixmaps') | Out-Null
    New-Item -ItemType Directory -Force -Path (Join-Path $StageDir 'share\icons') | Out-Null
    New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null

    Write-Host '==> 2. Staging pure-Rust application bundle & documentation...'
    Copy-Item -Force -LiteralPath $SimExe  -Destination (Join-Path $StageDir 'bin\ZT47-Simulator.exe')
    Copy-Item -Force -LiteralPath $Copying -Destination (Join-Path $StageDir 'COPYING')
    Copy-Item -Force -LiteralPath (Join-Path $RepoRoot 'doc\help\userguide.htm') -Destination (Join-Path $StageDir 'share\doc\gnusim8085\help\userguide.htm')
    Copy-Item -Force -Path (Join-Path $RepoRoot 'doc\examples\*.asm') -Destination (Join-Path $StageDir 'share\doc\gnusim8085\examples')
    Copy-Item -Force -LiteralPath $IconSvg -Destination (Join-Path $StageDir 'share\doc\gnusim8085\pixmaps\gnusim8085.svg')
    Copy-Item -Force -LiteralPath $IconPng -Destination (Join-Path $StageDir 'share\doc\gnusim8085\pixmaps\gnusim8085.png')
    Copy-Item -Force -LiteralPath $IconIco -Destination (Join-Path $StageDir 'share\icons\zt47-logo.ico')

    $Files = @(Get-ChildItem -LiteralPath $StageDir -Recurse -File)
    $TotalBytes = ($Files | Measure-Object -Property Length -Sum).Sum
    Write-Host ("==> 3. Compressing {0} files ({1:N2} MB) into solid LZX:21 cabinet..." -f $Files.Count, ($TotalBytes / 1MB))

    $DdfPath = Join-Path $WorkDir 'payload.ddf'
    $CabPath = Join-Path $WorkDir 'payload.cab'
    $DdfLines = New-Object System.Collections.Generic.List[string]
    $DdfLines.Add('.OPTION EXPLICIT')
    $DdfLines.Add('.Set CabinetNameTemplate=payload.cab')
    $DdfLines.Add(".Set DiskDirectoryTemplate=$WorkDir")
    $DdfLines.Add('.Set InfFileName=NUL')
    $DdfLines.Add('.Set RptFileName=NUL')
    $DdfLines.Add('.Set MaxDiskSize=0')
    $DdfLines.Add('.Set CabinetFileCountThreshold=0')
    $DdfLines.Add('.Set FolderFileCountThreshold=0')
    $DdfLines.Add('.Set FolderSizeThreshold=0')
    $DdfLines.Add('.Set UniqueFiles=OFF')
    $DdfLines.Add('.Set Cabinet=ON')
    $DdfLines.Add('.Set Compress=ON')
    $DdfLines.Add('.Set CompressionType=LZX')
    $DdfLines.Add('.Set CompressionMemory=21')

    $Grouped = $Files | Group-Object DirectoryName
    foreach ($grp in $Grouped) {
        $relDir = if ($grp.Name.Length -gt $StageDir.Length) { $grp.Name.Substring($StageDir.Length + 1) } else { '' }
        $DdfLines.Add(".Set DestinationDir=`"$relDir`"")
        foreach ($f in $grp.Group) {
            $DdfLines.Add("`"$($f.FullName)`" `"$($f.Name)`"")
        }
    }
    [System.IO.File]::WriteAllLines($DdfPath, $DdfLines, [System.Text.Encoding]::Default)

    & $MakeCab /V1 /F $DdfPath | Out-Null
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $CabPath)) {
        throw "makecab.exe failed with exit code $LASTEXITCODE"
    }
    Write-Host ("    Cabinet created: {0:N2} MB" -f ((Get-Item -LiteralPath $CabPath).Length / 1MB))

    $WpfDir = 'C:\Windows\Microsoft.NET\Framework64\v4.0.30319\WPF'
    $WpfRefs = @(
        '/r:System.dll',
        '/r:System.Core.dll',
        '/r:System.Xaml.dll',
        '/r:System.Windows.Forms.dll',
        "/r:$WpfDir\WindowsBase.dll",
        "/r:$WpfDir\PresentationCore.dll",
        "/r:$WpfDir\PresentationFramework.dll"
    )

    Write-Host '==> 4. Compiling Dark-Emerald DWM Acrylic Uninstall-ZT47.exe (x64)...'
    $UninstExe = Join-Path $WorkDir 'Uninstall-ZT47.exe'
    & $CscExe /nologo /target:winexe /platform:x64 /optimize+ `
        "/win32icon:$IconIco" `
        "/resource:$IconPng,ZT47.Logo.png" `
        "/resource:$IconIco,ZT47.AppIcon.ico" `
        @WpfRefs `
        "/out:$UninstExe" $UninstCs
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $UninstExe)) {
        throw "Failed to compile Uninstall-ZT47.exe (exit code $LASTEXITCODE)"
    }

    $ExactTotalBytes = [int64]$TotalBytes + (Get-Item -LiteralPath $UninstExe).Length
    $ExactTotalFiles = $Files.Count + 1
    $MetaPath = Join-Path $WorkDir 'payload-meta.txt'
    [System.IO.File]::WriteAllText($MetaPath, "$ExactTotalFiles|$ExactTotalBytes", [System.Text.Encoding]::UTF8)

    Write-Host '==> 5. Compiling single-file Dark-Emerald DWM Acrylic ZT47-8085-Sim-Installer.exe (x64)...'
    & $CscExe /nologo /target:winexe /platform:x64 /optimize+ `
        "/win32icon:$IconIco" `
        "/resource:$CabPath,ZT47.Payload.cab" `
        "/resource:$MetaPath,ZT47.PayloadMeta.txt" `
        "/resource:$UninstExe,ZT47.Uninstall.exe" `
        "/resource:$Copying,ZT47.COPYING" `
        "/resource:$IconPng,ZT47.Logo.png" `
        "/resource:$IconIco,ZT47.AppIcon.ico" `
        @WpfRefs `
        "/out:$OutputExe" $SetupCs
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $OutputExe)) {
        throw "Failed to compile ZT47-8085-Sim-Installer.exe (exit code $LASTEXITCODE)"
    }

    $Ie4u = Join-Path $env:SystemRoot 'System32\ie4uinit.exe'
    if (Test-Path -LiteralPath $Ie4u) {
        Start-Process -FilePath $Ie4u -ArgumentList '-ClearIconCache' -WindowStyle Hidden -Wait -ErrorAction SilentlyContinue
    }

    $SimInfo = Get-Item -LiteralPath $SimExe
    $OutInfo = Get-Item -LiteralPath $OutputExe
    $Sha256  = (Get-FileHash -LiteralPath $OutputExe -Algorithm SHA256).Hash

    Write-Host ''
    Write-Host '==> Build Succeeded!'
    Write-Host ("    ZT47-Simulator.exe : {0:N2} MB ({1:N0} bytes)" -f ($SimInfo.Length / 1MB), $SimInfo.Length)
    Write-Host ("    Installer .exe     : {0}" -f $OutInfo.FullName)
    Write-Host ("    Installer Size     : {0:N2} MB ({1:N0} bytes)" -f ($OutInfo.Length / 1MB), $OutInfo.Length)
    Write-Host ("    Version            : {0}" -f $OutInfo.VersionInfo.FileVersion)
    Write-Host ("    SHA-256            : {0}" -f $Sha256)
} finally {
    if (Test-Path -LiteralPath $WorkDir) {
        Remove-Item -LiteralPath $WorkDir -Recurse -Force -ErrorAction SilentlyContinue
    }
    Pop-Location
}
