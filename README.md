<img src="docs/logo.png" alt="" width="64" align="right">

# Squirrel

A tiny, fast screenshot tool for Windows. Press **Ctrl+Shift+S**, drag over part of the screen, and it's on your clipboard, as an image or, with uploading on, as a shareable link.

<p align="center"><img src="docs/showcase.gif" alt="Squirrel capturing part of a chart with Ctrl+Shift+S, then the link unfurling into a preview in a chat" width="720"></p>

- **Fast and light:** a native app that idles at about 13 MB of memory in the system tray, [3 to 19 times less than other popular screenshot tools](bench/README.md).
- **Sharp:** captures at your screen's real resolution, so nothing is scaled or blurred, and saves lossless PNGs.
- **Yours to delete:** every upload can be removed from the tray menu with **Delete last upload**.
- **Self-hostable:** point it at your own [Squirrel server](https://github.com/SquirrelScreenshot/squirrel-server), or at `localhost` while testing.

> **Windows only for now.** Squirrel 0.1 is the first release and runs on Windows 10 and 11. Linux and macOS versions will be published later.

Full documentation: **[docs.sqrl.abdullahcxd.org](https://docs.sqrl.abdullahcxd.org)**. Questions and ideas: **[Discord](https://discord.gg/N5qhJW4G9T)**.

## How light is it?

Idle in the tray, measured on a Windows 11 PC (Core Ultra 9 285H, 32 GB), median of 3 runs:

| App | Memory | Private memory | On disk |
|---|---|---|---|
| **Squirrel 0.2.0** | **12.7 MB** | **2.4 MB** | **7.9 MB** |
| Flameshot 15.0 | 38.4 MB | 8.0 MB | 95 MB |
| Greenshot 1.3 | 68.0 MB | 45.7 MB | 9.4 MB |
| ShareX 22.5 | 236.9 MB | 128.7 MB | 516.7 MB |

All four use effectively no CPU while waiting. Squirrel's capture overlay appears 48 ms after you press the hotkey. See [`bench/`](bench/README.md) for the method, the caveats and how to run it yourself.

## Install

On Windows 10 or 11, download `SquirrelSetup-<version>.exe` from the [Releases page](https://github.com/SquirrelScreenshot/squirrel/releases) and run it. It installs for your user only, so it doesn't ask for admin rights, and it can start Squirrel when you sign in. Prefer no installer? Download the portable `squirrel.exe` instead.

The app isn't code-signed yet, so Windows SmartScreen may warn you. Choose **More info → Run anyway**. Each release lists SHA-256 checksums in `SHA256SUMS.txt`.

## Use

| Action | How |
|---|---|
| Capture | **Ctrl+Shift+S**, or **Capture** in the tray menu |
| Select | Drag. Release to finish. |
| Cancel | **Esc** or right-click |
| Delete your last upload | Tray menu → **Delete last upload** |

Every capture is saved to `Pictures\Squirrel` and copied to your clipboard as an image. Nothing leaves your PC unless you turn on uploading. Hover over the tray icon to see what happened with your last capture.

## Settings

Choose **Settings…** in the tray menu. Changes apply as soon as you click **Save**.

<p align="center"><img src="docs/settings.png" alt="Squirrel's settings window, with uploading turned on" width="440"></p>

- **Shortcut:** click it, then press the keys you want. Use Ctrl, Alt or Shift with a letter or number, or a function key on its own.
- **Save screenshots to:** the folder every capture is saved to.
- **Upload screenshots:** off by default. Turn it on to copy a shareable link instead of the image, then choose the **server**: the public Squirrel server, [your own](https://github.com/SquirrelScreenshot/squirrel-server), or `http://localhost:3000` for testing. **Upload key** is only for private servers that set `UPLOAD_KEY`.

The server must use `https://`. Plain `http://` is only accepted for `localhost`, so screenshots are never sent unencrypted over a network.

The settings window runs as its own small process only while it's open, so the tray app stays at about 13 MB of memory. Settings are stored in `%APPDATA%\Squirrel\settings.json`; set `SQUIRREL_CONFIG_DIR` to keep them somewhere else, for example next to a portable copy.

## Privacy

Uploading is off until you turn it on. Then Squirrel uploads only the area you select, and only to the server in your settings. The server removes hidden metadata from images. Each upload comes with a private delete token, stored in `%APPDATA%\Squirrel\history.json`. That token is the only way to delete the upload, so keep that file private.

## Build from source

Needs Rust and, for the installer, [NSIS](https://nsis.sourceforge.io).

```powershell
cargo run                      # run a debug build
cargo test
.\installer\build.ps1          # release build + target\installer\SquirrelSetup-<version>.exe
```

No Visual Studio build tools? Use the GNU toolchain with MinGW instead: `rustup toolchain install stable-x86_64-pc-windows-gnu`, then `.\installer\build.ps1 -Toolchain stable-x86_64-pc-windows-gnu`.

The logo is ASCII pixel art in `src/logo.rs`. After changing it, run `cargo run --example export_icons` to regenerate `assets/squirrel.ico`.

To release, bump `version` in `Cargo.toml`, commit, and push a matching tag such as `v0.2.0`. GitHub Actions builds the installer and publishes the release.

## License

MIT
