# Cleis: Windows tests and installer on the user's PC (D-188; same steps as the windows job of
# .github/workflows/release.yml, keep them in step).
# Usage: win-build.ps1 -Sha <commit> -Mode tests|release -Servers <dir> -Out <dir> [-WinServer <dir>]
#   tests:   cargo test --workspace
#   release: release build + NSIS installer + .sha256 (Linux / QNAP servers taken from -Servers);
#            -WinServer: the Windows server alone and its licences, for the server archive
# Repository copy and build cache: C:\MATV_LOCAL\_Interne\_ci\cleis\depot (never cleaned here).
# Google secret (never in git): C:\MATV_LOCAL\_Outils\secrets\cleis.env (CLEIS_GOOGLE_CLIENT_SECRET=...).
param(
  [Parameter(Mandatory)] [string] $Sha,
  [ValidateSet('tests', 'release')] [string] $Mode = 'tests',
  [string] $Servers = '',
  [string] $Out = '',
  [string] $WinServer = ''
)
$ErrorActionPreference = 'Stop'
$outils = 'C:\MATV_LOCAL\_Outils'
$env:RUSTUP_HOME = "$outils\rustup"; $env:CARGO_HOME = "$outils\cargo"
$py = Get-ChildItem "$env:SystemDrive\Users\matv\AppData\Local\Programs\Python" -Directory -ErrorAction SilentlyContinue | Sort-Object Name | Select-Object -Last 1
$env:Path = "$outils\cargo\bin;$outils\bin;$($py.FullName);C:\Program Files\Git\cmd;C:\Program Files\GitHub CLI;${env:ProgramFiles(x86)}\NSIS;$env:Path"
$env:CARGO_TERM_COLOR = 'never'
$depot = 'C:\MATV_LOCAL\_Interne\_ci\cleis\depot'

# Native tools write progress on stderr: under 'Stop', Windows PowerShell 5.1 would turn it into a
# terminating error. Inside Run, failures are judged by the exit code only.
function Run([string] $what, [scriptblock] $cmd) {
  $ErrorActionPreference = 'Continue'
  Write-Output "== $what"
  & $cmd
  if ($LASTEXITCODE -ne 0) { throw "failed: $what (exit $LASTEXITCODE)" }
}

if (-not (Test-Path "$depot\.git")) {
  Run 'clone' { git clone --quiet -c core.autocrlf=false https://github.com/matv-studio/Cleis.git $depot }
}
Set-Location $depot
Run 'fetch' { git fetch --quiet --force --tags origin }
Run "checkout $Sha" { git checkout --quiet --force $Sha }
Run 'commit' { git log -1 --format='%h %s' }

if ($Mode -eq 'tests') {
  Run 'cargo test --workspace' { cargo test --workspace --locked --no-fail-fast 2>&1 | ForEach-Object { "$_" } }
  Write-Output '== OK Windows tests'
  exit 0
}

$secrets = "$outils\secrets\cleis.env"
if (Test-Path $secrets) {
  foreach ($l in Get-Content $secrets) { if ($l -match '^([A-Z_]+)=(.*)$') { Set-Item "env:$($Matches[1])" $Matches[2] } }
} else { Write-Output "WARNING: no $secrets (Google sign-in unavailable in this build)" }

$env:CARGO_INCREMENTAL = '0'
Run 'cargo build --release' { cargo build --release -p cleis-app -p cleis-server --locked 2>&1 | ForEach-Object { "$_" } }

$short = (git rev-parse --short=7 HEAD | Out-String).Trim()
$ver = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$name = "Cleis-$ver-$short-windows-x64-setup"
$files = Join-Path $env:TEMP "cleis-$short-files"
if (Test-Path $files) { Remove-Item -Recurse -Force $files }
New-Item -ItemType Directory -Force "$files\server", $Out | Out-Null
Copy-Item target\release\cleis.exe "$files\Cleis.exe"
Copy-Item target\release\cleis-server.exe "$files\cleis-server.exe"
Copy-Item README.md, THIRD_PARTY.md "$files\"
Run 'licenses' { python tools\licenses.py -o "$files\THIRD_PARTY_LICENSES.txt" cleis-app cleis-server }
Copy-Item crates\cleis-app\assets\fonts\OFL.txt "$files\OFL.txt"
Copy-Item deploy\README.md "$files\SERVER.md"
Get-ChildItem $Servers -File | Where-Object { $_.Name -like 'cleis-server-*' -or $_.Name -like '*.qpkg' } | Copy-Item -Destination "$files\server\"
$exe = Join-Path (Resolve-Path $Out).Path "$name.exe"
Run 'makensis' { makensis /V2 "/DVERSION=$ver" "/DSRC=$files" "/DOUT=$exe" packaging\windows\cleis.nsi }
Get-FileHash $exe -Algorithm SHA256 | ForEach-Object { "$($_.Hash.ToLower())  $name.exe" } | Out-File -Encoding ascii "$exe.sha256"
Get-Content "$exe.sha256"
if ($WinServer) {
  New-Item -ItemType Directory -Force $WinServer | Out-Null
  Copy-Item target\release\cleis-server.exe "$WinServer\cleis-server.exe"
  Run 'server licenses' { python tools\licenses.py -o "$WinServer\THIRD_PARTY_LICENSES.txt" cleis-server }
}
Write-Output "== OK $exe"
