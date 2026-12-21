# Cleis: a version built on the user's machines (D-188), run on the PC: the Windows installer
#   (PC) and both Mac disk images (iMac, at the same time; iMac over SSH: host `imac` in
#   ~/.ssh/config), SHA256SUMS, then the DRAFT release (gh, published by a person). The tag must
#   exist already (tag.yml, author Claude). D-257: the servers come from the Seamline version
#   named in Cargo.toml (tools/seamline.py), published first; Cleis no longer builds them.
# Usage: release.ps1 -Version vX.Y.Z [-Tests] [-NoDraft] [-Mac imac-wifi]
#   -Tests: run the Windows and Mac tests first (check.ps1); -NoDraft: build only;
#   -Mac: the build Mac's host in ~/.ssh/config (`mac-build`: the Mac mini, since 21/12/2026;
#   `imac` / `imac-wifi`: the former iMac).
# Output: C:\MATV_LOCAL\_Interne\Cleis\ci\versions\<version>\dist\ (tools/local/tidy.ps1)
param([Parameter(Mandatory)] [string] $Version, [switch] $NoDraft, [switch] $Tests, [string] $Mac = 'mac-build')
# Native tools (ssh, scp, wsl, gh) are judged by their exit codes, not by what they write on stderr.
$ErrorActionPreference = 'Continue'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$ci = 'C:\MATV_LOCAL\_Interne\Cleis\ci'
$out = "$ci\versions\$Version"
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
New-Item -ItemType Directory -Force "$out\dist" | Out-Null

if ($Tests) { & "$here\check.ps1" -Sha $sha -Mac $Mac; Check 'tests' }

# D-257: the servers of the Seamline version named in Cargo.toml, downloaded once (a draft too)
# and given to both builds (SEAMLINE_FROM, read by tools/seamline.py).
Step 'Seamline servers'
$cargo = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String((& $gh api "repos/matv-studio/Cleis/contents/Cargo.toml?ref=$Version" --jq .content)))
$seamVer = [regex]::Match($cargo, 'seamline-server = \{[^}]*tag = "v([0-9.]+)"').Groups[1].Value
if (-not $seamVer) { throw 'no Seamline tag in Cargo.toml' }
$seamDir = "$out\seamline"
& $gh release download "v$seamVer" --repo matv-studio/Seamline --pattern 'Seamline-Server-*.zip' --pattern SHA256SUMS -D $seamDir --clobber
Check "Seamline v$seamVer"
$env:SEAMLINE_FROM = $seamDir

# 10/12/2026 (asked by the user): the Macs build on the iMac while Windows builds on the PC. The
# two Macs stay one after the other: one checkout, one target.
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
  ssh $Mac "mkdir -p ~/Documents/MATV_LOCAL/Cleis/$Version/seamline"; Check 'iMac reachable'
  scp -q "$out\seamline\*" "${Mac}:Documents/MATV_LOCAL/Cleis/$Version/seamline/"; Check 'Seamline to the iMac'
  foreach ($label in 'apple-silicon', 'intel') {
    "== $(Get-Date -Format HH:mm:ss) Mac $label (iMac)"
    ssh -o ServerAliveInterval=30 -o ServerAliveCountMax=20 $Mac "cd ~/$imacRepo && git fetch --quiet --force --tags origin && git checkout --quiet --force $sha && SEAMLINE_FROM=~/Documents/MATV_LOCAL/Cleis/$Version/seamline bash ~/$live run $liveLog 'Mac $label' tools/local/mac-package.sh $label ../$Version/dist" *>&1 | Out-File -Append -Encoding utf8 "$out\mac.log"
    Check "Mac $label"
  }
  ssh $Mac "bash ~/$live finish $liveLog 0"
  'MAC-OK'
}
Step 'Windows (the Macs build at the same time on the iMac)'
& "$here\win-build.ps1" -Sha $sha -Mode release -Out "$out\dist"
if ($LASTEXITCODE -ne 0) { Stop-Job $macJob; throw "failed: Windows build (exit $LASTEXITCODE)" }

Step 'Waiting for the Macs'
$macDone = @(Receive-Job $macJob -Wait -AutoRemoveJob 2>&1)
$macDone
if ($macDone -notcontains 'MAC-OK') { throw 'failed: Mac builds (see mac.log)' }
scp -q "${Mac}:Documents/MATV_LOCAL/Cleis/$Version/dist/*-$short-*.dmg" "$out\dist\"; Check 'disk images from the iMac'
Step 'SHA256SUMS'
$expected = "Cleis-$($Version.Substring(1))-$short-macos-apple-silicon.dmg", "Cleis-$($Version.Substring(1))-$short-macos-intel.dmg",
  "Cleis-$($Version.Substring(1))-$short-windows-x64-setup.exe", "Cleis-$($Version.Substring(1))-$short-windows-x64-setup.exe.sha256"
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
