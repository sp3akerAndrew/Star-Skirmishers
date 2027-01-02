# Runs a SpacetimeDB server for this game alone: port 3100 and the data/ folder. It never touches Maincloud.
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
$bin = "$env:LOCALAPPDATA\SpacetimeDB\bin\current"
& "$bin\spacetimedb-cli.exe" --config-path data/cli.toml start --listen-addr 127.0.0.1:3100 --data-dir data/server --non-interactive
