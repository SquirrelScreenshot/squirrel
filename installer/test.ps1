# Tests the built installer end to end: silent install into a temp folder, checks everything it sets up,
# starts the app, then uninstalls and checks it cleaned up after itself.
#   .\installer\test.ps1                      # tests the newest target\installer\SquirrelSetup-*.exe
# Meant for CI or a machine without Squirrel installed: it stops any running squirrel.exe and,
# when it uninstalls, removes Squirrel's startup entry and apps-list entry.
param(
    [string]$Setup = (Get-ChildItem "$PSScriptRoot\..\target\installer\SquirrelSetup-*.exe" | Sort-Object LastWriteTime | Select-Object -Last 1).FullName,
    [switch]$Force
)
$ErrorActionPreference = 'Stop'

$uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Squirrel'
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$startMenu = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Squirrel.lnk"
$dir = Join-Path $env:TEMP 'squirrel-installer-test'

if (-not $Setup) { throw 'No installer found. Run .\installer\build.ps1 first.' }
if ((Test-Path $uninstallKey) -and -not $Force) { throw 'Squirrel is installed on this machine; this test would uninstall it. Pass -Force to run anyway.' }

$failed = 0
function Check([bool]$ok, [string]$what) {
    if ($ok) { "  ok    $what" } else { "  FAIL  $what"; $script:failed++ }
}

"Installing $Setup"
Start-Process $Setup -ArgumentList '/S', "/D=$dir" -Wait
Check (Test-Path "$dir\squirrel.exe") 'app is installed'
Check (Test-Path "$dir\uninstall.exe") 'uninstaller is installed'
Check ((Get-ItemProperty $uninstallKey -ErrorAction SilentlyContinue).DisplayName -eq 'Squirrel') 'listed in installed apps'
Check ("$((Get-ItemProperty $runKey -ErrorAction SilentlyContinue).Squirrel)" -like "*$dir\squirrel.exe*") 'starts at sign-in'
Check (Test-Path $startMenu) 'has a Start menu shortcut'

$app = Start-Process "$dir\squirrel.exe" -PassThru
Start-Sleep -Seconds 3
Check (-not $app.HasExited) 'app starts and stays running in the tray'

# Windows runs uninstallers from a temporary copy so they can delete themselves; do the same.
$copy = Join-Path $env:TEMP 'squirrel-uninstall-test.exe'
Copy-Item "$dir\uninstall.exe" $copy -Force
"Uninstalling"
Start-Process $copy -ArgumentList '/S', "_?=$dir" -Wait
Start-Sleep -Seconds 1
Remove-Item $copy -Force

Check (-not (Get-Process squirrel -ErrorAction SilentlyContinue)) 'app was stopped'
Check (-not (Test-Path $dir)) 'install folder is removed'
Check (-not (Test-Path $uninstallKey)) 'no longer listed in installed apps'
Check (-not (Get-ItemProperty $runKey -ErrorAction SilentlyContinue).Squirrel) 'startup entry is removed'
Check (-not (Test-Path $startMenu)) 'Start menu shortcut is removed'

if ($failed) { throw "$failed installer check(s) failed" }
'All installer checks passed.'
