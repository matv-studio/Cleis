# Runs a PowerShell script outside the SSH session (OpenSSH for Windows ends its processes with the
# session): a WMI-created process, its output in a log ending with "fin <exit code>" (D-188;
# !ERRORLEVEL!, read when the line runs: %ERRORLEVEL% would be read when cmd parses it, before).
# Usage: detach.ps1 -Log <file> -Script <script.ps1> -Arguments "<the script's arguments>" [-Watch <title>]
#   -Watch: also opens, on the user's desktop, a window that follows the log (watch.ps1, 07/12/2026):
#   an interactive scheduled task "Cleis build window" (the SSH session has no desktop).
param([Parameter(Mandatory)] [string] $Log, [Parameter(Mandatory)] [string] $Script, [string] $Arguments = '', [string] $Watch = '')
$cmd = "cmd /v:on /c powershell -NoProfile -ExecutionPolicy Bypass -File `"$Script`" $Arguments > `"$Log`" 2>&1 & echo fin !ERRORLEVEL! >> `"$Log`""
$r = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = $cmd; CurrentDirectory = 'C:\MATV_LOCAL\_Interne\_Tools\_ci' }
"process $($r.ProcessId) (return $($r.ReturnValue)) -> $Log"
if ($Watch) {
  # watch.ps1 copied aside: the build checks the depot out at the tag, scripts included.
  $viewer = 'C:\MATV_LOCAL\_Interne\Cleis\ci\scripts\watch.ps1'
  New-Item -ItemType Directory -Force (Split-Path -Parent $viewer) | Out-Null
  Copy-Item (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) 'watch.ps1') $viewer -Force
  $action = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -ExecutionPolicy Bypass -File `"$viewer`" -Log `"$Log`" -Title `"$Watch`""
  $who = New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType Interactive
  $rules = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Hours 4) -MultipleInstances Parallel
  Register-ScheduledTask -TaskName 'Cleis build window' -Action $action -Principal $who -Settings $rules -Force | Out-Null
  Start-ScheduledTask -TaskName 'Cleis build window'
  "window: $Watch"
}
