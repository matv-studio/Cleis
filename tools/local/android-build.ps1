# Cleis: the phone app's Android package (D-282), built on the user's PC with the tools that
# setup-android.ps1 installs (NDK r28c, build tools 36.0.0, platform 36, cargo-ndk, a JDK).
# No Gradle: aapt2 links the manifest and the resources (and writes R.java), javac and d8 turn
# packaging/android/java (D-295: the activity, fingerprint, autofill, widget, reminders, caller
# names) into classes.dex, the library goes in under lib/<abi>, then zipalign and apksigner (a
# debug key made here once).
# Usage: android-build.ps1 -Sha <commit> [-Release] [-Abis arm64-v8a,x86_64]
#   -Abis: the processors built for (arm64-v8a: phones; x86_64: the emulator on the PC).
#   Output: C:\MATV_LOCAL\_Interne\Cleis\ci\android\<short sha>\cleis-mobile-debug.apk
#   Install on a phone plugged in by USB (debugging on): adb install -r <apk>
# The debug key: C:\MATV_LOCAL\_Interne\Cleis\ci\android\debug.keystore (never in git; a debug
# key only installs for tests, the stores refuse it).
param([Parameter(Mandatory)] [string] $Sha, [switch] $Release, [string[]] $Abis = @('arm64-v8a', 'x86_64'))
$ErrorActionPreference = 'Stop'
# Through -File, "a,b" arrives as one string.
$Abis = @($Abis | ForEach-Object { $_ -split ',' } | Where-Object { $_ })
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

# Google's client secret, as the desktop builds take it (never in git, never read by Claude):
# without it the phone cannot open a vault from Google Drive.
$secrets = "$outils\secrets\cleis.env"
if (Test-Path $secrets) {
  foreach ($l in Get-Content $secrets) { if ($l -match '^([A-Z_]+)=(.*)$') { Set-Item "env:$($Matches[1])" $Matches[2] } }
} else { Write-Output "WARNING: no $secrets (Google sign-in unavailable in this build)" }

# The library: cleis-mobile is an rlib for the desktop; the phone asks for a cdylib.
$profile = if ($Release) { 'release' } else { 'debug' }
# An `if` that yields one string unrolls the array: built by hand, passed without splatting.
$profileArgs = @(); if ($Release) { $profileArgs = @('--release') }
$triple = @{ 'arm64-v8a' = 'aarch64-linux-android'; 'x86_64' = 'x86_64-linux-android'; 'armeabi-v7a' = 'armv7-linux-androideabi' }
foreach ($abi in $Abis) {
  Run "cargo ndk rustc ($abi, $profile)" {
    cargo ndk -t $abi --platform 28 rustc -p cleis-mobile --lib --crate-type cdylib --locked $profileArgs 2>&1 | ForEach-Object { "$_" }
  }
  $so = "$depot\target\$($triple[$abi])\$profile\libcleis_mobile.so"
  if (-not (Test-Path $so)) { throw "no $so" }
}

# The package.
$stage = "$out\stage"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
foreach ($abi in $Abis) {
  New-Item -ItemType Directory -Force "$stage\lib\$abi" | Out-Null
  Copy-Item "$depot\target\$($triple[$abi])\$profile\libcleis_mobile.so" "$stage\lib\$abi\libcleis_mobile.so"
}
$manifest = Get-Content "$depot\packaging\android\AndroidManifest.xml" -Raw
$code = [int]((git rev-list --count HEAD | Out-String).Trim())
$manifest = $manifest.Replace('@VERSION_CODE@', "$code").Replace('@VERSION_NAME@', "$ver-$short")
[IO.File]::WriteAllText("$stage\AndroidManifest.xml", $manifest)
$jar = "$sdk\platforms\android-36\android.jar"
$debugArgs = @(); if (-not $Release) { $debugArgs = @('--debug-mode') }
# The launcher's icon (packaging/android/res, made from the Windows icon).
Run 'aapt2 compile' { aapt2 compile --dir "$depot\packaging\android\res" -o "$stage\res.zip" }
Run 'aapt2 link' { aapt2 link -o "$stage\base.apk" --manifest "$stage\AndroidManifest.xml" -I $jar -R "$stage\res.zip" --auto-add-overlay --java "$stage\gen" $debugArgs }
# The Java (D-295): compiled against the platform, then dexed for Android 9 and up.
$sources = @(Get-ChildItem -Recurse -Filter *.java "$depot\packaging\android\java", "$stage\gen" | ForEach-Object { $_.FullName })
New-Item -ItemType Directory -Force "$stage\classes" | Out-Null
# The JDK's own java.* (android.jar's stubs lack what lambdas need), Android's classes beside.
Run 'javac' { javac --release 8 -Xlint:-options -encoding UTF-8 -classpath $jar -d "$stage\classes" $sources 2>&1 | ForEach-Object { "$_" } }
Run 'jar the classes' { jar cf "$stage\classes.jar" -C "$stage\classes" . }
Run 'd8' { d8.bat --release --min-api 28 --lib $jar --output $stage "$stage\classes.jar" 2>&1 | ForEach-Object { "$_" } }
Run 'add the library and the code' {
  Push-Location $stage
  try { jar uf base.apk lib classes.dex } finally { Pop-Location }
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
