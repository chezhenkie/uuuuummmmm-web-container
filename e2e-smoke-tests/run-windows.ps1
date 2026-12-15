# Windows entry point for the end-to-end smoke runners (see
# README.md in this folder). Runs the Linux entry point under WSL
# bash, with the Windows Docker binary when one is installed.
# Usage: run-windows.ps1 [container-smoke|container-contract|spool-roundtrip|egress-only|standalone-roundtrip|screen-fixtures]
# Exit 0 pass, 1 check failed, 2 setup wrong.

param([string]$Check = "")

function ConvertTo-WslPath([string]$Path) {
  $drive = $Path.Substring(0, 1).ToLowerInvariant()
  $rest = $Path.Substring(2) -replace '\\', '/'
  return "/mnt/$drive$rest"
}

$root = Split-Path $PSScriptRoot -Parent
$dockerExe = $null
$candidates = @(
  $env:DOCKER_EXE,
  (Join-Path $env:ProgramFiles "Docker\Docker\resources\bin\docker.exe"),
  (Join-Path $env:LOCALAPPDATA "Programs\DockerDesktop\resources\bin\docker.exe")
)
foreach ($candidate in $candidates) {
  if ($candidate -and (Test-Path $candidate)) {
    $dockerExe = $candidate
    break
  }
}
if (-not $dockerExe -and $Check -ne "screen-fixtures") {
  Write-Host "FAIL setup no Docker binary found; set DOCKER_EXE to its full path"
  exit 2
}

$wslRoot = ConvertTo-WslPath $root
$linuxCmd = if ($dockerExe) {
  $wslDocker = ConvertTo-WslPath $dockerExe
  "DOCKER='$wslDocker' bash '$wslRoot/e2e-smoke-tests/run-linux.sh'"
} else {
  "bash '$wslRoot/e2e-smoke-tests/run-linux.sh'"
}
if ($Check) { $linuxCmd += " '$Check'" }
& wsl -- bash -c $linuxCmd
exit $LASTEXITCODE
