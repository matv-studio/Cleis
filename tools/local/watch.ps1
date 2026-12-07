# Cleis: a window that follows a build or test run started by detach.ps1 (07/12/2026, user's
# request: see the build live, with its percentage). Reads the run's log as it grows: shows its
# lines, the whole run's progress (top-level steps "== HH:mm:ss <step>", weighted by their usual
# length) and cargo's own count ("Building [...] N/M", CARGO_TERM_PROGRESS_WHEN=always).
# Closing this window does not stop the run. Usage: watch.ps1 -Log <file> [-Title <text>]
param([Parameter(Mandatory)] [string] $Log, [string] $Title = 'Cleis build')
$ErrorActionPreference = 'Continue'
$Host.UI.RawUI.WindowTitle = $Title
try { $Host.UI.RawUI.BufferSize = New-Object Management.Automation.Host.Size(160, 9999) } catch {}
# Share of each top-level step in the whole run (minutes of the v0.3.9 build, 07/12/2026).
$weights = @{
  'Linux (WSL)' = 5; 'Windows' = 30; 'Mac apple-silicon (iMac)' = 30; 'Mac intel (iMac)' = 30
  'Server archive (WSL)' = 2; 'SHA256SUMS' = 1; 'Draft release' = 2
  'Windows tests' = 50; 'Mac tests' = 50
}
$total = 0; foreach ($v in $weights.Values) { $total += $v }
$done = 0.0; $step = 'starting'; $stepW = 0; $n = 0; $m = 0; $started = Get-Date
$plan = 0   # the run's own total, known once its first step is seen
function Weight([string] $s) { if ($weights.ContainsKey($s)) { $weights[$s] } else { 2 } }
# One status line kept at the bottom (Write-Progress stacks its blocks in Windows Terminal): every
# log line first clears it, then it is drawn again; the window title carries the percentage too.
$status = ''
function Clear-Status { if ($status) { Write-Host -NoNewline ("`r" + (' ' * $status.Length) + "`r") } }
function Show {
  $part = if ($m -gt 0) { [Math]::Min(1.0, $n / $m) } else { 0.0 }
  $all = if ($plan -gt 0) { [Math]::Min(99, [int](100 * ($done + $stepW * $part) / $plan)) } else { 0 }
  $spent = [int]((Get-Date) - $started).TotalMinutes
  $w = 30; $full = [int]($w * $all / 100)
  $bar = '[' + ('#' * $full) + ('.' * ($w - $full)) + ']'
  $cargo = if ($m -gt 0) { " | cargo $n/$m" } else { '' }
  $text = "$bar $all % | $step$cargo | $spent min"
  $max = [Math]::Max(20, $Host.UI.RawUI.WindowSize.Width - 1)
  if ($text.Length -gt $max) { $text = $text.Substring(0, $max) }
  Clear-Status
  Write-Host -NoNewline $text -ForegroundColor Green
  $script:status = $text
  $Host.UI.RawUI.WindowTitle = "$all % - $Title - $step"
}
function Say([string] $text, [string] $colour = 'Gray') { Clear-Status; $script:status = ''; Write-Host $text -ForegroundColor $colour }
while (-not (Test-Path $Log)) { Start-Sleep 1 }
$stream = [IO.File]::Open($Log, 'Open', 'Read', 'ReadWrite, Delete')
$reader = New-Object IO.StreamReader($stream, [Text.Encoding]::Default)
$end = $null
while ($true) {
  $line = $reader.ReadLine()
  if ($null -eq $line) { Show; if ($null -ne $end) { break }; Start-Sleep -Milliseconds 400; continue }
  foreach ($l in ($line -split "`r")) {
    if ($l -match 'Building \[[^\]]*\] (\d+)/(\d+)') { $n = [int]$Matches[1]; $m = [int]$Matches[2]; continue }
    if ($l -match '^== (\d\d:\d\d:\d\d) (.+)$') {
      $at = $Matches[1]; $name = $Matches[2]
      if ($plan -eq 0) {
        # A release starts with "vX.Y.Z = sha" (all its steps), a test run with "Windows tests".
        $plan = if ($name -match '^v\d' -or $name -like '*tests') { 100 } else { $total }
        $started = [datetime]::ParseExact($at, 'HH:mm:ss', $null)
        if ($name -match '^v\d') { $Title = "$Title $name"; Say $l 'Cyan'; continue }
      }
      $done += $stepW; $step = $name; $stepW = Weight $name; $n = 0; $m = 0
      Say $l 'Cyan'; continue
    }
    if ($l -match '^== ') { $n = 0; $m = 0; Say $l 'DarkCyan'; continue }
    if ($l -match '^fin (\d+)') { $end = [int]$Matches[1]; continue }
    if ($l -match 'error|FAILED|failed:') { Say $l 'Red' } elseif ($l.Trim()) { Say $l }
  }
}
Clear-Status
$spent = [int]((Get-Date) - $started).TotalMinutes
if ($end -eq 0) { $Host.UI.RawUI.WindowTitle = "100 % - $Title - OK"; Write-Host "`n== finished: OK (100 %, $spent min)" -ForegroundColor Green }
else { $Host.UI.RawUI.WindowTitle = "FAILED - $Title"; Write-Host "`n== finished: FAILED (exit $end, $spent min)" -ForegroundColor Red }
Read-Host 'Enter to close'
