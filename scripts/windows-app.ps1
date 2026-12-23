# Builds Tables for Windows into dist: an installer, which adds it to the Start menu, and a zip file
# to run it from anywhere. Neither is signed unless Rune's WINDOWS_SIGN_ variables name a
# certificate, so Windows warns about them on other computers.
#Requires -Version 7
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location (Split-Path $PSScriptRoot)

cargo build --release --locked

# Rune's packager comes with the pinned source Cargo already fetched.
$packages = (cargo metadata --format-version 1 --locked | ConvertFrom-Json).packages
$rune = Split-Path (Split-Path (Split-Path ($packages | Where-Object name -EQ 'rune').manifest_path))
cargo build --release --locked --manifest-path "$rune\crates\rune-cli\Cargo.toml" --target-dir target\rune-cli

$bundle = @(
    'bundle', '--bin-path', 'target\release\tables.exe', '--bin', 'tables'
    '--name', 'Tables', '--id', 'app.tables', '--publisher', 'CN=Tables'
    '--icon', 'assets\windows\icon.ico'
    '--format', 'win-zip,win-setup', '--out-dir', 'dist'
)
if ($env:WINDOWS_SIGN_CMD -or $env:WINDOWS_SIGN_SHA1 -or $env:WINDOWS_SIGN_PFX) { $bundle += '--sign' }
& target\rune-cli\release\rune.exe @bundle
Get-ChildItem dist | Select-Object Name, Length
