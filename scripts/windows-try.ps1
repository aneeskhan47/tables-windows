# Tries the installer and zip file in dist: installs the app, asks each copy for its version as an
# agent would, then uninstalls it. For a computer without Tables, such as GitHub's.
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)

function Test-Agent($exe) {
    $start = [Diagnostics.ProcessStartInfo]::new($exe, 'mcp')
    $start.UseShellExecute = $false
    $start.RedirectStandardInput = $true
    $start.RedirectStandardOutput = $true
    $app = [Diagnostics.Process]::Start($start)
    $app.StandardInput.WriteLine('{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}')
    $line = $app.StandardOutput.ReadLineAsync()
    if (-not $line.Wait(30000)) { $app.Kill(); throw "$exe didn't answer" }
    $app.StandardInput.Close()
    if (-not $app.WaitForExit(10000)) { $app.Kill(); throw "$exe didn't quit" }
    $server = ($line.Result | ConvertFrom-Json).result.serverInfo
    if ($server.title -ne 'Tables') { throw "$exe answered: $($line.Result)" }
    "$exe is Tables $($server.version)"
}

function Invoke-App($exe, $options) {
    $app = Start-Process $exe $options -PassThru
    # Reading the handle now is what lets the exit code be read later.
    $null = $app.Handle
    if (-not $app.WaitForExit(120000)) { $app.Kill(); throw "$exe $options didn't finish" }
    if ($app.ExitCode) { throw "$exe $options failed with $($app.ExitCode)" }
}

$root = "$env:LOCALAPPDATA\Programs\Tables"
$shortcut = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Tables.lnk"
if (Test-Path $root) { throw "Tables is already installed in $root" }

Invoke-App (Resolve-Path dist\Tables-Setup.exe).Path '--no-launch', '--quiet'
if (-not (Test-Path $shortcut)) { throw 'It is not in the Start menu' }
Test-Agent "$root\tables.exe"
Invoke-App "$root\tables.exe" '--uninstall', '--quiet'
foreach ($n in 1..30) { if (Test-Path $root) { Start-Sleep 1 } }
if ((Test-Path $root) -or (Test-Path $shortcut)) { throw 'Uninstalling left something behind' }
'Installed and uninstalled'

Expand-Archive dist\Tables-Portable.zip dist\portable -Force
Test-Agent (Get-ChildItem dist\portable -Recurse -Filter tables.exe).FullName
