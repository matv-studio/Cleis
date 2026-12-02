# Runs a PowerShell script outside the SSH session (OpenSSH for Windows ends its processes with the
# session): a WMI-created process, its output in a log ending with "fin <exit code>" (D-188;
# !ERRORLEVEL!, read when the line runs: %ERRORLEVEL% would be read when cmd parses it, before).
# Usage: detach.ps1 -Log <file> -Script <script.ps1> -Arguments "<the script's arguments>"
param([Parameter(Mandatory)] [string] $Log, [Parameter(Mandatory)] [string] $Script, [string] $Arguments = '')
$cmd = "cmd /v:on /c powershell -NoProfile -ExecutionPolicy Bypass -File `"$Script`" $Arguments > `"$Log`" 2>&1 & echo fin !ERRORLEVEL! >> `"$Log`""
$r = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = $cmd; CurrentDirectory = 'C:\MATV_LOCAL\_Interne\_ci' }
"process $($r.ProcessId) (return $($r.ReturnValue)) -> $Log"
