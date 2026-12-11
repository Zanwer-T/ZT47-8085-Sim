param(
  [string]$PythonExe = ""
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot

if (-not $PythonExe) {
  $candidate = Get-ChildItem "$env:LOCALAPPDATA\Programs\Python" -Recurse -Filter python.exe -ErrorAction SilentlyContinue |
    Select-Object -First 1 -ExpandProperty FullName
  if ($candidate) {
    $PythonExe = $candidate
  } else {
    $PythonExe = "python"
  }
}

& $PythonExe (Join-Path $PSScriptRoot "pack_cross_installers.py")
if ($LASTEXITCODE -ne 0) {
  throw "Cross-platform installer packaging failed with exit code $LASTEXITCODE"
}
