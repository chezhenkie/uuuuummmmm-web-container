# Windows entry point for the end-to-end smoke runners (see
# README.md in this folder). Runs the Linux entry point under WSL
# bash, with the Windows Podman binary when one is installed.
# Usage: run-windows.ps1 [container-smoke|spool-roundtrip|egress-only|standalone-roundtrip|screen-fixtures]
# Exit 0 pass, 1 check failed, 2 setup wrong.

param([string]$Check = "")

function ConvertTo-WslPath([string]$Path) {
  $drive = $Path.Substring(0, 1).ToLowerInvariant()
  $rest = $Path.Substring(2) -replace '\\', '/'
  return "/mnt/$drive$rest"
}

$root = Split-Path $PSScriptRoot -Parent
$podmanExe = $null
$candidates = @($env:PODMAN_EXE, (Join-Path $env:LOCALAPPDATA "Programs\Podman\podman.exe"))
foreach ($candidate in $candidates) {
  if ($candidate -and (Test-Path $candidate)) {
    $podmanExe = $candidate
    break
  }
}
if (-not $podmanExe) {
  Write-Host "FAIL setup no Podman binary found; set PODMAN_EXE to its full path"
  exit 2
}

$wslRoot = ConvertTo-WslPath $root
$wslPodman = ConvertTo-WslPath $podmanExe
$linuxCmd = "PODMAN='$wslPodman' bash '$wslRoot/e2e-smoke-tests/run-linux.sh'"
if ($Check) { $linuxCmd += " '$Check'" }
& wsl -- bash -c $linuxCmd
exit $LASTEXITCODE
