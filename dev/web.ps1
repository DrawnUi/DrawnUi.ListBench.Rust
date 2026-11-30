# The browser build: dist\ holds the page, ListBenchRust.js / .wasm, the Roboto faces and drawnui_host.js.
# Needs emsdk (EMSDK, or C:\Dev\Tools\emsdk) and `rustup target add wasm32-unknown-emscripten`.
param([string]$Emsdk = $(if ($env:EMSDK) { $env:EMSDK } else { "C:\Dev\Tools\emsdk" }))
$ErrorActionPreference = "Stop"
$repo = Split-Path -Parent $PSScriptRoot
& "$Emsdk\emsdk_env.ps1" | Out-Null
Push-Location $repo
try {
    cargo build --release --target wasm32-unknown-emscripten --bin ListBenchRust
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
    $built = "target\wasm32-unknown-emscripten\release"
    Remove-Item -Recurse -Force dist -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Force dist | Out-Null
    Copy-Item "$built\ListBenchRust.js", "$built\ListBenchRust.wasm" dist -Force
    Copy-Item web\*, assets dist -Recurse -Force
    # the page script of the drawnui version this build linked: it and the wasm speak one protocol
    $drawnui = (cargo metadata --format-version 1 | ConvertFrom-Json).packages | Where-Object name -eq "drawnui"
    Copy-Item (Join-Path (Split-Path $drawnui.manifest_path) "web\drawnui_host.js") dist -Force
    Write-Host "web build: $repo\dist (serve it over http)"
}
finally {
    Pop-Location
}
