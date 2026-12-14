# Cleis: Windows tests and installer on the user's PC (D-188; same steps as the windows job of
# .github/workflows/release.yml, keep them in step).
# Usage: win-build.ps1 -Sha <commit> -Mode tests|release -Out <dir>
#   tests:   cargo test --workspace
#   release: release build + NSIS installer + .sha256; the servers (this PC's and a NAS's) come
#            from the Seamline version named in Cargo.toml (tools/seamline.py, D-257)
# Repository copy and build cache: C:\MATV_LOCAL\_Interne\_ci\cleis\depot (never cleaned here).
# Google secret (never in git): C:\MATV_LOCAL\_Outils\secrets\cleis.env (CLEIS_GOOGLE_CLIENT_SECRET=...).
param(
  [Parameter(Mandatory)] [string] $Sha,
  [ValidateSet('tests', 'release')] [string] $Mode = 'tests',
  [string] $Out = ''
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
  # The hosted-server test starts the real seamline-server: built first.
  Run 'cargo build -p seamline-server' { cargo build -p seamline-server --locked 2>&1 | ForEach-Object { "$_" } }
  Run 'cargo test --workspace' { cargo test --workspace --locked --no-fail-fast 2>&1 | ForEach-Object { "$_" } }
  Write-Output '== OK Windows tests'
  exit 0
}

$secrets = "$outils\secrets\cleis.env"
if (Test-Path $secrets) {
  foreach ($l in Get-Content $secrets) { if ($l -match '^([A-Z_]+)=(.*)$') { Set-Item "env:$($Matches[1])" $Matches[2] } }
} else { Write-Output "WARNING: no $secrets (Google sign-in unavailable in this build)" }

$env:CARGO_INCREMENTAL = '0'
Run 'cargo build --release' { cargo build --release -p cleis-app --locked 2>&1 | ForEach-Object { "$_" } }

$short = (git rev-parse --short=7 HEAD | Out-String).Trim()
$ver = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$name = "Cleis-$ver-$short-windows-x64-setup"
$files = Join-Path $env:TEMP "cleis-$short-files"
if (Test-Path $files) { Remove-Item -Recurse -Force $files }
New-Item -ItemType Directory -Force $files, $Out | Out-Null
$seam = Join-Path $env:TEMP "cleis-$short-seamline"
if (Test-Path $seam) { Remove-Item -Recurse -Force $seam }
Run 'Seamline servers' { python tools\seamline.py fetch $seam }
Copy-Item target\release\cleis.exe "$files\Cleis.exe"
Copy-Item "$seam\windows-x64\seamline-server.exe" "$files\seamline-server.exe"
Copy-Item -Recurse "$seam\server" "$files\server"
Copy-Item README.md, THIRD_PARTY.md "$files\"
Run 'licenses' { python tools\licenses.py -o "$files\THIRD_PARTY_LICENSES.txt" cleis-app }
Copy-Item crates\cleis-app\assets\fonts\OFL.txt "$files\OFL.txt"
Copy-Item "$seam\SERVER.md" "$files\SERVER.md"
$exe = Join-Path (Resolve-Path $Out).Path "$name.exe"
Run 'makensis' { makensis /V2 "/DVERSION=$ver" "/DSRC=$files" "/DOUT=$exe" packaging\windows\cleis.nsi }
Get-FileHash $exe -Algorithm SHA256 | ForEach-Object { "$($_.Hash.ToLower())  $name.exe" } | Out-File -Encoding ascii "$exe.sha256"
Get-Content "$exe.sha256"
Write-Output "== OK $exe"
