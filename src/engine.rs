// The Windows engine (Wine) the bottles run on: download, check, install, find.
// Nothing is bundled. Both archives come from their publisher on first use:
//   Wine build:        https://github.com/Sikarugir-App/Engines  (Wine is LGPL)
//   support libraries and DXMT: https://github.com/Sikarugir-App/Template
// DXMT (LGPL) draws Direct3D 10/11 with Metal: https://github.com/3Shain/dxmt

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::Duration;

pub struct Download {
    pub url: &'static str,
    pub sha256: &'static str,
    pub bytes: u64,
    /// Folders to take out of the archive, and the name each gets in the engine folder.
    pub take: &'static [(&'static str, &'static str)],
}

pub struct Builtin {
    pub id: &'static str,
    pub label: &'static str,
    pub parts: [Download; 2],
}

pub const BUILTIN: Builtin = Builtin {
    id: "sikarugir-cx-24.0.7",
    label: "Wine (CrossOver 24.0.7 sources, Sikarugir build)",
    parts: [
        Download {
            url: "https://github.com/Sikarugir-App/Engines/releases/download/v1.0/WS12WineCX24.0.7_7.tar.xz",
            sha256: "203f9e9fd6c2cc77e6525d798a434ced326145db34a356355e05659d3445fd1c",
            bytes: 172_348_356,
            take: &[("wswine.bundle", "wine")],
        },
        Download {
            url: "https://github.com/Sikarugir-App/Template/releases/download/v1.0/Template-1.0.27.tar.xz",
            sha256: "dd0778f7b553d63df9b0f4e2cda3f3c6c005aabb75588c84d604afe80cdedbb9",
            bytes: 96_161_660,
            take: &[("Template-1.0.27.app/Contents/Frameworks", "Frameworks"), ("Template-1.0.27.app/Contents/SharedSupport/renderer/dxmt", "dxmt")],
        },
    ],
};

/// A Wine install that is ready to start programs.
#[derive(Clone)]
pub struct Engine {
    pub wine: PathBuf,
    pub server: PathBuf,
    /// Support libraries; only our downloaded engine has them.
    pub frameworks: Option<PathBuf>,
    pub dxmt: Option<PathBuf>,
    pub msync: bool,
}

impl Engine {
    /// `dir` holds bin/wine (or wine64) and bin/wineserver.
    fn at(dir: &Path, frameworks: Option<PathBuf>) -> Option<Engine> {
        let bin = dir.join("bin");
        let wine = ["wine", "wine64"].iter().map(|n| bin.join(n)).find(|p| p.is_file())?;
        let server = bin.join("wineserver");
        let bytes = fs::read(&server).ok()?;
        let msync = bytes.windows(9).any(|w| w == b"WINEMSYNC");
        let dxmt = frameworks.as_ref().and_then(|f| f.parent()).map(|d| d.join("dxmt/wine")).filter(|d| d.is_dir());
        Some(Engine { wine, server, frameworks, dxmt, msync })
    }

