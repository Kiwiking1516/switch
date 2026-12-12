# Changelog

## 0.1.1 (2026-12-12)

### Fixed
- A game that opens the microphone (voice chat) no longer freezes: Switch now declares that it uses the microphone, so macOS can ask you for permission.

## 0.1.0 (2026-12-12)

First public version.

### Added
- Bottles for Windows XP to 11; install and run Windows programs.
- Library of all programs with their real icons, a Running view, light and dark appearance.
- Right-click a program: Play or Browse Local Files.
- Repairs the engine's list of network connections, so Windows Steam opens instead of showing "Unexpected Transport Error (0x3008)".
- Repairs how the engine measures in-memory videos, so games such as Call of Juarez Gunslinger no longer crash to a black screen at the intro.
- Steam's games appear in the library; its internal helper programs no longer do.
- A bottle can show only Steam in the library (bottle settings, "Show Only Steam").
- Own Wine engine, downloaded on first use and checked against a pinned SHA-256.
- Direct3D 10/11 on Metal (DXMT) and Vulkan (MoltenVK).
- Unity 6 mouse and fullscreen fix, also for games Steam installs while Switch is open.
