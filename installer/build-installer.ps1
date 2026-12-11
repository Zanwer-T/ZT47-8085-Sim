# SPDX-License-Identifier: GPL-2.0-or-later
# Reproducible Windows x64 Installer Builder for ZT47-8085-Sim
# Uses only built-in Windows tools (makecab.exe + .NET Framework 64-bit csc.exe).

param(
    [string]$BundleDir = '',
    [string]$OutputExe = ''
)

$ErrorActionPreference = 'Stop'
$RepoRoot = Split-Path -Parent $PSScriptRoot

if ([string]::IsNullOrWhiteSpace($BundleDir)) {
    $BundleDir = Join-Path $RepoRoot 'build\zt47-windows'
}
if ([string]::IsNullOrWhiteSpace($OutputExe)) {
    $OutputExe = Join-Path $RepoRoot 'dist\ZT47-8085-Sim-Installer.exe'
}

$BundleDir = [System.IO.Path]::GetFullPath($BundleDir)
$OutputExe = [System.IO.Path]::GetFullPath($OutputExe)
$OutputDir = Split-Path -Parent $OutputExe

$AppExe   = Join-Path $BundleDir 'bin\ZT47-8085-Sim.exe'
$IconIco  = Join-Path $RepoRoot  'pixmaps\gnusim8085.ico'
$IconPng  = Join-Path $RepoRoot  'pixmaps\gnusim8085.png'
$IconSvg  = Join-Path $RepoRoot  'pixmaps\gnusim8085.svg'
$Copying  = Join-Path $RepoRoot  'COPYING'
$SetupCs  = Join-Path $PSScriptRoot 'Setup.cs'
$UninstCs = Join-Path $PSScriptRoot 'Uninstaller.cs'
$CscExe   = 'C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe'
$MakeCab  = 'C:\Windows\System32\makecab.exe'

foreach ($req in @($AppExe, $IconIco, $IconPng, $Copying, $SetupCs, $UninstCs, $CscExe, $MakeCab)) {
    if (-not (Test-Path -LiteralPath $req)) {
        throw "Required build input or tool not found: $req"
    }
}

Write-Host '==> Syncing icons and offline HTML User Guide into bundle...'
Copy-Item -LiteralPath $IconSvg -Destination (Join-Path $BundleDir 'share\icons\hicolor\scalable\apps\gnusim8085.svg') -Force
Copy-Item -LiteralPath $IconIco -Destination (Join-Path $BundleDir 'share\icons\hicolor\scalable\apps\gnusim8085.ico') -Force
Copy-Item -LiteralPath $IconPng -Destination (Join-Path $BundleDir 'share\icons\hicolor\scalable\apps\gnusim8085.png') -Force
Copy-Item -LiteralPath $IconIco -Destination (Join-Path $BundleDir 'share\pixmaps\gnusim8085\gnusim8085.ico') -Force

$GuideScript = Join-Path $PSScriptRoot 'build-userguide.ps1'
if (Test-Path -LiteralPath $GuideScript) {
    & $GuideScript -RepoRoot $RepoRoot -HelpDest (Join-Path $BundleDir 'share\doc\gnusim8085\help')
}

$WorkDir = Join-Path $RepoRoot 'build\installer-work'
if (Test-Path -LiteralPath $WorkDir) {
    Remove-Item -LiteralPath $WorkDir -Recurse -Force
}
New-Item -ItemType Directory -Force -Path $WorkDir | Out-Null
New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null
$LegacySetup = Join-Path $OutputDir 'ZT47-8085-Sim-Setup.exe'
if ((Test-Path -LiteralPath $LegacySetup) -and ($LegacySetup -ne $OutputExe)) {
    Remove-Item -LiteralPath $LegacySetup -Force -ErrorAction SilentlyContinue
}

try {
    $Files = @(Get-ChildItem -LiteralPath $BundleDir -Recurse -File | Where-Object { $_.Name -notlike '*.dll.a' })
    $TotalBytes = ($Files | Measure-Object -Property Length -Sum).Sum
    Write-Host ("==> Compressing {0} files ({1:N2} MB) into solid LZX:21 cabinet..." -f $Files.Count, ($TotalBytes / 1MB))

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
        $relDir = if ($grp.Name.Length -gt $BundleDir.Length) { $grp.Name.Substring($BundleDir.Length + 1) } else { '' }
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

    Write-Host '==> Compiling Glassy WPF Uninstall.exe (x64)...'
    $UninstExe = Join-Path $WorkDir 'Uninstall.exe'
    & $CscExe /nologo /target:winexe /platform:x64 /optimize+ `
        "/win32icon:$IconIco" `
        "/resource:$IconPng,ZT47.Logo.png" `
        "/resource:$IconIco,ZT47.AppIcon.ico" `
        @WpfRefs `
        "/out:$UninstExe" $UninstCs
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $UninstExe)) {
        throw "Failed to compile Uninstall.exe (exit code $LASTEXITCODE)"
    }

    $ExactTotalBytes = [int64]$TotalBytes + (Get-Item -LiteralPath $UninstExe).Length
    $ExactTotalFiles = $Files.Count + 1
    $MetaPath = Join-Path $WorkDir 'payload-meta.txt'
    [System.IO.File]::WriteAllText($MetaPath, "$ExactTotalFiles|$ExactTotalBytes", [System.Text.Encoding]::UTF8)

    Write-Host '==> Compiling single-file Glassy WPF ZT47-8085-Sim-Installer.exe (x64)...'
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
        throw "Failed to compile Setup executable (exit code $LASTEXITCODE)"
    }

    $Ie4u = Join-Path $env:SystemRoot 'System32\ie4uinit.exe'
    if (Test-Path -LiteralPath $Ie4u) {
        Start-Process -FilePath $Ie4u -ArgumentList '-ClearIconCache' -WindowStyle Hidden -Wait -ErrorAction SilentlyContinue
    }

    $OutInfo = Get-Item -LiteralPath $OutputExe
    $Sha256  = (Get-FileHash -LiteralPath $OutputExe -Algorithm SHA256).Hash
    Write-Host ''
    Write-Host '==> Build Succeeded!'
    Write-Host ("    Installer : {0}" -f $OutInfo.FullName)
    Write-Host ("    Size      : {0:N2} MB ({1:N0} bytes)" -f ($OutInfo.Length / 1MB), $OutInfo.Length)
    Write-Host ("    Version   : {0}" -f $OutInfo.VersionInfo.FileVersion)
    Write-Host ("    SHA-256   : {0}" -f $Sha256)
} finally {
    if (Test-Path -LiteralPath $WorkDir) {
        Remove-Item -LiteralPath $WorkDir -Recurse -Force -ErrorAction SilentlyContinue
    }
}