    /// Everything Wine needs, so nothing has to come from Homebrew or another app.
    pub fn env(&self, prefix: &Path, msync_wanted: bool, dxmt_wanted: bool) -> Vec<(&'static str, String)> {
        let s = |p: &Path| p.to_string_lossy().into_owned();
        let bin = self.wine.parent().unwrap_or(Path::new("/"));
        let mut e = vec![
            ("WINEPREFIX", s(prefix)),
            ("WINELOADER", s(&self.wine)),
            ("WINESERVER", s(&self.server)),
            ("PATH", format!("{}:/usr/bin:/bin:/usr/sbin:/sbin", s(bin))),
            ("DOTNET_EnableWriteXorExecute", "0".into()),
        ];
        // Wine's own logging is very chatty (tens of MB a minute in games) and slows programs down.
        e.push(("WINEDEBUG", "-all".into()));
        let mut overrides = vec![];
        if let Some(d) = self.dxmt.as_ref().filter(|_| dxmt_wanted) {
            e.push(("WINEDLLPATH_PREPEND", s(d)));
            overrides.push("dxgi,d3d11,d3d10core=b");
        }
        // Only a game with the Unity 6 mouse shim next to it (see unity.rs) has a version.dll to load.
        if self.frameworks.is_some() {
            overrides.push("version=n,b");
        }
        if !overrides.is_empty() {
            e.push(("WINEDLLOVERRIDES", overrides.join(";")));
        }
        if self.msync {
            e.push(("WINEMSYNC", if msync_wanted { "1" } else { "0" }.into()));
        }
        if let Some(f) = &self.frameworks {
            let gst = f.join("GStreamer.framework/Versions/Current");
            let wine_lib = bin.join("../lib");
            e.push(("DYLD_FALLBACK_LIBRARY_PATH", format!("{}:{}:{}:/usr/lib", s(f), s(&wine_lib), s(&gst.join("lib")))));
            e.push(("GST_PLUGIN_SYSTEM_PATH_1_0", s(&gst.join("lib/gstreamer-1.0"))));
            e.push(("GST_PLUGIN_SCANNER_1_0", s(&gst.join("libexec/gstreamer-1.0/gst-plugin-scanner"))));
        }
        e
    }
}

/// Wine loads Vulkan by the name libMoltenVK.dylib. The archive links that name to the Vulkan loader,
/// which finds no driver, so Vulkan fails to start. Point it at the MoltenVK shipped next to it.
pub fn link_moltenvk(frameworks: &Path) {
    let link = frameworks.join("libMoltenVK.dylib");
    let to_loader = fs::read_link(&link).is_ok_and(|t| t.to_string_lossy().starts_with("libvulkan"));
    if to_loader && frameworks.join("libMVK.dylib").is_file() && fs::remove_file(&link).is_ok() {
        let _ = std::os::unix::fs::symlink("libMVK.dylib", &link);
    }
}

/// The engine's nsiproxy asks macOS for the TCP and UDP connection lists without saying how much room
/// it has for the request number, so macOS refuses and every Windows program sees no connections. Steam
/// then rejects its own window ("Unexpected Transport Error 0x3008"). This fills in the size first.
/// Returns how many places changed; a build of the file that looks different is left alone.
pub fn size_netstat_requests(file: &mut [u8]) -> usize {
    let mut changed = 0;
    for at in 0..file.len().saturating_sub(30) {
        let f: [u8; 31] = file[at..at + 31].try_into().unwrap_or([0; 31]);
        // push rbp; mov rbp,rsp; lea rdi,[name]; lea rsi,[number]; lea rdx,[size]; pop rbp; jmp sysctlnametomib
        if f[..7] != [0x55, 0x48, 0x89, 0xe5, 0x48, 0x8d, 0x3d] || f[11..14] != [0x48, 0x8d, 0x35] || f[18..21] != [0x48, 0x8d, 0x15] || f[25..27] != [0x5d, 0xe9] {
            continue;
        }
        let offset = |i: usize| i32::from_le_bytes([f[i], f[i + 1], f[i + 2], f[i + 3]]);
        let name = file.get((at + 11).wrapping_add_signed(offset(7) as isize)..).unwrap_or_default();
        if !name.starts_with(b"net.inet.tcp.pcblist64\0") && !name.starts_with(b"net.inet.udp.pcblist64\0") {
            continue;
        }
        // Drop the unneeded stack frame to make room, and re-aim each instruction from its new place.
        let mut new = [0x90u8; 31];
        for (to, from) in [(0, 4), (7, 11), (14, 18)] {
            new[to..to + 3].copy_from_slice(&f[from..from + 3]);
            new[to + 3..to + 7].copy_from_slice(&(offset(from + 3) + 4).to_le_bytes());
        }
        new[21..25].copy_from_slice(&[0xc6, 0x02, 0x0c, 0xe9]); // mov byte [rdx], CTL_MAXNAME; jmp
        new[25..29].copy_from_slice(&(offset(27) + 2).to_le_bytes());
        file[at..at + 31].copy_from_slice(&new);
        changed += 1;
    }
    changed
}

