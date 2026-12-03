# Benchmarks

How much Squirrel costs while it waits in the tray, next to other popular screenshot tools for Windows.

## Results

Measured on 4 December 2026 on an Intel Core Ultra 9 285H (16 threads) with 32 GB of RAM, running Windows 11 Pro. Each figure is the median of 3 runs. In each run the app was started, left for 10 seconds to settle in the tray, then sampled for 30 seconds while idle.

| App | CPU (whole machine) | Memory (working set) | Share of RAM | Private memory | On disk |
|---|---|---|---|---|---|
| **Squirrel 0.2.0** | **0 %** | **12.7 MB** | **0.04 %** | **2.4 MB** | **7.9 MB** |
| Flameshot 15.0.0 | 0.003 % | 38.4 MB | 0.12 % | 8.0 MB | 95 MB |
| Greenshot 1.3.328 | 0.003 % | 68.0 MB | 0.21 % | 45.7 MB | 9.4 MB |
| ShareX 22.5.0 | 0.006 % | 236.9 MB | 0.74 % | 128.7 MB | 516.7 MB |

Squirrel uses 3× less memory than Flameshot, 5× less than Greenshot and 19× less than ShareX while it waits. **Private memory** counts only memory no other program shares, which is the clearest measure of what an app really costs: Squirrel's 2.4 MB is 3 to 54 times less than the others.

The raw numbers are in [`results.json`](results.json).

### Capturing

Measured for Squirrel only (on the same PC, with a 1920×1080 main display), over 10 captures:

| | |
|---|---|
| Hotkey to capture overlay on screen | **48 ms** (median) |
| Peak memory while the overlay is open | 54 MB |
| Memory after capturing | 17.8 MB, back down from the peak |

The overlay briefly holds the captured screen at full resolution, which is where the peak comes from; it's freed as soon as the overlay closes.

## What this does and doesn't show

- **It compares the cost of waiting,** which is where a screenshot tool spends nearly all its time. It doesn't compare features: ShareX also records video, edits images and uploads to dozens of services.
- **Each app ran with its default settings,** from its official portable build, so nothing was installed.
- **Squirrel's settings window** uses about 80 MB, but only while it's open: it runs as a separate process that exits when you close it.
- **Windows Snipping Tool** isn't included. It doesn't wait in the tray, so there's no comparable idle state; with its window open it used about 134 MB.
- **Your numbers will differ** with hardware, display size and Windows version. The ranking has been the same on every run so far.

## Run it yourself

On Windows, from the repository root:

```powershell
cargo build --release
.\bench\benchmark.ps1              # idle comparison: about 9 minutes
.\bench\benchmark.ps1 -Capture     # also times Squirrel's capture (the overlay appears and closes 10 times)
```

The first run downloads the pinned versions of ShareX, Greenshot and Flameshot from their GitHub releases into `bench\apps`, which git ignores. Flameshot's download is checked against its published SHA-256 checksum.

The script only stops processes it started, and runs Squirrel with its own scratch settings and a different hotkey, so it can't touch your settings or a copy you already have running. Use `-Runs` and `-Seconds` to change how long it measures.
