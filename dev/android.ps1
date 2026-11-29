# Builds the arm64 release library with cargo-ndk (NDK 26: the Skia archives were built with it), packs the APK with
# Gradle and installs it on the phone adb sees. Output: android\build\outputs\apk\release\*.apk
$ErrorActionPreference = "Stop"
$repo = Split-Path -Parent $PSScriptRoot
$sdk = "C:\Tools\Android\android-sdk"
$ndk = Get-ChildItem (Join-Path $sdk "ndk") -Directory | Where-Object Name -like "26.*" | Select-Object -Last 1
$env:ANDROID_HOME = $sdk
$env:ANDROID_NDK_HOME = $ndk.FullName
if (-not $env:JAVA_HOME) { $env:JAVA_HOME = "C:\Tools\Android\openjdk\jdk-17.0.14" }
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
