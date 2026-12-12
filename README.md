<p align="center"><img src="docs/icon.png" width="128" alt="Switch icon"></p>

# Switch

Run Windows programs and games on your Mac, without Windows and without a virtual machine.
Free and open source.

Switch is a small Rust + egui app that manages Wine "bottles": create one, install a Windows program
into it, double-click to run.

<p align="center">
<a href="https://github.com/Kiwiking1516/switch/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/Kiwiking1516/switch/actions/workflows/ci.yml/badge.svg"></a>
<img alt="Licence: MIT" src="https://img.shields.io/badge/licence-MIT-blue">
<img alt="Platform: macOS 14+, Apple Silicon" src="https://img.shields.io/badge/macOS%2014%2B-Apple%20Silicon-black">
</p>

**New here? Read the [user guide](docs/GUIDE.md).** Or jump to [Install](#install) and [Troubleshooting](#troubleshooting).

![Switch main window](docs/screenshot.png)

*Sample library with Windows games and programs; most have not been tried in Switch. Icons belong to their owners.*

> **Status: early (0.1.0).** Tested on one Apple Silicon Mac. Expect programs that don't run.

## Features

- Bottles for Windows XP to 11: create, rename, delete.
- Downloads its own Wine engine once, checked against a pinned SHA-256.
- Direct3D 10/11 drawn with Metal through DXMT; Vulkan through MoltenVK.
- One library for every bottle's programs, shown with their own icons, with the last one played on top.
- Light and dark, following the system.
- Right-click a program to browse its local files in Finder.
- Lists a bottle's programs from its Start Menu and Program Files; a bottle with Steam can show only Steam.
- Runs Windows Steam and the games you install with it.
- Fixes mouse input and the fullscreen button in Unity 6 games.
- Per-bottle graphics and MSync settings.

## Steam

Windows Steam runs inside a bottle, so games are bought, installed and started from there.

1. Download `SteamSetup.exe` from [Steam](https://store.steampowered.com/about/).
2. In a bottle, choose **Install Application into Bottle** and pick that file.
3. Sign in and install a game. **Show Only Steam** in the bottle's settings keeps the library to one icon.

## Requirements

- A Mac with Apple Silicon and macOS 14 or later (tested on macOS 26 only).
- Rosetta: `softwareupdate --install-rosetta`
- About 1 GB of disk for the engine (270 MB download), plus your programs.
- To build: Xcode command line tools and Rust 1.95 or later ([rustup.rs](https://rustup.rs)).

## Install

```bash
git clone https://github.com/Kiwiking1516/switch.git
```

```bash
cd switch && sh bundle.sh
```

This builds `Switch.app` into `/Applications`. To put it elsewhere: `sh bundle.sh ~/Desktop`.

The app is not signed or notarized by Apple. One you build yourself opens normally. A copy from
another Mac is blocked at first open: allow it in System Settings > Privacy & Security.

## First use

The [user guide](docs/GUIDE.md) walks through everything: bottles, installing programs and games,
Steam, settings and fixes.

1. Create a bottle (a self-contained Windows folder).
2. Accept the engine download.
3. Wait for "'<name>' is ready.", then use **Install Application into Bottle** or **Run Command**.

## Where things are

| What | Where |
|---|---|
| Bottles and engine | `~/Library/Application Support/Switch/` |
| Downloads | the engine and support libraries from [Sikarugir](https://github.com/Sikarugir-App)'s GitHub releases |

Switch also repairs two files in the engine it downloaded (the network connection list and the video
reader) and re-points one Vulkan library link. An engine folder you choose yourself is left alone.

Switch has no accounts and no analytics. Programs you run inside it can use the network like any other.

## Uninstall

Delete `Switch.app` and `~/Library/Application Support/Switch/`. Deleting that folder deletes everything
installed in your bottles, including saved games.

## Known limits

- No Direct3D 12, anti-cheat or kernel drivers.
- No catalogue of one-click installers.
- D3DMetal, DXVK and DLSS are greyed out; High Resolution has no visible effect yet.
- An edited bottle description can be lost.
- Not yet tried: a Mac without Rosetta, or one that never had another Wine app. Intel Macs are not supported.

## Troubleshooting

- **A game's window can't be moved:** set the game itself to windowed mode.
- **A game runs hot or stutters:** cap its frame rate and lower its quality settings.
- **Clicks do nothing in a Unity game:** see below.
- **A program does nothing:** run it again with **Run Command** and read the message Switch shows.

## Unity 6 games

Games built on Unity 6's new Input System read the mouse only as Windows "pointer" messages, which the
Wine engine here (Wine 9 based) does not provide, so clicks did nothing (the game's `Player.log` shows
`EnableMouseInPointer failed ... Call not implemented.`). Switch puts a small `version.dll` (`shim/`)
next to any `UnityPlayer.dll` that asks for `EnableMouseInPointer`, and loads it with the override
`version=n,b`. It does this before each start and every few seconds while Switch is open, so games
that Steam installs and starts itself get it too. It never replaces a `version.dll` that belongs to
the game. Deleting the added file only lasts until the next check.

The same DLL gives the game's titled window a resizable frame, so the macOS green fullscreen button works.

## Vulkan games (Godot and others)

The engine download links `libMoltenVK.dylib` to the Vulkan loader, so Vulkan finds no driver and games
fall back to OpenGL, where some effects don't draw. Switch re-points that link to the real driver.

## Development

```bash
cargo run --release -- --self-test
```

| Path | What |
|---|---|
| `src/main.rs` | window, bottles, settings, self-test |
| `src/engine.rs` | engine download and launch environment |
| `src/unity.rs` | installs the Unity fix |
| `shim/` | source and built copy of `version.dll`; rebuild with `brew install mingw-w64 && sh shim/build.sh` |
| `bundle.sh` | builds the app bundle |

## Contributing and security

See [CONTRIBUTING.md](CONTRIBUTING.md) and [SECURITY.md](SECURITY.md). Changes are in [CHANGELOG.md](CHANGELOG.md).

## Credits and licence

Switch is [MIT](LICENSE) licensed. It stands on Wine, Sikarugir's engine builds, DXMT, MoltenVK and
unity6-wine-pointer-fix; see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

Not affiliated with or endorsed by CodeWeavers, Microsoft, Apple, Nintendo, Valve or any game publisher.
Steam is a trademark of Valve. All trademarks and game art belong to their owners.
