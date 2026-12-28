# Builds the server module and puts it on the local server from server.ps1. Matches in progress continue.
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
cargo build -p module --release --target wasm32-unknown-unknown -j 4
if ($LASTEXITCODE) { exit $LASTEXITCODE }
$cli = "$env:LOCALAPPDATA\SpacetimeDB\bin\current\spacetimedb-cli.exe"
# This program has an identity of its own, kept in data/ and known only to the local server.
$server = 'http://127.0.0.1:3100'
if (-not (Test-Path data/cli.toml) -or -not (Select-String -Quiet 'spacetimedb_token' data/cli.toml)) {
    $token = (Invoke-RestMethod -Method Post "$server/v1/identity").token
    & $cli --config-path data/cli.toml login --token $token | Out-Null
}
# Without --server the command would publish to Maincloud, so the address is always given.
& $cli --config-path data/cli.toml publish star-skirmishers-rust --server $server --bin-path target/wasm32-unknown-unknown/release/module.wasm --no-config --yes=break-clients
exit $LASTEXITCODE
