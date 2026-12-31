# Builds the browser client into dist/light.html. -Bevy also builds the Bevy client for the browser, as index.html, to
# compare the two. -Public builds the browser client for the web page instead, into dist/public. It plays on the Maincloud server.
param([switch]$Bevy, [switch]$Public)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
$out = $Public ? 'dist/public' : 'dist'
New-Item -ItemType Directory -Force $out | Out-Null
if ($Public) {
    $env:SS_SERVER = 'https://maincloud.spacetimedb.com'
    # Error messages in the program name source files. Without this they would show the folders of this computer.
    $env:CARGO_ENCODED_RUSTFLAGS = @("--remap-path-prefix=$PWD=game", "--remap-path-prefix=$HOME=home") -join [char]0x1f
}

$bindgen = $IsWindows ? './tools/bin/wasm-bindgen.exe' : './tools/bin/wasm-bindgen'

function Build($package, $buildProfile, $name, $page) {
    cargo build -p $package --profile $buildProfile --target wasm32-unknown-unknown -j 4
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
    & $bindgen --target web --no-typescript --remove-name-section --out-dir $out "target/wasm32-unknown-unknown/$buildProfile/$name.wasm"
    if ($LASTEXITCODE) { exit $LASTEXITCODE }
    # Both have the same page, apart from the program that it starts.
    (Get-Content -Raw web/index.html).Replace('./star-skirmishers.js', "./$name.js") | Set-Content -NoNewline "$out/$page"
}

Build light light star-skirmishers-light ($Public ? 'index.html' : 'light.html')
if ($Bevy -and -not $Public) { Build client web star-skirmishers index.html }
Copy-Item crates/game/sounds.bin $out
Get-ChildItem $out | Select-Object Name, Length
