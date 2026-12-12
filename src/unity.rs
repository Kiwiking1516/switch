// Unity 6 games read the mouse only as Windows "pointer" messages, and the Wine this app downloads
// doesn't supply them, so clicks do nothing. shim/version.dll (MIT, see shim/LICENSE-upstream) adds them.
// It is placed next to a game's UnityPlayer.dll, and only when that file asks for EnableMouseInPointer;
// Engine::env sets the override that makes Wine load it. Delete the game's version.dll to undo.
// The shim also gives the game's titled window a resizable frame, which Wine's macOS driver needs
// before it offers fullscreen (the green button); Unity's windowed mode has none.

use std::fs;
use std::path::Path;

const SHIM: &[u8] = include_bytes!("../shim/version.dll");
const ASKS_FOR: &[u8] = b"EnableMouseInPointer";
/// Text inside every build of the shim, so an older copy of it can be told from a game's own version.dll.
const OURS: &[u8] = b"unity6_ptrfix";

/// Steam's own library nests a game five folders below "Program Files (x86)".
const DEPTH: u32 = 5;

/// Returns how many games got the shim.
pub fn fix_games(drive_c: &Path) -> usize {
    ["Program Files", "Program Files (x86)"].iter().map(|r| walk(&drive_c.join(r), DEPTH)).sum()
}

fn walk(dir: &Path, depth: u32) -> usize {
    let Ok(rd) = fs::read_dir(dir) else { return 0 };
    let mut n = 0;
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if depth > 0 {
                n += walk(&p, depth - 1);
            }
        } else if p.file_name().is_some_and(|f| f.eq_ignore_ascii_case("UnityPlayer.dll")) {
            n += usize::from(install(&p));
        }
    }
    n
}

fn contains(bytes: &[u8], needle: &[u8]) -> bool {
    bytes.windows(needle.len()).any(|w| w == needle)
}

/// Adds the shim, or brings an older copy of it up to date. Never replaces any other version.dll
/// (the game's own). Returns true when a file was written.
fn install(player: &Path) -> bool {
    let Some(target) = player.parent().map(|d| d.join("version.dll")) else { return false };
    if target.symlink_metadata().is_ok() {
        return fs::read(&target).is_ok_and(|old| old != SHIM && contains(&old, OURS)) && fs::write(&target, SHIM).is_ok();
    }
    fs::read(player).is_ok_and(|b| contains(&b, ASKS_FOR)) && fs::write(target, SHIM).is_ok()
}
