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

/// A bottle's "Engine" value is the built-in id, or the folder the user chose.
pub fn find(engines: &Path, value: &str) -> Option<Engine> {
    if value == BUILTIN.id {
        let dir = engines.join(value);
        let frameworks = dir.join("Frameworks");
        link_moltenvk(&frameworks);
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
