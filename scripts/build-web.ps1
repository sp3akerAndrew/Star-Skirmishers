# Builds the browser version into dist/.
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
cargo build -p client --profile web --target wasm32-unknown-unknown -j 4
if ($LASTEXITCODE) { exit $LASTEXITCODE }
New-Item -ItemType Directory -Force dist | Out-Null
& ./tools/bin/wasm-bindgen.exe --target web --no-typescript --out-dir dist target/wasm32-unknown-unknown/web/star-skirmishers.wasm
if ($LASTEXITCODE) { exit $LASTEXITCODE }
Copy-Item web/index.html dist/index.html
Get-ChildItem dist | Select-Object Name, Length
