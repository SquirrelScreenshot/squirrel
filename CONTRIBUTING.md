# Contributing to Squirrel

Thanks for helping. Bug reports, ideas and pull requests are all welcome.

## Before you start

For anything bigger than a small fix, open an issue first so we can agree on the approach. Squirrel aims to stay small and fast, so features need to earn their place.

## Set up

You need Windows, Rust, and for the installer [NSIS](https://nsis.sourceforge.io).

```powershell
cargo run          # run a debug build (it has a console window for log output)
cargo test
```

No Visual Studio build tools? See "Build from source" in the README for the GNU toolchain.

## Checks

CI runs all of these on every pull request. Please run the first three before you push:

| Check | Command |
|---|---|
| Formatting | `cargo fmt --check` |
| Lint | `cargo clippy --all-targets -- -D warnings` |
| Unit tests | `cargo test` |
| Upload end to end, against a real server | start a [squirrel-server](https://github.com/SquirrelScreenshot/squirrel-server) on port 3000, then set `SQUIRREL_TEST_SERVER=http://localhost:3000` and run `cargo test -- --ignored` |
| Installer | `.\installer\build.ps1`, then `.\installer\test.ps1` (on a machine without Squirrel installed: it installs and uninstalls) |

## Pull requests

- Keep each pull request to one change.
- Match the code around you: comments explain why, not what.
- New logic gets a test.
- Never commit screenshots of your own screen, settings files or `history.json`.

By contributing, you agree that your work is released under the MIT license.
