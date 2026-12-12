# Third-party notices

## Included in this repository

`shim/version_ptrfix.c`, `shim/version.def` and `shim/version.dll` come from
[unity6-wine-pointer-fix](https://github.com/FurkanDGN/unity6-wine-pointer-fix), MIT,
Copyright (c) 2026 Furkan Doğan, with one added function (`GetPointerDevices`).
Full licence: [shim/LICENSE-upstream](shim/LICENSE-upstream).

## Downloaded at run time (not included)

| Component | Licence |
|---|---|
| [Wine](https://www.winehq.org), built from CrossOver 24.0.7 sources by [Sikarugir](https://github.com/Sikarugir-App/Engines) | LGPL 2.1 or later |
| Support libraries from the [Sikarugir Template](https://github.com/Sikarugir-App/Template) | each library's own |
| [DXMT](https://github.com/3Shain/dxmt) | LGPL 2.1 or later |
| [MoltenVK](https://github.com/KhronosGroup/MoltenVK) | Apache 2.0 |

The Sikarugir repositories publish no licence file of their own.

After downloading, Switch changes two engine files on your Mac (`nsiproxy.so` and `winegstreamer.dll`)
and re-points the MoltenVK library link. The changes are in [`src/engine.rs`](src/engine.rs).

## Rust dependencies

Fetched by Cargo when you build; listed with versions in `Cargo.lock`. Run `cargo metadata` to see each
licence. Anyone who distributes a built binary must ship those licence texts with it.
