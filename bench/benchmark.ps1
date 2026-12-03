# Benchmarks Squirrel against other popular Windows screenshot tools, the same way for each:
# start it, let it settle in the tray, then sample its whole process tree while it waits.
#
#   .\bench\benchmark.ps1                 # idle comparison, 3 runs of 30 s per app
#   .\bench\benchmark.ps1 -Capture        # also time Squirrel's hotkey-to-overlay and capture memory
#
# The other tools are downloaded once (official portable builds from their GitHub releases) into
# bench\apps, which git ignores. Nothing is installed; only processes this script starts are stopped.
# Results go to bench\results.json and are printed as a table.
param(
    [string]$Squirrel = "$PSScriptRoot\..\target\release\squirrel.exe",
    [int]$Runs = 3,
    [int]$Seconds = 30,
    [switch]$Capture
)
$ErrorActionPreference = 'Stop'
$apps = Join-Path $PSScriptRoot 'apps'
$cores = (Get-CimInstance Win32_ComputerSystem).NumberOfLogicalProcessors
$totalMB = [Math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1MB)
$cpuName = (Get-CimInstance Win32_Processor | Select-Object -First 1).Name.Trim()
$os = (Get-CimInstance Win32_OperatingSystem).Caption

# Pinned versions, so results can be reproduced.
$downloads = @(
    @{ Name = 'ShareX'; Version = '22.5.0'; Url = 'https://github.com/ShareX/ShareX/releases/download/v22.5.0/ShareX-22.5.0-portable-x64.zip'; Exe = 'ShareX.exe'; Args = '-silent' },
    @{ Name = 'Greenshot'; Version = '1.3.328'; Url = 'https://github.com/greenshot/greenshot/releases/download/v1.3.328/Greenshot-PORTABLE-1.3.328-RELEASE.zip'; Exe = 'Greenshot.exe'; Args = '' },
    @{ Name = 'Flameshot'; Version = '15.0.0'; Url = 'https://github.com/flameshot-org/flameshot/releases/download/v15.0.0/flameshot-15.0.0-win64.zip'; Exe = 'flameshot-15.0.0-win64\bin\flameshot.exe'; Args = ''
       Sha256 = 'c07506aafb5a4af6a31177b9e4d001f6d14abbb112dd43a21ff7e636f9958a95' }
)

function Get-App($d) {
    $dir = Join-Path $apps $d.Name
    if (-not (Test-Path (Join-Path $dir $d.Exe))) {
        New-Item -ItemType Directory -Force $dir | Out-Null
        $zip = Join-Path $apps "$($d.Name).zip"
        "Downloading $($d.Name) $($d.Version)..."
        Invoke-WebRequest $d.Url -OutFile $zip -UseBasicParsing
        if ($d.Sha256 -and (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower() -ne $d.Sha256) { throw "$($d.Name) download doesn't match its checksum" }
        Expand-Archive $zip $dir -Force
        Remove-Item $zip
    }
    Join-Path $dir $d.Exe
}

function Get-Tree([int]$rootId) {
    $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId
    $ids = @($rootId); $added = $true
    while ($added) {
        $added = $false
        foreach ($p in $all) { if ($ids -contains $p.ParentProcessId -and -not ($ids -contains $p.ProcessId)) { $ids += $p.ProcessId; $added = $true } }
    }
    $ids | ForEach-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue }
}

function Stop-Tree([int]$rootId) {
    Get-Tree $rootId | Sort-Object Id -Descending | ForEach-Object { Stop-Process -Id $_.Id -Force -ErrorAction SilentlyContinue }
    Start-Sleep -Seconds 2
}

