# Starts everything that the game needs on this computer and opens it in the browser. The first time it also builds
# whatever is missing, which takes about 20 minutes. Closing this window stops the servers that it started.
param([switch]$NoBrowser)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)

function Test-Port($port) {
    $client = [Net.Sockets.TcpClient]::new()
    try { $client.Connect('127.0.0.1', $port); $true } catch { $false } finally { $client.Dispose() }
}
function Wait-Port($port, $name) {
    foreach ($i in 1..60) { if (Test-Port $port) { return }; Start-Sleep -Milliseconds 500 }
    throw "The $name did not start."
}

if (-not (Test-Path dist/star-skirmishers_bg.wasm) -or -not (Test-Path dist/star-skirmishers-light_bg.wasm)) { & ./scripts/build-web.ps1; if ($LASTEXITCODE) { exit $LASTEXITCODE } }
if (-not (Test-Path target/release/serve.exe)) { cargo build -p serve --release -j 4; if ($LASTEXITCODE) { exit $LASTEXITCODE } }

$started = @()
try {
    if (-not (Test-Port 3100)) {
        New-Item -ItemType Directory -Force data | Out-Null
        $log = @{ RedirectStandardOutput = 'data/server.log'; RedirectStandardError = 'data/server-errors.log' }
        $started += Start-Process pwsh -ArgumentList '-NoProfile', '-File', 'scripts/server.ps1' -NoNewWindow -PassThru @log
        Wait-Port 3100 'SpacetimeDB server'
    }
    & ./scripts/publish.ps1
    if ($LASTEXITCODE) { throw 'The server module could not be published.' }
    if (-not (Test-Port 3180)) {
        $started += Start-Process target/release/serve.exe -NoNewWindow -PassThru
        Wait-Port 3180 'web server'
    }
    if (-not $NoBrowser) { Start-Process 'http://127.0.0.1:3180/' }
    Write-Host "`nThe game is at http://127.0.0.1:3180/. Open that address in two windows to play against yourself online."
    Write-Host "The version without Bevy is at http://127.0.0.1:3180/light.html."
    if ($started) { Read-Host 'Press Enter to stop the servers' | Out-Null }
}
finally {
    # The SpacetimeDB server is a child of the script that started it, so the whole tree has to go.
    foreach ($p in $started) { if (-not $p.HasExited) { taskkill /PID $p.Id /T /F | Out-Null } }
}
