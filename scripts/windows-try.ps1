# Tries the installer and zip file in dist: installs the app, over the earlier version in previous if
# there is one, asks each copy for its version as an agent would, then uninstalls it. For a computer
# without Tables, such as GitHub's.
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)

function Test-Agent($exe, $expected) {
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
    if ($expected -and $server.version -ne $expected) { throw "$exe is $($server.version), not $expected" }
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

$version = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version = "(.+?)"').Groups[1].Value
$agent = $null
if (Test-Path previous\Tables-Setup.exe) {
    Invoke-App (Resolve-Path previous\Tables-Setup.exe).Path '--no-launch', '--quiet'
    Test-Agent "$root\tables.exe"
    # Claude and ChatGPT keep the app's server running, so upgrading has to work around it.
    $start = [Diagnostics.ProcessStartInfo]::new("$root\tables.exe", 'mcp')
    $start.UseShellExecute = $false
    $start.RedirectStandardInput = $true
    $agent = [Diagnostics.Process]::Start($start)
}
Invoke-App (Resolve-Path dist\Tables-Setup.exe).Path '--no-launch', '--quiet'
if ($agent) { $agent.StandardInput.Close(); if (-not $agent.WaitForExit(10000)) { $agent.Kill() } }
if (-not (Test-Path $shortcut)) { throw 'It is not in the Start menu' }
Test-Agent "$root\tables.exe" $version
$classes = 'HKCU:\Software\Classes'
foreach ($type in 'csv', 'tsv') {
    $opens = (Get-Item "$classes\app.tables.$type\shell\open\command").GetValue('')
    if ($opens -ne "`"$root\tables.exe`" `"%1`"") { throw "Opens .$type files with $opens" }
    if ((Get-Item "$classes\.$type\OpenWithProgids").Property -notcontains "app.tables.$type") { throw "Not under Open With for .$type" }
    # The files stay with the app that has them.
    if ((Get-Item "$classes\.$type").GetValue('')) { throw "Took over .$type files" }
}
Invoke-App "$root\tables.exe" '--uninstall', '--quiet'
foreach ($n in 1..30) { if (Test-Path $root) { Start-Sleep 1 } }
if ((Test-Path $root) -or (Test-Path $shortcut)) { throw 'Uninstalling left something behind' }
foreach ($type in 'csv', 'tsv') {
    $left = Get-Item "$classes\.$type\OpenWithProgids" -ErrorAction Ignore
    if ((Test-Path "$classes\app.tables.$type") -or $left.Property -contains "app.tables.$type") { throw "Still under Open With for .$type" }
}
'Installed and uninstalled'

Expand-Archive dist\Tables-Portable.zip dist\portable -Force
Test-Agent (Get-ChildItem dist\portable -Recurse -Filter tables.exe).FullName $version
