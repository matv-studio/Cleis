# Cleis: tests of a commit on the user's machines (D-188), run on the PC: Windows (cargo test
# --workspace on the PC), then Mac Intel on the iMac (host `imac` in ~/.ssh/config): every crate
# but the app's window tests (tests/e2e.rs, tests/org.rs, tests/cloud.rs), which have never had
# a macOS baseline and fail over SSH (keychain locked, typed password refused: D-188, open item).
# Usage: check.ps1 -Sha <commit> [-Mac imac-wifi]     Logs: C:\MATV_LOCAL\_Interne\_ci\cleis\tests\<short sha>\
#   -Mac: the iMac's host in ~/.ssh/config (`imac`: the direct cable; `imac-wifi`: its Wi-Fi).
param([Parameter(Mandatory)] [string] $Sha, [string] $Mac = 'imac')
# Native tools (ssh, scp, wsl, gh) are judged by their exit codes, not by what they write on stderr.
$ErrorActionPreference = 'Continue'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$logs = "C:\MATV_LOCAL\_Interne\_ci\cleis\tests\$($Sha.Substring(0, 7))"
New-Item -ItemType Directory -Force $logs | Out-Null
$ok = $true
Write-Output "== $(Get-Date -Format HH:mm:ss) Windows tests"
try {
  & "$here\win-build.ps1" -Sha $Sha -Mode tests *>&1 | Out-File -Encoding utf8 "$logs\windows.log"
  Write-Output 'Windows: ok'
} catch {
  "$_" | Out-File -Append -Encoding utf8 "$logs\windows.log"
  $ok = $false; Write-Output 'Windows: FAILED'
}
Write-Output "== $(Get-Date -Format HH:mm:ss) Mac tests"
ssh -o ServerAliveInterval=30 -o ServerAliveCountMax=20 $Mac "cd ~/Documents/MATV_LOCAL/Cleis/cleis && git fetch --quiet --force --tags origin && git checkout --quiet --force $Sha && caffeinate -i cargo test --workspace --exclude cleis-app --locked --no-fail-fast && caffeinate -i cargo test -p cleis-app --lib --locked" *>&1 | Out-File -Encoding utf8 "$logs\mac.log"
if ($LASTEXITCODE -ne 0) { $ok = $false; Write-Output 'Mac: FAILED' } else { Write-Output 'Mac: ok' }
Get-ChildItem $logs | ForEach-Object { "--- $($_.Name)"; Get-Content $_.FullName -Tail 4 }
if (-not $ok) { exit 1 }
