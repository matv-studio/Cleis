# Cleis: the phone app's Android package (D-282), built on the user's PC with the tools that
# setup-android.ps1 installs (NDK r28c, build tools 36.0.0, platform 36, cargo-ndk, a JDK).
# No Gradle: the app is a NativeActivity with no Java code, so aapt2 links the manifest, the
# library goes in under lib/arm64-v8a, then zipalign and apksigner (a debug key made here once).
# Usage: android-build.ps1 -Sha <commit> [-Release]
#   Output: C:\MATV_LOCAL\_Interne\Cleis\ci\android\<short sha>\cleis-mobile-debug.apk
#   Install on a phone plugged in by USB (debugging on): adb install -r <apk>
# The debug key: C:\MATV_LOCAL\_Interne\Cleis\ci\android\debug.keystore (never in git; a debug
# key only installs for tests, the stores refuse it).
param([Parameter(Mandatory)] [string] $Sha, [switch] $Release)
$ErrorActionPreference = 'Stop'
$outils = 'C:\MATV_LOCAL\_Outils'
$env:RUSTUP_HOME = "$outils\rustup"; $env:CARGO_HOME = "$outils\cargo"
$sdk = [Environment]::GetEnvironmentVariable('ANDROID_HOME', 'User')
if (-not $sdk) { $sdk = "$outils\android-sdk" }
$ndk = [Environment]::GetEnvironmentVariable('ANDROID_NDK_HOME', 'User')
if (-not $ndk) { $ndk = "$sdk\ndk\28.2.13676358" }
$env:ANDROID_HOME = $sdk; $env:ANDROID_NDK_HOME = $ndk
$javaHome = [Environment]::GetEnvironmentVariable('JAVA_HOME', 'User')
$bt = "$sdk\build-tools\36.0.0"
$env:Path = "$outils\cargo\bin;$outils\bin;$bt;$sdk\platform-tools;$javaHome\bin;C:\Program Files\Git\cmd;$env:Path"
$env:CARGO_TERM_COLOR = 'never'; $env:CARGO_INCREMENTAL = '0'
$depot = 'C:\MATV_LOCAL\_Interne\Cleis\ci\depot'
$base = 'C:\MATV_LOCAL\_Interne\Cleis\ci\android'

function Run([string] $what, [scriptblock] $cmd) {
  $ErrorActionPreference = 'Continue'
  Write-Output "== $(Get-Date -Format HH:mm:ss) $what"
  & $cmd
  if ($LASTEXITCODE -ne 0) { throw "failed: $what (exit $LASTEXITCODE)" }
}

if (-not (Test-Path "$depot\.git")) {
  Run 'clone' { git clone --quiet -c core.autocrlf=false https://github.com/matv-studio/Cleis.git $depot }
}
Set-Location $depot
Run 'fetch' { git fetch --quiet --force --tags origin }
Run "checkout $Sha" { git checkout --quiet --force $Sha }
$short = (git rev-parse --short=7 HEAD | Out-String).Trim()
$ver = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$out = "$base\$short"
New-Item -ItemType Directory -Force $out | Out-Null

# The library: cleis-mobile is an rlib for the desktop; the phone asks for a cdylib.
$profile = if ($Release) { 'release' } else { 'debug' }
# An `if` that yields one string unrolls the array: built by hand, passed without splatting.
$profileArgs = @(); if ($Release) { $profileArgs = @('--release') }
Run "cargo ndk rustc (arm64-v8a, $profile)" {
  cargo ndk -t arm64-v8a --platform 28 rustc -p cleis-mobile --lib --crate-type cdylib --locked $profileArgs 2>&1 | ForEach-Object { "$_" }
}
$so = "$depot\target\aarch64-linux-android\$profile\libcleis_mobile.so"
if (-not (Test-Path $so)) { throw "no $so" }

# The package.
$stage = "$out\stage"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force "$stage\lib\arm64-v8a" | Out-Null
Copy-Item $so "$stage\lib\arm64-v8a\libcleis_mobile.so"
$manifest = Get-Content "$depot\packaging\android\AndroidManifest.xml" -Raw
$code = [int]((git rev-list --count HEAD | Out-String).Trim())
$manifest = $manifest.Replace('@VERSION_CODE@', "$code").Replace('@VERSION_NAME@', "$ver-$short")
[IO.File]::WriteAllText("$stage\AndroidManifest.xml", $manifest)
$jar = "$sdk\platforms\android-36\android.jar"
$debugArgs = @(); if (-not $Release) { $debugArgs = @('--debug-mode') }
Run 'aapt2 link' { aapt2 link -o "$stage\base.apk" --manifest "$stage\AndroidManifest.xml" -I $jar $debugArgs }
Run 'add the library' {
  Push-Location $stage
  try { jar uf base.apk lib/arm64-v8a/libcleis_mobile.so } finally { Pop-Location }
}
Run 'zipalign' { zipalign -p -f 4 "$stage\base.apk" "$stage\aligned.apk" }
$ks = "$base\debug.keystore"
if (-not (Test-Path $ks)) {
  Run 'debug key (once)' { keytool -genkeypair -keystore $ks -alias cleisdebug -storepass android -keypass android -keyalg RSA -keysize 2048 -validity 10000 -dname 'CN=Cleis Debug' 2>&1 | ForEach-Object { "$_" } }
}
$apk = "$out\cleis-mobile-$profile.apk"
Run 'apksigner' { apksigner.bat sign --ks $ks --ks-key-alias cleisdebug --ks-pass pass:android --key-pass pass:android --out $apk "$stage\aligned.apk" }
Run 'apksigner verify' { apksigner.bat verify $apk }
Remove-Item -Recurse -Force $stage
Write-Output "== OK $apk ($([math]::Round((Get-Item $apk).Length / 1MB, 1)) Mo)"
