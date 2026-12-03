# Builds the app and its installer: target\installer\SquirrelSetup-<version>.exe
# Needs NSIS (makensis on PATH). On a machine without the MSVC build tools, pass the GNU toolchain:
#   .\installer\build.ps1 -Toolchain stable-x86_64-pc-windows-gnu
param([string]$Toolchain)
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')

if ($Toolchain) { $env:RUSTUP_TOOLCHAIN = $Toolchain }
cargo build --release --locked
if ($LASTEXITCODE) { exit $LASTEXITCODE }

$version = (Select-String -Path Cargo.toml -Pattern '^version\s*=\s*"(.+)"' | Select-Object -First 1).Matches.Groups[1].Value
New-Item -ItemType Directory -Force target\installer | Out-Null
makensis /V2 "/DVERSION=$version" installer\squirrel.nsi
if ($LASTEXITCODE) { exit $LASTEXITCODE }
Get-Item "target\installer\SquirrelSetup-$version.exe"
