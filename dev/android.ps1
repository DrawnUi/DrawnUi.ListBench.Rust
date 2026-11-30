# Builds the arm64 release library with cargo-ndk (NDK 26: the Skia archives were built with it), packs the APK with
# Gradle and installs it on the phone adb sees. Output: android\build\outputs\apk\release\*.apk
$ErrorActionPreference = "Stop"
$repo = Split-Path -Parent $PSScriptRoot
# Needs ANDROID_HOME (Android SDK with NDK 26 and platform-tools), JAVA_HOME (JDK 17) and cargo-ndk.
$sdk = if ($env:ANDROID_HOME) { $env:ANDROID_HOME } elseif ($env:ANDROID_SDK_ROOT) { $env:ANDROID_SDK_ROOT } else { throw "set ANDROID_HOME to the Android SDK" }
$ndk = Get-ChildItem (Join-Path $sdk "ndk") -Directory | Where-Object Name -like "26.*" | Select-Object -Last 1
if (-not $ndk) { throw "install NDK 26 in the Android SDK (sdkmanager ""ndk;26.3.11579264"")" }
$env:ANDROID_HOME = $sdk
$env:ANDROID_NDK_HOME = $ndk.FullName
if (-not $env:JAVA_HOME) { throw "set JAVA_HOME to a JDK 17" }
$libs = Join-Path $repo "android\jniLibs"
# a library left from another build would ship old code
Remove-Item -Recurse -Force $libs -ErrorAction SilentlyContinue
Push-Location $repo
cargo ndk -t arm64-v8a --platform 26 -o $libs rustc --lib --release --crate-type cdylib
if ($LASTEXITCODE) { Pop-Location; throw "cargo ndk failed" }
Pop-Location
& (Join-Path $repo "android\gradlew.bat") -p (Join-Path $repo "android") -q assembleRelease
if ($LASTEXITCODE) { throw "gradle failed" }
$apk = (Get-ChildItem (Join-Path $repo "android\build\outputs\apk\release\*.apk") | Select-Object -First 1).FullName
& (Join-Path $sdk "platform-tools\adb.exe") install -r $apk
if ($LASTEXITCODE) { throw "adb install failed" }