/// Apply `size_netstat_requests` to an installed engine.
pub fn fix_netstat(wine: &Path) {
    // macOS refuses changed code under its old signature, so the copy is signed again.
    patch(&wine.join("lib/wine/x86_64-unix/nsiproxy.so"), size_netstat_requests, |new| {
        Command::new("/usr/bin/codesign").args(["--force", "--sign", "-"]).arg(new).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
    });
}

/// Apply `size_stream_requests` to an installed engine.
pub fn fix_video_size(wine: &Path) {
    patch(&wine.join("lib/wine/i386-windows/winegstreamer.dll"), size_stream_requests, |_| true);
}

/// Change a copy of an engine file and swap it in, so a running engine keeps the old one.
fn patch(file: &Path, change: fn(&mut [u8]) -> usize, finish: fn(&Path) -> bool) {
    let Ok(mut bytes) = fs::read(file) else { return };
    if change(&mut bytes) == 0 {
        return;
    }
    let new = file.with_extension("new");
    let ready = fs::copy(file, &new).is_ok() && fs::write(&new, &bytes).is_ok() && finish(&new);
    let _ = if ready { fs::rename(&new, file) } else { fs::remove_file(&new) };
}

/// Some games keep a video in memory and answer "how big is it?" with success and no size. Wine's
/// video reader then takes leftover memory for the size, reads past the end, and the game dies on a
/// black screen (Call of Juarez Gunslinger). This asks by seeking to the end instead.
/// Returns how many places changed; a build of the file that looks different is left alone.
pub fn size_stream_requests(file: &mut [u8]) -> usize {
    // IStream_Stat(stream, &stat, STATFLAG_NONAME) in the 32-bit winegstreamer.dll; `stat` sits at [ebp+at_stat]
    const BEFORE: [u8; 12] = [0x8b, 0x06, 0xc7, 0x44, 0x24, 0x08, 1, 0, 0, 0, 0x8d, 0x55];
    const AFTER: [u8; 13] = [0x89, 0x34, 0x24, 0x89, 0x54, 0x24, 0x04, 0xff, 0x50, 0x30, 0x83, 0xec, 0x0c];
    let mut changed = 0;
    for at in 0..file.len().saturating_sub(25) {
        if file[at..at + 12] != BEFORE || file[at + 13..at + 26] != AFTER {
            continue;
        }
        let at_size = file[at + 12].wrapping_add(8); // stat.cbSize
        // Seek(stream, 0, STREAM_SEEK_END, &stat.cbSize): lea edx; push edx, 2, 0, 0, esi; call [vtable+0x14]
        let seek = [0x8d, 0x55, at_size, 0x52, 0x6a, 0x02, 0x6a, 0x00, 0x6a, 0x00, 0x56, 0x8b, 0x06, 0xff, 0x50, 0x14];
        file[at..at + 16].copy_from_slice(&seek);
        file[at + 16..at + 26].fill(0x90);
        changed += 1;
    }
    changed
}

/// A bottle's "Engine" value is the built-in id, or the folder the user chose.
pub fn find(engines: &Path, value: &str) -> Option<Engine> {
    if value == BUILTIN.id {
        let dir = engines.join(value);
        let frameworks = dir.join("Frameworks");
        link_moltenvk(&frameworks);
        fix_netstat(&dir.join("wine"));
        fix_video_size(&dir.join("wine"));
        (frameworks.is_dir() && dir.join("dxmt").is_dir()).then(|| Engine::at(&dir.join("wine"), Some(frameworks)))?
    } else if Path::new(value).is_absolute() {
        Engine::at(Path::new(value), None)
    } else {
        None
    }
}

