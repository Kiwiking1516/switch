# How to use Switch

Switch runs Windows programs and games on your Mac. You keep them in **bottles**: each bottle is its
own small Windows setup with its own `C:` drive. Programs in one bottle don't see the settings of
another, so a broken install can be deleted without touching the rest.

```mermaid
flowchart LR
    A[Install Switch] --> B[Download the engine once] --> C[Create a bottle] --> D[Install a program] --> E[Double-click to run]
```

- [Before you start](#before-you-start)
- [Install Switch](#install-switch)
- [First start](#first-start)
- [Create a bottle](#create-a-bottle)
- [Install a program](#install-a-program)
- [Install Steam and games](#install-steam-and-games)
- [Run and manage programs](#run-and-manage-programs)
- [Bottle settings](#bottle-settings)
- [Your files](#your-files)
- [When something doesn't work](#when-something-doesnt-work)

## Before you start

You need a Mac with Apple Silicon (M1 or newer), macOS 14 or later, and about 1 GB of free space plus
the size of your programs. Intel Macs are not supported.

## Install Switch

There is no ready-made download yet, so you build the app once. Open **Terminal** and run these one
at a time.

Apple's command line tools (includes `git`):

```bash
xcode-select --install
```

Rosetta, which lets Windows programs run on Apple Silicon:

```bash
softwareupdate --install-rosetta
```

Rust 1.95 or later: follow [rustup.rs](https://rustup.rs), then open a new Terminal window.

Get Switch:

```bash
git clone https://github.com/Kiwiking1516/switch-mac.git
```

Build it into your Applications folder:

```bash
cd switch-mac && sh bundle.sh
```

Open **Switch** from Applications.

To update later, run this inside the `switch-mac` folder:

```bash
git pull && sh bundle.sh
```

## First start

Switch asks for a **Windows engine** (Wine, the software that actually runs Windows programs).

- **Download** fetches it for you (about 270 MB). This is the usual choice.
- **Choose a Folder…** is for a Wine folder you already have.

If you pressed **Cancel**, use **Engine missing: set up…** at the bottom left.

## Create a bottle

1. Click **New bottle** in the sidebar.
2. Give it a name, for example "Games" or "Tools".
3. Keep **Windows 10** unless a program asks for another version.
4. Click **Create** and wait for "'<name>' is ready." at the bottom left (about a minute).

One bottle for Steam and games and one for other programs is a good start.

To rename a bottle, double-click it in the sidebar. To delete it, right-click it and choose
**Delete Bottle…**. **Deleting a bottle erases every program and file in it, including saved games.**

## Install a program

Windows programs come in two forms.

### With an installer (`.exe` or `.msi`)

1. Download the installer in your Mac's browser, from the program's own website.
2. In Switch, click **Install program** (top right). If it asks, pick the bottle.
3. Choose the downloaded file and click through the Windows installer as you would on Windows.

The program appears in your library a few seconds after it is installed.

### Without an installer (portable programs)

1. Unzip the download.
2. Select the bottle, click **Settings**, then **Open C: Drive**.
3. Copy the program's folder into **Program Files**. It then appears in the library.

To start a program once without adding it, use **Settings > Run Command** and pick the `.exe`.

## Install Steam and games

Windows Steam runs inside a bottle, and you buy, install and start games from there.

1. Download `SteamSetup.exe` from [Steam](https://store.steampowered.com/about/) (the Windows version).
2. Click **Install program**, pick your games bottle and choose `SteamSetup.exe`.
3. Start **Steam** from the library and wait while it updates itself.
4. Sign in with your Steam account.
5. Install a game from your Steam library and press **Play** in Steam.

Tips:

- Start Steam games from inside Steam. Many of them close at once when Steam isn't running.
- **Settings > Show Only Steam** keeps the library to the one Steam icon.
- Not every game runs. Games with anti-cheat or that need DirectX 12 won't. See
  [what to expect](../README.md#popular-games-what-to-expect).

Games from other stores, or old discs, install like any other program.

## Run and manage programs

| To | Do this |
|---|---|
| Start a program | Double-click its icon, or right-click and choose **Play** |
| Start the last one again | **Play** under "Jump back in" |
| See its files in Finder | Right-click > **Browse Local Files** |
| Find one | Type in **Search** |
| See what you started | **Running** in the sidebar |
| Close everything in a bottle | **Settings > Quit All Applications** |
| Uninstall a program | **Settings > Run Command**, then open `windows/system32/uninstaller.exe` |

The library lists what is in a bottle's Windows Start Menu and `Program Files` folders.

## Bottle settings

Select a bottle and click **Settings**. You rarely need to change anything.

| Setting | What it does |
|---|---|
| Graphics | **Automatic** is right for most programs. Try **Wine** or **DXMT** if a game shows wrong or no graphics |
| MSync | Can make some games smoother; a few programs misbehave with it |
| Show Only Steam | Lists only Steam in this bottle |
| High Resolution Mode | Has no visible effect yet |
| Wine Configuration, Task Manager, Registry Editor, Simulate Reboot | The Windows tools for this bottle |

D3DMetal, DXVK and DLSS are greyed out: they are not available yet.

## Your files

- Everything lives in `~/Library/Application Support/Switch/`.
- Windows programs see your Mac's files as drive **Z:**, so you can open and save documents there.
  This also means a program can read your files: only run programs you trust.

To remove Switch, delete `Switch.app` and that folder. This also deletes everything in your bottles.

## When something doesn't work

| Problem | Try this |
|---|---|
| "closed right away with an error" | Start it again, then try another **Graphics** setting, or a fresh bottle |
| Nothing happens | Wait a minute on the first start; then **Settings > Quit All Applications** and start again |
| A black window that stays | **Quit All Applications** and start again. Switch already repairs one known video crash |
| Steam shows "Unexpected Transport Error (0x3008)" | Close Switch and open it again, which repairs the engine |
| A game's window can't be moved | Set the game to windowed mode in its own options |
| A game runs hot or stutters | Cap its frame rate and lower its quality settings |

Switch is early software, tested on one Mac. Some programs will not run. If you report a problem on
[GitHub](https://github.com/Kiwiking1516/switch-mac/issues), include your Mac model, macOS version,
the program and the message Switch showed.
