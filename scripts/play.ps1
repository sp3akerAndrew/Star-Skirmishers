# Starts everything that the game needs on this computer and opens it in the browser. The first time it also builds
# whatever is missing, which takes about 20 minutes. Closing this window stops the servers that it started.
# -Lan also lets phones and computers in the same private network play, see lan.mjs.
# -Stall opens a page that gets you into an online fight and lets your connection stall on purpose, see stall.mjs.
# -Updates sets how many times a second the server tells players about a fight, see publish.ps1. It is 120 at first.
# Without this line PowerShell ignores a switch that the script does not have.
[CmdletBinding()]
param([switch]$NoBrowser, [switch]$Lan, [switch]$Stall, [ValidateRange(10, 120)][int]$Updates)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)

function Test-Port($port, $address = '127.0.0.1') {
    $client = [Net.Sockets.TcpClient]::new()
    try { $client.Connect($address, $port); $true } catch { $false } finally { $client.Dispose() }
}
function Wait-Port($port, $name, $address = '127.0.0.1') {
    foreach ($i in 1..60) { if (Test-Port $port $address) { return }; Start-Sleep -Milliseconds 500 }
    throw "The $name did not start."
}

if (-not (Test-Path dist/star-skirmishers-light_bg.wasm)) { & ./scripts/build-web.ps1; if ($LASTEXITCODE) { exit $LASTEXITCODE } }
if (-not (Test-Path target/release/serve.exe)) { cargo build -p serve --release -j 4; if ($LASTEXITCODE) { exit $LASTEXITCODE } }

$started = @()
try {
    if (-not (Test-Port 3100)) {
        New-Item -ItemType Directory -Force data | Out-Null
        $log = @{ RedirectStandardOutput = 'data/server.log'; RedirectStandardError = 'data/server-errors.log' }
        $started += Start-Process pwsh -ArgumentList '-NoProfile', '-File', 'scripts/server.ps1' -NoNewWindow -PassThru @log
        Wait-Port 3100 'SpacetimeDB server'
    }
    $choice = $Updates ? @{ Updates = $Updates } : @{}
    & ./scripts/publish.ps1 @choice
    if ($LASTEXITCODE) { throw 'The server module could not be published.' }
    if (-not (Test-Port 3180)) {
        $started += Start-Process target/release/serve.exe -NoNewWindow -PassThru
        Wait-Port 3180 'web server'
    }
    if ($Lan) {
        # Only the network that leads to the internet, and only if Windows knows it as private.
        $route = Get-NetRoute -DestinationPrefix 0.0.0.0/0 | Sort-Object { $_.RouteMetric + $_.InterfaceMetric } | Select-Object -First 1
        if ((Get-NetConnectionProfile -InterfaceIndex $route.InterfaceIndex).NetworkCategory -ne 'Private') { throw 'This network is set to public in Windows.' }
        $address = (Get-NetIPAddress -InterfaceIndex $route.InterfaceIndex -AddressFamily IPv4 | Select-Object -First 1).IPAddress
        $started += Start-Process node -ArgumentList 'scripts/lan.mjs', $address -NoNewWindow -PassThru
        Wait-Port 3181 'server for the network' $address
    }
    if ($Stall -and -not (Test-Port 3182)) {
        $started += Start-Process node -ArgumentList 'scripts/stall.mjs' -NoNewWindow -PassThru
        Wait-Port 3182 'server for stalls'
    }
    if (-not $NoBrowser) { Start-Process ($Stall ? 'http://127.0.0.1:3182/' : 'http://127.0.0.1:3180/light.html') }
    Write-Host "`nThe game is at http://127.0.0.1:3180/light.html. Open that address in two windows to play against yourself online."
    if ($started) { Read-Host 'Press Enter to stop the servers' | Out-Null }
}
finally {
    # The SpacetimeDB server is a child of the script that started it, so the whole tree has to go.
    foreach ($p in $started) { if (-not $p.HasExited) { taskkill /PID $p.Id /T /F | Out-Null } }
}
