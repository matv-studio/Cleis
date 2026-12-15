# The builds' folders on the PC, kept by application (request of 15/12/2026, 12:13): each app has
# its own C:\MATV_LOCAL\_Interne\<App>\ci\ with
#   depot\            the repository copy and build cache of the builds (win-build.ps1, release.ps1)
#   versions\vX.Y.Z\  a version: dist\, mac.log, seamline\, release.log (tries in tries\)
#   checks\<sha>\     a commit's tests (check.ps1): run.log, windows.log, mac.log, build.log
#   scripts\          the viewer (watch.ps1) and the scripts written for a run
#   _obso\            what was left aside (old tries, expired builds, anything not recognised)
# Shared machine tools live in C:\MATV_LOCAL\_Interne\_Tools\_ci (ssh\, network and WSL scripts).
# Moves only, never deletes. Runs again at any time: it tidies the old place (_ci\<app>) and the
# strays left in the new one.
# Usage: tidy.ps1 [-App Cleis|Seamline|All] [-WhatIf]
param([ValidateSet('Cleis', 'Seamline', 'All')] [string] $App = 'All', [switch] $WhatIf)
$ErrorActionPreference = 'Stop'
$root = 'C:\MATV_LOCAL\_Interne'
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'

function Place([string] $from, [string] $to) {
  if (Test-Path -LiteralPath $to) {
    # Never over something: what is there stays, the newcomer goes aside.
    $leaf = Split-Path -Leaf $to
    $to = Join-Path (Split-Path -Parent $to) "$leaf.$stamp"
  }
  "  $from -> $to"
  if (-not $WhatIf) {
    New-Item -ItemType Directory -Force (Split-Path -Parent $to) | Out-Null
    Move-Item -LiteralPath $from -Destination $to
  }
}

function Merge([string] $from, [string] $to) {
  # A folder whose contents join another (tests\<sha> into checks\<sha>).
  if (-not (Test-Path -LiteralPath $to)) { Place $from $to; return }
  Get-ChildItem -LiteralPath $from -Force | ForEach-Object { Place $_.FullName (Join-Path $to $_.Name) }
  if (-not $WhatIf -and -not (Get-ChildItem -LiteralPath $from -Force)) { Remove-Item -LiteralPath $from }
}

function Tidy([string] $name) {
  $new = Join-Path $root "$name\ci"
  $olds = @((Join-Path $root "_ci\$($name.ToLower())"), $new) | Where-Object { Test-Path -LiteralPath $_ }
  "== $name -> $new"
  if (-not $WhatIf) { foreach ($d in 'versions', 'checks', 'scripts', '_obso') { New-Item -ItemType Directory -Force (Join-Path $new $d) | Out-Null } }
  $kept = 'depot', 'versions', 'checks', 'scripts', '_obso'
  foreach ($old in $olds) {
    foreach ($f in Get-ChildItem -LiteralPath $old -Force) {
      $n = $f.Name
      if ($old -eq $new -and $kept -contains $n) { continue }
      $isDir = $f.PSIsContainer
      if ($n -eq 'depot' -and $isDir) { Place $f.FullName (Join-Path $new 'depot') }
      elseif ($isDir -and $n -match '^v\d+\.\d+\.\d+$') { Merge $f.FullName (Join-Path $new "versions\$n") }
      elseif ($isDir -and $n -match '^(v\d+\.\d+\.\d+)-.+$') { Place $f.FullName (Join-Path $new "_obso\$n") }
      elseif ($n -match '^release-(v\d+\.\d+\.\d+)\.log$') { Place $f.FullName (Join-Path $new "versions\$($Matches[1])\release.log") }
      elseif ($n -match '^release-(v\d+\.\d+\.\d+)(.+)\.log$') { Place $f.FullName (Join-Path $new "versions\$($Matches[1])\tries\release$($Matches[2]).log") }
      elseif ($n -match '^check-(v\d+\.\d+\.\d+)(.*)\.log$') { Place $f.FullName (Join-Path $new "versions\$($Matches[1])\check$($Matches[2]).log") }
      elseif ($n -match '^check-([0-9a-f]{7,40})\.log$') { Place $f.FullName (Join-Path $new "checks\$($Matches[1])\run.log") }
      elseif ($n -match '^build-([0-9a-f]{7,40})\.log$') { Place $f.FullName (Join-Path $new "checks\$($Matches[1])\build.log") }
      elseif ($n -match '^test-([0-9a-f]{7,40})\.log$') { Place $f.FullName (Join-Path $new "checks\$($Matches[1])\test.log") }
      elseif ($isDir -and $n -match '^test-([0-9a-f]{7,40})$') { Merge $f.FullName (Join-Path $new "checks\$($Matches[1])") }
      elseif ($isDir -and $n -eq 'tests') {
        foreach ($t in Get-ChildItem -LiteralPath $f.FullName -Force) {
          if ($t.PSIsContainer) { Merge $t.FullName (Join-Path $new "checks\$($t.Name)") }
          else { Place $t.FullName (Join-Path $new "_obso\tests\$($t.Name)") }
        }
        if (-not $WhatIf -and -not (Get-ChildItem -LiteralPath $f.FullName -Force)) { Remove-Item -LiteralPath $f.FullName }
      }
      elseif (-not $isDir -and $f.Extension -in '.ps1', '.sh', '.py') { Place $f.FullName (Join-Path $new "scripts\$n") }
      else { Place $f.FullName (Join-Path $new "_obso\$n") }
    }
  }
  # The old place, emptied, goes (only when empty).
  $gone = Join-Path $root "_ci\$($name.ToLower())"
  if (-not $WhatIf -and (Test-Path -LiteralPath $gone) -and -not (Get-ChildItem -LiteralPath $gone -Force)) { Remove-Item -LiteralPath $gone }
}

$apps = if ($App -eq 'All') { 'Cleis', 'Seamline' } else { $App }
foreach ($a in $apps) { Tidy $a }
"done$(if ($WhatIf) { ' (nothing moved: -WhatIf)' })"