/// Engines are Intel programs, so Apple Silicon Macs need Rosetta (free, from Apple).
pub fn rosetta_missing() -> bool {
    static MISSING: OnceLock<bool> = OnceLock::new();
    *MISSING.get_or_init(|| cfg!(target_arch = "aarch64") && !Command::new("/usr/bin/arch").args(["-x86_64", "/usr/bin/true"]).stderr(Stdio::null()).status().is_ok_and(|s| s.success()))
}

pub fn verify(file: &Path, sha256: &str) -> Result<(), String> {
    let out = Command::new("/usr/bin/shasum").args(["-a", "256"]).arg(file).output().map_err(|e| e.to_string())?;
    if String::from_utf8_lossy(&out.stdout).split_whitespace().next() == Some(sha256) {
        Ok(())
    } else {
        Err("The downloaded file doesn't match its expected checksum, so it was not installed.".into())
    }
}

/// Downloads and unpacks into `<id>.partial`, and only renames it into place once Wine answers.
// ponytail: no cancel button; quitting mid-download leaves a .partial folder that the next try removes.
pub fn install(engines: &Path, progress: &dyn Fn(String)) -> Result<(), String> {
    let fail = |what: &str, e: std::io::Error| format!("{what}: {e}");
    let partial = engines.join(format!("{}.partial", BUILTIN.id));
    let done = engines.join(BUILTIN.id);
    let _ = fs::remove_dir_all(&partial);
    fs::create_dir_all(&partial).map_err(|e| fail("Couldn't create the engine folder", e))?;
    for (i, part) in BUILTIN.parts.iter().enumerate() {
        let step = format!("({} of {})", i + 1, BUILTIN.parts.len());
        let archive = partial.join("download.tar.xz");
        let mut curl = Command::new("/usr/bin/curl")
            .args(["--fail", "--location", "--silent", "--proto", "=https", "--output"])
            .arg(&archive)
            .arg(part.url)
            .spawn()
            .map_err(|e| fail("Couldn't start the download", e))?;
        let status = loop {
            if let Some(s) = curl.try_wait().map_err(|e| fail("Download failed", e))? {
                break s;
            }
            let got = fs::metadata(&archive).map_or(0, |m| m.len());
            progress(format!("Downloading engine {step}: {} of {} MB", got / 1_000_000, part.bytes / 1_000_000));
            std::thread::sleep(Duration::from_millis(500));
        };
        if !status.success() {
            return Err("The download failed. Check your internet connection and try again.".into());
        }
        progress(format!("Checking and unpacking {step}…"));
        verify(&archive, part.sha256)?;
        let tar = Command::new("/usr/bin/tar").arg("-xf").arg(&archive).arg("-C").arg(&partial).args(part.take.iter().map(|t| t.0)).status();
        if !tar.is_ok_and(|s| s.success()) {
            return Err("Couldn't unpack the engine. Is there enough free disk space?".into());
        }
        for (member, into) in part.take {
            fs::rename(partial.join(member), partial.join(into)).map_err(|e| fail("Couldn't unpack the engine", e))?;
        }
        let _ = fs::remove_file(&archive);
    }
    let _ = fs::remove_dir_all(partial.join("Template-1.0.27.app"));
    let engine = Engine::at(&partial.join("wine"), Some(partial.join("Frameworks"))).ok_or("The engine archive is missing Wine.")?;
    let ok = Command::new(&engine.wine).arg("--version").envs(engine.env(&partial.join("no-prefix"), false, false)).status();
    if !ok.is_ok_and(|s| s.success()) {
        return Err("The engine was downloaded but doesn't start on this Mac.".into());
    }
    let _ = fs::remove_dir_all(&done);
    fs::rename(&partial, &done).map_err(|e| fail("Couldn't finish installing the engine", e))
}
