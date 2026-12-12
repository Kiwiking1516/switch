<p align="center"><img src="docs/icon.png" width="128" alt="Switch icon"></p>

# Switch

Run Windows programs and games on your Mac, without Windows and without a virtual machine.
Free and open source.

Switch is a small Rust + egui app that manages Wine "bottles": create one, install a Windows program
into it, double-click to run.

**New here? Read the [user guide](docs/GUIDE.md).**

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

The Wine engine hides the Mac's network connections from Windows programs, which made Steam stop with
"Unexpected Transport Error (0x3008)". Switch repairs this by itself.

### Tested

<table><tr>
<td width="33%" align="center"><a href="https://store.steampowered.com/app/5586490/"><img src="https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/5586490/3bec286a0d2318cdc80d6b6dc2bd9ac4cdaff37e/header.jpg" width="260" alt="Untangle The Internet (demo)"></a><br><b>Untangle The Internet (demo)</b><br><sub>Installed from Steam; mouse and keyboard work</sub></td>
</tr></table>

### Popular games: what to expect

Picked from Steam's most-played list on 12 December 2026. **None of the games below has been tried with
Switch.** The notes come from each game's Steam requirements and, for anti-cheat, from
[Are We Anti-Cheat Yet?](https://areweanticheatyet.com/), which tracks Linux.

**Windows only, might run**

<table><tr>
<td width="33%" align="center"><a href="https://store.steampowered.com/app/730/"><img src="https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/730/162664aa5da85f418105350c5d67ca565f6c3713/header.jpg" width="260" alt="Counter-Strike 2"></a><br><b>Counter-Strike 2</b><br><sub>DirectX 11. Online, protected by VAC</sub></td>
<td width="33%" align="center"><a href="https://store.steampowered.com/app/230410/"><img src="https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/230410/5d14c0d5b8f09af3b7ee5f84aea51c1e0a357076/header.jpg" width="260" alt="Warframe"></a><br><b>Warframe</b><br><sub>DirectX 11</sub></td>
<td width="33%" align="center"><a href="https://store.steampowered.com/app/440/"><img src="https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/440/header.jpg" width="260" alt="Team Fortress 2"></a><br><b>Team Fortress 2</b><br><sub>Online, protected by VAC</sub></td>
</tr></table>

**Will not run:** Switch has no anti-cheat support and no DirectX 12.

<table><tr>
<td width="33%" align="center"><a href="https://store.steampowered.com/app/578080/"><img src="https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/578080/841ea38bc58cabb70aef65365cf50bc2d79329d9/header.jpg" width="260" alt="PUBG: Battlegrounds"></a><br><b>PUBG: Battlegrounds</b><br><sub>Anti-cheat</sub></td>
<td width="33%" align="center"><a href="https://store.steampowered.com/app/1172470/"><img src="https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/1172470/4219c147f1e094297c726d537518babba7f3ae2d/header.jpg" width="260" alt="Apex Legends"></a><br><b>Apex Legends</b><br><sub>Anti-cheat and DirectX 12</sub></td>
<td width="33%" align="center"><a href="https://store.steampowered.com/app/359550/"><img src="https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/359550/115300433a2281080a7227de8b09e1e120b33c40/header_alt_assets_29.jpg" width="260" alt="Rainbow Six Siege"></a><br><b>Rainbow Six Siege</b><br><sub>Anti-cheat and DirectX 12</sub></td>
</tr></table>

**No need for Switch:** use Steam for Mac.

<table><tr>
<td width="33%" align="center"><a href="https://store.steampowered.com/app/570/"><img src="https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/570/header.jpg" width="260" alt="Dota 2"></a><br><b>Dota 2</b><br><sub>Has a Mac version</sub></td>
<td width="33%" align="center"><a href="https://store.steampowered.com/app/413150/"><img src="https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/413150/header.jpg" width="260" alt="Stardew Valley"></a><br><b>Stardew Valley</b><br><sub>Has a Mac version</sub></td>
<td width="33%" align="center"><a href="https://store.steampowered.com/app/1030300/"><img src="https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/1030300/825cc71ed73a41c2c172be2ed8c4d970838a4720/header.jpg" width="260" alt="Hollow Knight: Silksong"></a><br><b>Hollow Knight: Silksong</b><br><sub>Has a Mac version</sub></td>
</tr></table>

<sub>Game art is loaded from Steam's store and belongs to each game's publisher.</sub>

## Requirements

- A Mac with Apple Silicon and macOS 14 or later (tested on macOS 26 only).
- Rosetta: `softwareupdate --install-rosetta`
- About 1 GB of disk for the engine (270 MB download), plus your programs.
- To build: Xcode command line tools and Rust 1.95 or later ([rustup.rs](https://rustup.rs)).

## Install

```bash
git clone https://github.com/Kiwiking1516/switch-mac.git
```

```bash
cd switch-mac && sh bundle.sh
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

To uninstall, delete `Switch.app` and that folder. Deleting the folder deletes everything installed
in your bottles, including saved games.

Switch has no accounts and no analytics. Programs you run inside it can use the network like any other.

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
