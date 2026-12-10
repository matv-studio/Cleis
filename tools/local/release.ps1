# Cleis: a version built on the user's machines (D-188), run on the PC:
#   Linux servers + QNAP (WSL), then the Windows installer (PC) and both Mac disk images (iMac, at
#   the same time since 10/12/2026; iMac over SSH: host `imac` in ~/.ssh/config), server archive
#   with the Windows and macOS servers (WSL), SHA256SUMS, then the DRAFT release (gh, published by a
#   person). The tag must exist already (tag.yml, author Claude).
# Usage: release.ps1 -Version vX.Y.Z [-Tests] [-NoDraft] [-Mac imac-wifi]
#   -Tests: run the Windows and Mac tests first (check.ps1); -NoDraft: build only;
#   -Mac: the iMac's host in ~/.ssh/config (`imac`: the direct cable; `imac-wifi`: its Wi-Fi).
# Output: C:\MATV_LOCAL\_Interne\_ci\cleis\<version>\ (server\, dist\).
param([Parameter(Mandatory)] [string] $Version, [switch] $NoDraft, [switch] $Tests, [string] $Mac = 'imac')
# Native tools (ssh, scp, wsl, gh) are judged by their exit codes, not by what they write on stderr.
$ErrorActionPreference = 'Continue'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$ci = 'C:\MATV_LOCAL\_Interne\_ci\cleis'
$out = "$ci\$Version"
$gh = 'C:\Program Files\GitHub CLI\gh.exe'
$imacRepo = 'Documents/MATV_LOCAL/Cleis/cleis'
$wslDistro = 'Ubuntu-22.04'
# cargo's count ("Building [...] N/M") in the log, for the window of watch.ps1 (07/12/2026).
$env:CARGO_TERM_PROGRESS_WHEN = 'always'; $env:CARGO_TERM_PROGRESS_WIDTH = '100'
function Step([string] $what) { Write-Output "== $(Get-Date -Format HH:mm:ss) $what" }
function Check([string] $what) { if ($LASTEXITCODE -ne 0) { throw "failed: $what (exit $LASTEXITCODE)" } }

if ($Version -notmatch '^v\d+\.\d+\.\d+$') { throw 'version must be vX.Y.Z' }
$sha = (& $gh api "repos/matv-studio/Cleis/commits/$Version" --jq .sha).Trim(); Check "tag $Version on GitHub"
$short = $sha.Substring(0, 7)
Step "$Version = $short"
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force "$out\server", "$out\dist" | Out-Null

if ($Tests) { & "$here\check.ps1" -Sha $sha -Mac $Mac; Check 'tests' }

Step 'Linux (WSL)'
$wslOut = '/mnt/' + $out.Substring(0, 1).ToLower() + ($out.Substring(2) -replace '\\', '/')
# WSL starts one VM per Windows logon session: while a VM of another session (an SSH session that
# ran wsl.exe) still holds the distribution's disk, ours fails (ERROR_SHARING_VIOLATION). That VM
# stops by itself once idle: wait for it (up to 10 minutes) rather than fail.
$env:WSL_UTF8 = '1'
function Wait-Wsl {
  for ($i = 0; $i -lt 20; $i++) {
    $probe = (& wsl.exe -d $wslDistro -u root -- true 2>&1 | Out-String)
    if ($LASTEXITCODE -eq 0) { Write-Output "WSL ready (probe $i)"; return }
    if ($probe -notmatch 'SHARING_VIOLATION') { Write-Output $probe; return }
    if ($i -eq 0) { Write-Output 'WSL disk held by another session; waiting' }
    Start-Sleep 30
  }
}
Wait-Wsl
# linux-build.sh from this script's own copy (not the tagged commit's): fixes to the scripts apply
# to a version already tagged.
# (copied aside: the Windows step checks the depot out at the tag, scripts included).
Copy-Item "$here\linux-build.sh" "$ci\linux-build.sh" -Force
$wslHere = '/mnt/' + $ci.Substring(0, 1).ToLower() + ($ci.Substring(2) -replace '\\', '/')
wsl.exe -d $wslDistro --cd ~ -u root -- bash -lc "bash '$wslHere/linux-build.sh' $sha '$wslOut'"
Check 'Linux build'

