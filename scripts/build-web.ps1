# Builds both browser versions into dist/: index.html with Bevy and light.html without it. -Light leaves out the first one.
param([switch]$Light)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
New-Item -ItemType Directory -Force dist | Out-Null

function Build($package, $buildProfile, $name, $page) {
    cargo build -p $package --profile $buildProfile --target wasm32-unknown-unknown -j 4
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
    & ./tools/bin/wasm-bindgen.exe --target web --no-typescript --remove-name-section --out-dir dist "target/wasm32-unknown-unknown/$buildProfile/$name.wasm"
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
    # Both have the same page, apart from the program that it starts.
    (Get-Content -Raw web/index.html).Replace('./star-skirmishers.js', "./$name.js") | Set-Content -NoNewline "dist/$page"
}

Build light light star-skirmishers-light light.html
if (-not $Light) { Build client web star-skirmishers index.html }
Get-ChildItem dist | Select-Object Name, Length
