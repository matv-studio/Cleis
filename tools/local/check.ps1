# Cleis: tests of a commit on the user's machines (D-188), run on the PC: Windows (cargo test
# --workspace on the PC) and, at the same time, Mac Intel on the iMac (host `imac` in ~/.ssh/config): every crate
# but the window tests of the app and of the phone app (tests/e2e.rs, tests/org.rs, tests/cloud.rs;
# cleis-mobile's tests/e2e.rs since 15/12/2026), which have never had
# a macOS baseline and fail over SSH (keychain locked, typed password refused: D-188, open item).
# Usage: check.ps1 -Sha <commit> [-Mac imac-wifi]     Logs: C:\MATV_LOCAL\_Interne\Cleis\ci\checks\<short sha>\
#   -Mac: the build Mac's host in ~/.ssh/config (`mac-build`: the Mac mini, since 21/12/2026;
#   `imac` / `imac-wifi`: the former iMac).
param([Parameter(Mandatory)] [string] $Sha, [string] $Mac = 'mac-build')
# Native tools (ssh, scp, wsl, gh) are judged by their exit codes, not by what they write on stderr.
$ErrorActionPreference = 'Continue'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$logs = "C:\MATV_LOCAL\_Interne\Cleis\ci\checks\$($Sha.Substring(0, 7))"
New-Item -ItemType Directory -Force $logs | Out-Null
$ok = $true
# cargo's count ("Building [...] N/M") in the logs, for the windows that follow them (07/12/2026).
$env:CARGO_TERM_PROGRESS_WHEN = 'always'; $env:CARGO_TERM_PROGRESS_WIDTH = '100'
$live = 'Documents/MATV_LOCAL/Cleis/mac-live.sh'; $liveLog = '~/Documents/MATV_LOCAL/Cleis/build-live.log'
# 10/12/2026 (asked by the user): the Mac tests run beside the Windows ones, not after them.
Write-Output "== $(Get-Date -Format HH:mm:ss) Windows and Mac tests (side by side)"
$macJob = Start-Job -ArgumentList $Mac, $Sha, $here, $logs, $live, $liveLog -ScriptBlock {
  param($Mac, $Sha, $here, $logs, $live, $liveLog)
  $ErrorActionPreference = 'Continue'
  scp -q "$here\mac-live.sh" "${Mac}:$live"
  ssh $Mac "bash ~/$live open $liveLog 'Cleis tests $($Sha.Substring(0, 7))' 1"
  ssh -o ServerAliveInterval=30 -o ServerAliveCountMax=20 $Mac "cd ~/Documents/MATV_LOCAL/Cleis/cleis && git fetch --quiet --force --tags origin && git checkout --quiet --force $Sha && bash ~/$live run $liveLog 'Mac tests' bash -c 'caffeinate -i cargo test --workspace --exclude cleis-app --exclude cleis-mobile --locked --no-fail-fast && caffeinate -i cargo test -p cleis-app -p cleis-mobile --lib --locked' && bash ~/$live finish $liveLog 0" *>&1 | Out-File -Encoding utf8 "$logs\mac.log"
  if ($LASTEXITCODE -eq 0) { 'MAC-OK' }
}
try {
  # Tee: the lines also in this run's own log, followed by watch.ps1.
  & "$here\win-build.ps1" -Sha $Sha -Mode tests *>&1 | Tee-Object -FilePath "$logs\windows.log"
  Write-Output 'Windows: ok'
} catch {
  "$_" | Out-File -Append -Encoding utf8 "$logs\windows.log"
  $ok = $false; Write-Output 'Windows: FAILED'
}
Write-Output "== $(Get-Date -Format HH:mm:ss) waiting for the Mac tests"
$macDone = @(Receive-Job $macJob -Wait -AutoRemoveJob 2>&1)
if ($macDone -notcontains 'MAC-OK') { $ok = $false; Write-Output 'Mac: FAILED'; $macDone } else { Write-Output 'Mac: ok' }
# Not run.log: detach.ps1 writes this script's output there, read back it would grow without end
# (15/12/2026).
Get-ChildItem $logs -Exclude run.log | ForEach-Object { "--- $($_.Name)"; Get-Content $_.FullName -Tail 4 }
if (-not $ok) { exit 1 }