# 10/12/2026 (asked by the user): the Macs build on the iMac while Windows builds on the PC (both
# wait for the Linux servers only). The two Macs stay one after the other: one checkout, one target.
$macJob = Start-Job -ArgumentList $Mac, $Version, $out, $here, $imacRepo, $sha -ScriptBlock {
  param($Mac, $Version, $out, $here, $imacRepo, $sha)
  $ErrorActionPreference = 'Continue'
  function Check([string] $what) { if ($LASTEXITCODE -ne 0) { throw "failed: $what (exit $LASTEXITCODE)" } }
  # The iMac's output folder of this version starts empty: a disk image of an earlier build of the
  # same version (tag removed and set again) would come back with the new ones.
  ssh -o ServerAliveInterval=30 -o ServerAliveCountMax=20 $Mac "rm -rf ~/Documents/MATV_LOCAL/Cleis/$Version"; Check 'iMac reachable'
  # 07/12/2026: the Mac builds also in a Terminal window on the iMac (mac-live.sh, this script's copy).
  $live = 'Documents/MATV_LOCAL/Cleis/mac-live.sh'; $liveLog = '~/Documents/MATV_LOCAL/Cleis/build-live.log'
  scp -q "$here\mac-live.sh" "${Mac}:$live"; Check 'mac-live.sh to the iMac'
  ssh $Mac "bash ~/$live open $liveLog 'Cleis $Version' 2"
  foreach ($label in 'apple-silicon', 'intel') {
    "== $(Get-Date -Format HH:mm:ss) Mac $label (iMac)"
    ssh -o ServerAliveInterval=30 -o ServerAliveCountMax=20 $Mac "mkdir -p ~/Documents/MATV_LOCAL/Cleis/$Version/server"; Check 'iMac reachable'
    scp -q "$out\server\cleis-server-x86_64" "$out\server\cleis-server-arm_64" (Get-ChildItem "$out\server\*.qpkg").FullName "${Mac}:Documents/MATV_LOCAL/Cleis/$Version/server/"; Check 'servers to the iMac'
    ssh -o ServerAliveInterval=30 -o ServerAliveCountMax=20 $Mac "cd ~/$imacRepo && git fetch --quiet --force --tags origin && git checkout --quiet --force $sha && bash ~/$live run $liveLog 'Mac $label' tools/local/mac-package.sh $label ../$Version/server ../$Version/dist" *>&1 | Out-File -Append -Encoding utf8 "$out\mac.log"
    Check "Mac $label"
  }
  ssh $Mac "bash ~/$live finish $liveLog 0"
  'MAC-OK'
}
Step 'Windows (the Macs build at the same time on the iMac)'
& "$here\win-build.ps1" -Sha $sha -Mode release -Servers "$out\server" -Out "$out\dist" -WinServer "$out\win-server"
if ($LASTEXITCODE -ne 0) { Stop-Job $macJob; throw "failed: Windows build (exit $LASTEXITCODE)" }

Step 'Waiting for the Macs'
$macDone = @(Receive-Job $macJob -Wait -AutoRemoveJob 2>&1)
$macDone
if ($macDone -notcontains 'MAC-OK') { throw 'failed: Mac builds (see mac.log)' }
scp -q "${Mac}:Documents/MATV_LOCAL/Cleis/$Version/dist/*-$short-*.dmg" "$out\dist\"; Check 'disk images from the iMac'
# 04/12/2026 (mockup 60b): the macOS servers, for the server archive (made after the Macs).
New-Item -ItemType Directory -Force "$out\mac-server\macos-x64", "$out\mac-server\macos-arm64" | Out-Null
foreach ($m in 'macos-x64', 'macos-arm64') {
  scp -q "${Mac}:Documents/MATV_LOCAL/Cleis/$Version/$m/cleis-server" "$out\mac-server\$m\cleis-server"; Check "macOS server $m"
}

Step 'Server archive (WSL)'
# 03/12/2026: the disk was held again here, after the Windows build (another session's VM).
Wait-Wsl
wsl.exe -d $wslDistro --cd ~ -u root -- bash -lc "bash '$wslHere/linux-build.sh' archive $sha '$wslOut' '$wslOut/win-server' '$wslOut/mac-server'"
Check 'server archive'


Step 'SHA256SUMS'
$expected = "Cleis-$($Version.Substring(1))-$short-macos-apple-silicon.dmg", "Cleis-$($Version.Substring(1))-$short-macos-intel.dmg",
  "Cleis-$($Version.Substring(1))-$short-windows-x64-setup.exe", "Cleis-$($Version.Substring(1))-$short-windows-x64-setup.exe.sha256",
  "Cleis-Server-$($Version.Substring(1))-$short.zip"
foreach ($f in $expected) { if (-not (Test-Path "$out\dist\$f")) { throw "missing: $f" } }
$extra = Get-ChildItem "$out\dist" -File | Where-Object { $expected -notcontains $_.Name }
if ($extra) { throw "unexpected: $($extra.Name -join ', ')" }
$lines = Get-ChildItem "$out\dist" -File | Where-Object { $_.Name -notlike '*.sha256' -and $_.Name -ne 'SHA256SUMS' } | Sort-Object Name |
  ForEach-Object { '{0}  {1}' -f (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower(), $_.Name }
[IO.File]::WriteAllText("$out\dist\SHA256SUMS", ($lines -join "`n") + "`n")
Get-Content "$out\dist\SHA256SUMS"

if ($NoDraft) { Step "OK (no draft): $out\dist"; exit 0 }
Step 'Draft release'
# A release already holding the tag (published, even as a pre-release): no second one. Replacing its
# files changes a public page: only when the user agrees (gh release upload <tag> <files> --clobber,
# then delete the older files).
$held = & $gh api "repos/matv-studio/Cleis/releases/tags/$Version" --jq .html_url 2>$null
if ($LASTEXITCODE -eq 0) { throw "a release already has ${Version}: $held (files left in $out\dist)" }
# The notes come with the code (the Windows step checked the copy out at the tag).
$notes = "$ci\depot\docs\notes\$Version.md"
if (-not (Test-Path $notes)) { $notes = "$out\notes.md"; [IO.File]::WriteAllText($notes, "Draft: write the notes in docs/notes/$Version.md.`n") }
$files = (Get-ChildItem "$out\dist" -File).FullName
& $gh release create $Version @files --repo matv-studio/Cleis --draft --verify-tag --title "Cleis $Version" --notes-file $notes
Check 'gh release create'
Step 'OK'
