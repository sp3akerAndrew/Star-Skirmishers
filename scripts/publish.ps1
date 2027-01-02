# Builds the server module and puts it on the local server from server.ps1. Matches in progress continue.
# -Updates sets how many times a second the server tells players about a fight, from 10 to 120. The server keeps the number.
# Without it, a new server gets 120, because a server of your own costs nothing for each update.
[CmdletBinding()]
param([ValidateRange(10, 120)][int]$Updates)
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
if ($LASTEXITCODE) { exit $LASTEXITCODE }

function Invoke-Sql($text) { & $cli --config-path data/cli.toml sql star-skirmishers-rust --server $server --no-config $text 2>&1 | Out-String }
$now = Invoke-Sql 'SELECT updates FROM server_setting WHERE id = 0'
$known = $now -match '(?m)^\s*\d+\s*$'
if ($Updates -or -not $known) {
    if ($known) { Invoke-Sql 'DELETE FROM server_setting WHERE id = 0' | Out-Null }
    Invoke-Sql "INSERT INTO server_setting (id, updates) VALUES (0, $($Updates ? $Updates : 120))" | Out-Null
    $now = Invoke-Sql 'SELECT updates FROM server_setting WHERE id = 0'
}
if ($now -notmatch '(?m)^\s*(\d+)\s*$') { Write-Error "The number of updates could not be set: $now" }
Write-Host "Updates a second: $($Matches[1])"
exit 0