# One run: settle, then sample CPU over $Seconds and memory every 250 ms.
function Measure-Run([int]$rootId) {
    Start-Sleep -Seconds 10
    $procs = Get-Tree $rootId
    $cpu1 = ($procs | ForEach-Object { $_.Refresh(); $_.TotalProcessorTime.TotalMilliseconds } | Measure-Object -Sum).Sum
    $t1 = Get-Date; $ws = @(); $priv = @()
    while (((Get-Date) - $t1).TotalSeconds -lt $Seconds) {
        Start-Sleep -Milliseconds 250
        $procs = Get-Tree $rootId; $procs | ForEach-Object { $_.Refresh() }
        $ws += ($procs | Measure-Object WorkingSet64 -Sum).Sum / 1MB
        $priv += ($procs | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB
    }
    $cpu2 = ($procs | ForEach-Object { $_.TotalProcessorTime.TotalMilliseconds } | Measure-Object -Sum).Sum
    $wall = ((Get-Date) - $t1).TotalMilliseconds
    @{
        cpuPercent = 100 * [Math]::Max(0, $cpu2 - $cpu1) / ($wall * $cores)
        ramMB = ($ws | Measure-Object -Average).Average
        privateMB = ($priv | Measure-Object -Average).Average
        processes = @($procs).Count
    }
}

function Median([double[]]$values) { $s = $values | Sort-Object; $s[[Math]::Floor(($s.Count - 1) / 2)] }

function Measure-App([string]$name, [string]$version, [scriptblock]$start, [double]$diskMB) {
    $samples = @()
    for ($i = 1; $i -le $Runs; $i++) {
        Write-Host "  $name run $i of $Runs"
        $rootId = & $start
        $samples += Measure-Run $rootId
        Stop-Tree $rootId
    }
    [ordered]@{
        app = $name; version = $version
        cpuPercent = [Math]::Round((Median ($samples | ForEach-Object { $_.cpuPercent })), 3)
        ramMB = [Math]::Round((Median ($samples | ForEach-Object { $_.ramMB })), 1)
        ramPercent = [Math]::Round(100 * (Median ($samples | ForEach-Object { $_.ramMB })) / $totalMB, 3)
        privateMB = [Math]::Round((Median ($samples | ForEach-Object { $_.privateMB })), 1)
        processes = $samples[0].processes
        diskMB = [Math]::Round($diskMB, 1)
    }
}

function Size([string]$path) { (Get-ChildItem $path -Recurse -File | Measure-Object Length -Sum).Sum / 1MB }

# Squirrel runs with its own scratch settings and a different hotkey, so it can't touch your settings
# or clash with a copy you already have running.
$cfg = Join-Path $env:TEMP 'squirrel-benchmark'
$startSquirrel = {
    Remove-Item $cfg -Recurse -Force -ErrorAction SilentlyContinue
    New-Item -ItemType Directory $cfg | Out-Null
    "{`"hotkey`":`"control+alt+shift+F9`",`"saveDir`":`"$($cfg -replace '\\','\\')\\shots`"}" | Set-Content -Encoding ascii "$cfg\settings.json"
    $psi = New-Object System.Diagnostics.ProcessStartInfo (Resolve-Path $Squirrel).Path
    $psi.UseShellExecute = $false
    $psi.EnvironmentVariables['SQUIRREL_CONFIG_DIR'] = $cfg
    [System.Diagnostics.Process]::Start($psi).Id
}

$squirrelVersion = (Select-String -Path "$PSScriptRoot\..\Cargo.toml" -Pattern '^version\s*=\s*"(.+)"' | Select-Object -First 1).Matches.Groups[1].Value
$results = @()
"Benchmarking on $cpuName ($cores threads), $totalMB MB RAM, $os"
$results += Measure-App 'Squirrel' $squirrelVersion $startSquirrel ((Get-Item $Squirrel).Length / 1MB)

foreach ($d in $downloads) {
    $exe = Get-App $d
    $hadFlameshotConfig = Test-Path "$env:APPDATA\flameshot"
    $start = { (Start-Process $exe -ArgumentList $d.Args -PassThru).Id }.GetNewClosure()
    if (-not $d.Args) { $start = { (Start-Process $exe -PassThru).Id }.GetNewClosure() }
    $results += Measure-App $d.Name $d.Version $start (Size (Join-Path $apps $d.Name))
    if ($d.Name -eq 'Flameshot' -and -not $hadFlameshotConfig) { Remove-Item "$env:APPDATA\flameshot" -Recurse -Force -ErrorAction SilentlyContinue }
}

$captureResult = $null
if ($Capture) {
    Add-Type @"
using System; using System.Runtime.InteropServices; using System.Text;
public static class Input {
  [DllImport("user32.dll")] static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
  public static void Down(byte vk) { keybd_event(vk, 0, 0, UIntPtr.Zero); }
  public static void Up(byte vk) { keybd_event(vk, 0, 2, UIntPtr.Zero); }
  delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  public static bool OverlayVisible(uint pid) {
    bool found = false;
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); var s = new StringBuilder(64); GetWindowText(h, s, 64);
      if (p == pid && IsWindowVisible(h) && s.ToString() == "Squirrel") { found = true; return false; } return true; }, IntPtr.Zero);
    return found;
  }
}
"@
    Add-Type -AssemblyName System.Windows.Forms
    Write-Host "  Squirrel capture timing (the capture overlay will appear and close several times)"
    $id = & $startSquirrel
    $p = Get-Process -Id $id
    Start-Sleep -Seconds 5
    $p.Refresh(); $idleMB = $p.WorkingSet64 / 1MB
    $times = @(); $peaks = @()
    for ($i = 0; $i -lt 10; $i++) {
        $sw = [Diagnostics.Stopwatch]::StartNew()
        foreach ($vk in 0x11, 0x12, 0x10, 0x78) { [Input]::Down($vk) }   # Ctrl, Alt, Shift, F9
        foreach ($vk in 0x78, 0x10, 0x12, 0x11) { [Input]::Up($vk) }
        while (-not [Input]::OverlayVisible([uint32]$id) -and $sw.ElapsedMilliseconds -lt 5000) { Start-Sleep -Milliseconds 1 }
        $times += $sw.Elapsed.TotalMilliseconds
        $peak = 0
        for ($j = 0; $j -lt 8; $j++) { Start-Sleep -Milliseconds 100; $p.Refresh(); $peak = [Math]::Max($peak, $p.WorkingSet64 / 1MB) }
        $peaks += $peak
        [Input]::Down(0x1B); [Input]::Up(0x1B)                            # Esc: cancel, nothing saved or copied
        Start-Sleep -Milliseconds 1500
    }
    Start-Sleep -Seconds 2; $p.Refresh(); $afterMB = $p.WorkingSet64 / 1MB
    Stop-Tree $id
    $captureResult = [ordered]@{
        hotkeyToOverlayMs = [Math]::Round((Median $times), 0)
        peakRamMB = [Math]::Round((Median $peaks), 1)
        idleRamBeforeMB = [Math]::Round($idleMB, 1)
        idleRamAfterMB = [Math]::Round($afterMB, 1)
        screen = "{0}x{1}" -f [System.Windows.Forms.Screen]::PrimaryScreen.Bounds.Width, [System.Windows.Forms.Screen]::PrimaryScreen.Bounds.Height
    }
}
Remove-Item $cfg -Recurse -Force -ErrorAction SilentlyContinue

$out = [ordered]@{
    date = (Get-Date -Format 'yyyy-MM-dd')
    machine = [ordered]@{ cpu = $cpuName; threads = $cores; ramMB = $totalMB; os = $os }
    method = "Median of $Runs runs per app. Each run: start the app, wait 10 s, then sample its whole process tree for $Seconds s while it idles in the tray."
    results = $results
    capture = $captureResult
}
$out | ConvertTo-Json -Depth 5 | Set-Content -Encoding utf8 (Join-Path $PSScriptRoot 'results.json')
$results | ForEach-Object { [pscustomobject]$_ } | Format-Table app, version, cpuPercent, ramMB, ramPercent, privateMB, processes, diskMB -AutoSize | Out-String -Width 200
if ($captureResult) { "Squirrel capture: hotkey to overlay $($captureResult.hotkeyToOverlayMs) ms, peak $($captureResult.peakRamMB) MB, idle $($captureResult.idleRamBeforeMB) MB before and $($captureResult.idleRamAfterMB) MB after" }
