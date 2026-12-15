# Installs on the PC what an Android build needs (request of 15/12/2026, 12:52 and 12:57):
# JDK 17, Google's Android CLI, the SDK packages (platform tools, platform 36, build tools
# 36.0.0, NDK r28c), the Rust targets for Android and cargo-ndk. Nothing is bought or signed in.
# Usage: setup-android.ps1 [-Sdk <folder>] [-WhatIf]
#   -Sdk: where the SDK goes (default C:\MATV_LOCAL\_Outils\android-sdk); ANDROID_HOME,
#   ANDROID_NDK_HOME and JAVA_HOME are set for the user.
#   -WhatIf: prints what would be done, changes nothing.
# Versions (checked 15/12/2026): AGP 9.x asks JDK 17, build tools 36.0.0, compile SDK 36 at most,
# NDK 28.2.13676358 by default (developer.android.com/build/releases/gradle-plugin);
# sdkmanager is deprecated in favour of `android sdk install` (developer.android.com/tools/sdkmanager).
param([string] $Sdk = 'C:\MATV_LOCAL\_Outils\android-sdk', [switch] $WhatIf)
$ErrorActionPreference = 'Stop'
$Ndk = '28.2.13676358'
$Packages = @('platform-tools', 'platforms/android-36', 'build-tools/36.0.0', "ndk/$Ndk")
$Targets = @('aarch64-linux-android', 'armv7-linux-androideabi', 'x86_64-linux-android')

function Step($what, [scriptblock] $do) {
  Write-Output "== $what"
  if ($WhatIf) { Write-Output "   (WhatIf) $do"; return }
  & $do
  if ($LASTEXITCODE -and $LASTEXITCODE -ne 0) { throw "$what failed ($LASTEXITCODE)" }
}

function Has($cmd) { [bool](Get-Command $cmd -ErrorAction SilentlyContinue) }

# 1. A JDK 17 or later (Gradle runs on it). `java -version` writes on stderr: read through cmd.
function JavaMajor {
  if (-not (Has 'java')) { return 0 }
  $v = (cmd /c 'java -version 2>&1' | Out-String)
  if ($v -match 'version "(\d+)') { return [int]$Matches[1] } else { return 0 }
}
if ((JavaMajor) -lt 17) {
  Step 'JDK 17 (winget Microsoft.OpenJDK.17)' { winget install --id Microsoft.OpenJDK.17 -e --silent --accept-package-agreements --accept-source-agreements }
  $env:Path = [Environment]::GetEnvironmentVariable('Path', 'User') + ';' + [Environment]::GetEnvironmentVariable('Path', 'Machine')
} else { Write-Output "== JDK $(JavaMajor): already there" }
if (-not [Environment]::GetEnvironmentVariable('JAVA_HOME', 'User') -and (Has 'java')) {
  # java.home as Java gives it (`java` on the PATH may be Oracle's javapath shim).
  $props = cmd /c 'java -XshowSettings:properties -version 2>&1' | Out-String
  if ($props -match 'java\.home = (.+)') {
    $home_ = $Matches[1].Trim()
    Step "JAVA_HOME = $home_" { [Environment]::SetEnvironmentVariable('JAVA_HOME', $home_, 'User') }
  }
}

# 2. Google's Android CLI (`android`), for the user only.
if (-not (Has 'android')) {
  Step 'Android CLI (winget Google.AndroidCLI)' { winget install --id Google.AndroidCLI -e --silent --accept-package-agreements --accept-source-agreements }
  $env:Path = [Environment]::GetEnvironmentVariable('Path', 'User') + ';' + [Environment]::GetEnvironmentVariable('Path', 'Machine')
} else { Write-Output '== Android CLI: already there' }

# 3. The SDK packages.
Step "SDK folder $Sdk" { New-Item -ItemType Directory -Force $Sdk | Out-Null }
foreach ($p in $Packages) {
  Step "SDK package $p" { android --sdk=$Sdk sdk install $p }
}
Step 'ANDROID_HOME, ANDROID_NDK_HOME' {
  [Environment]::SetEnvironmentVariable('ANDROID_HOME', $Sdk, 'User')
  [Environment]::SetEnvironmentVariable('ANDROID_NDK_HOME', (Join-Path $Sdk "ndk\$Ndk"), 'User')
}

# 4. Rust: the Android targets and cargo-ndk (builds the Rust library for each ABI).
Step "Rust targets $($Targets -join ', ')" { rustup target add @Targets }
if (-not (Has 'cargo-ndk')) {
  Step 'cargo-ndk' { cargo install cargo-ndk --locked }
} else { Write-Output '== cargo-ndk: already there' }

# 5. What is there now.
Write-Output '== Check'
if (-not $WhatIf) {
  cmd /c 'java -version 2>&1' | Select-Object -First 1
  android --version
  android --sdk=$Sdk sdk list
  rustup target list --installed
  cargo ndk --version
}
Write-Output 'Done. Open a new terminal for the variables. A phone: Developer options > USB debugging, then `adb devices`.'
