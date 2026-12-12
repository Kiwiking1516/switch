// A bottle manager: separate Windows setups ("bottles"), their programs and settings.

mod engine;
mod unity;

use eframe::egui::{self, Color32, CornerRadius, RichText, Sense, Stroke, Vec2};
use std::cmp::Ordering;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

// Bottle types in the original's sort order (_get_template_key: order, name, id).
// 32-bit = id not ending in "_64" (template_list), hidden unless Enable32BitBottles.
const TEMPLATES: [(&str, &str); 13] = [
    ("win98", "Windows 98 (deprecated)"),
    ("win2000", "Windows 2000 (deprecated)"),
    ("winxp", "Windows XP 32-bit (deprecated)"),
    ("winxp_64", "Windows XP"),
    ("winvista", "Windows Vista 32-bit (deprecated)"),
    ("winvista_64", "Windows Vista"),
    ("win7", "Windows 7 32-bit (deprecated)"),
    ("win7_64", "Windows 7"),
    ("win8", "Windows 8 32-bit (deprecated)"),
    ("win8_64", "Windows 8"),
    ("win10", "Windows 10 32-bit (deprecated)"),
    ("win10_64", "Windows 10"),
    ("win11_64", "Windows 11"),
];
const DEFAULT_TEMPLATE: &str = "win10_64";
const ENABLE_32BIT_BOTTLES: bool = false;
const SUGGESTED_NAME: &str = "New Bottle";
const RESERVED_NAMES: [&str; 5] = ["default", "icons", "installers", "logs", "tie"];
const PROHIBITED_CHARS: &str = "\\/*?:|<>\"'{}";
// (label, CX_GRAPHICS_BACKEND value)
const BACKENDS: [(&str, &str); 5] = [("Automatic", ""), ("D3DMetal", "d3dmetal"), ("DXMT", "dxmt"), ("DXVK", "dxvk"), ("Wine", "wined3d")];
const LOGPIXELS_DEFAULT: u32 = 96;
const HIGHRES_MIN_DPI: u32 = 110;
const METAL_MIN_MACOS: u32 = 14;
const METALFX_MIN_MACOS: u32 = 16;
const CONTROL_PANELS: [(&str, &str); 4] = [
    ("Wine Configuration", "winecfg"),
    ("Task Manager", "taskmgr"),
    ("Registry Editor", "regedit"),
    ("Simulate Reboot", "wineboot"),
];
const MSYNC_WARNING: &str = "Note: a few programs misbehave with MSync on.";
const HIGHRES_WARNING: &str = "Note: many programs draw wrongly in high resolution.";
const NO_RETINA_NOTE: &str = "No Retina display found, so high resolution would only look blurry here.";
const REBOOT_TEXT: &str = "The bottle restarts to apply this, which closes the programs running in it. Continue?";
const WIN_W: f32 = 1100.0;
const WIN_H: f32 = 680.0;
// Folders Wine creates itself; their programs are placeholders, not things the user installed.
const WINE_EXTRAS: [&str; 3] = ["Internet Explorer", "Windows Media Player", "Windows NT"];
const QUICK_EXIT: Duration = Duration::from_secs(20);
const RESCAN_EVERY: Duration = Duration::from_secs(2);

const ACCENT: Color32 = Color32::from_rgb(0, 122, 255);
const SIDEBAR_BG: Color32 = Color32::from_rgb(236, 236, 238);
const HEADER_GRAY: Color32 = Color32::from_rgb(134, 134, 139);
const RED: Color32 = Color32::from_rgb(200, 40, 30);

fn template_name(id: &str) -> &str {
    TEMPLATES.iter().find(|t| t.0 == id).map_or("Unknown", |t| t.1)
}

fn backend_label(value: &str) -> &'static str {
    BACKENDS.iter().find(|b| b.1 == value).map_or(BACKENDS[0].0, |b| b.0)
}

// ---------- names (cxutils.pyc / bottlequery.pyc) ----------

fn allow_bottlename_char(c: char) -> bool {
    !PROHIBITED_CHARS.contains(c)
}

/// What the name field accepts while typing (BottleNameFormatter 0x10001c518).
fn name_edit_ok(s: &str) -> bool {
    s.chars().all(allow_bottlename_char) && !s.starts_with('.')
}

fn sanitize_bottlename(hint: &str) -> String {
    let mut r: Vec<char> = vec![];
    let mut prev_is_edu = false;
    for x in hint.chars() {
        let x = if allow_bottlename_char(x) { x } else { '_' };
        if x == '.' {
            if !r.is_empty() {
                r.push('.');
                prev_is_edu = false;
            }
        } else if x == ' ' && matches!(r.last(), Some('_' | ' ')) {
            *r.last_mut().unwrap() = ' ';
            prev_is_edu = false;
        } else if x == '_' {
            if !prev_is_edu && !r.is_empty() {
                r.push('_');
                prev_is_edu = true;
            }
        } else if prev_is_edu && (x == '=' || x == '-') {
            if r.last() == Some(&'_') {
                *r.last_mut().unwrap() = x;
            }
        } else {
            r.push(x);
            prev_is_edu = false;
        }
    }
    r.into_iter().collect::<String>().trim_end_matches(['_', ' ']).to_string()
}

fn unique_bottle_name(base: &str, existing: &[&str], root: &Path) -> String {
    let mut candidate = base.to_string();
    let mut i = 1;
    loop {
        let low = candidate.to_lowercase();
        let collision = RESERVED_NAMES.contains(&low.as_str())
            || existing.iter().any(|e| e.to_lowercase() == low)
            || root.join(&candidate).exists();
        if !collision {
            return candidate;
        }
        i += 1;
        candidate = format!("{base}-{i}");
    }
}

/// is_valid_new_bottle_name, with the message the dialog shows when it fails.
fn check_name(name: &str, existing: &[&str], root: &Path) -> Result<(), String> {
    if name.is_empty() {
        return Err("Enter a name for the bottle.".into());
    }
    let taken = existing.iter().any(|e| e.to_lowercase() == name.to_lowercase()) || root.join(name).exists();
    if taken {
        return Err(format!("A bottle called '{name}' already exists."));
    }
    if RESERVED_NAMES.contains(&name.to_lowercase().as_str()) || unique_bottle_name(&sanitize_bottlename(name), existing, root) != name {
        return Err(format!("'{name}' can't be used as a bottle name."));
    }
    Ok(())
}

/// localizedStandardCompare: case-insensitive, digit runs compared by value.
fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let take = |it: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut n = String::new();
                    while let Some(c) = it.peek().copied().filter(char::is_ascii_digit) {
                        n.push(c);
                        it.next();
                    }
                    n.trim_start_matches('0').to_string()
                };
                let (n, m) = (take(&mut x), take(&mut y));
                let o = n.len().cmp(&m.len()).then(n.cmp(&m));
                if o != Ordering::Equal {
                    return o;
                }
            }
            (Some(c), Some(d)) => {
                let o = c.to_lowercase().cmp(d.to_lowercase());
                if o != Ordering::Equal {
                    return o;
                }
                x.next();
                y.next();
            }
        }
    }
}

// ---------- this Mac ----------

struct Host {
    apple_silicon: bool,
    macos_major: u32,
}

impl Host {
    fn detect() -> Host {
        let ver = Command::new("sw_vers").arg("-productVersion").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
        Host { apple_silicon: cfg!(target_arch = "aarch64"), macos_major: ver.trim().split('.').next().and_then(|v| v.parse().ok()).unwrap_or(0) }
    }
    /// load_graphics_backend_info: D3DMetal/DXMT need Apple Silicon and macOS 14+.
    fn metal_ok(&self) -> bool {
        self.apple_silicon && self.macos_major >= METAL_MIN_MACOS
    }
}

// ---------- bottles ----------

#[derive(Clone)]
struct Launcher {
    name: String,
    path: PathBuf,
}

#[derive(Clone)]
struct Bottle {
    name: String,
    dir: PathBuf,
    template: String,
    description: String,
    graphics: String, // CX_GRAPHICS_BACKEND value
    msync: String,    // WINEMSYNC
    metalfx: String,  // D3DM_ENABLE_METALFX
    nvext: String,    // DXMT_ENABLE_NVEXT
    retina: bool,     // RetinaMode
    logpixels: u32,
    launchers: Vec<Launcher>,
    engine: String,                  // pinned engine: built-in id or folder; "" = not yet
    runtime: Option<engine::Engine>, // what that resolves to on this Mac
}

impl Bottle {
    fn new(name: &str, dir: PathBuf, template: &str) -> Bottle {
        Bottle {
            name: name.into(),
            dir,
            template: template.into(),
            description: format!("The {name} bottle."),
            graphics: String::new(),
            msync: "0".into(),
            metalfx: "0".into(),
            nvext: "0".into(),
            retina: false,
            logpixels: LOGPIXELS_DEFAULT,
            launchers: vec![],
            engine: String::new(),
            runtime: None,
        }
    }

    fn msync_on(&self) -> bool {
        self.msync != "0"
    }
    fn dlss_on(&self) -> bool {
        self.metalfx != "0" || self.nvext != "0"
    }
    fn highres_on(&self) -> bool {
        self.retina || self.logpixels >= HIGHRES_MIN_DPI
    }

    fn load(dir: &Path) -> Option<Bottle> {
        let name = dir.file_name()?.to_string_lossy().to_string();
        if RESERVED_NAMES.contains(&name.to_lowercase().as_str()) {
            return None;
        }
        let text = fs::read_to_string(dir.join("cxbottle.conf")).ok()?;
        let get = |key: &str| {
            text.lines().find_map(|l| {
                let (k, v) = l.split_once('=')?;
                (k.trim().trim_matches('"') == key).then(|| v.trim().trim_matches('"').replace("\\n", "\n"))
            })
        };
        let mut b = Bottle::new(&name, dir.to_path_buf(), &get("Template").unwrap_or_else(|| DEFAULT_TEMPLATE.into()));
        b.description = get("Description").unwrap_or_default();
        b.engine = get("Engine").unwrap_or_default();
        let g = get("CX_GRAPHICS_BACKEND").unwrap_or_default();
        b.graphics = if BACKENDS.iter().any(|x| x.1 == g) { g } else { String::new() };
        b.msync = get("WINEMSYNC").unwrap_or_else(|| "0".into());
        b.metalfx = get("D3DM_ENABLE_METALFX").unwrap_or_else(|| "0".into());
        b.nvext = get("DXMT_ENABLE_NVEXT").unwrap_or_else(|| "0".into());
        b.retina = get("RetinaMode").is_some_and(|v| v.starts_with(['y', 'Y', 't', 'T', '1']));
        b.logpixels = get("LogPixels").and_then(|v| v.parse().ok()).unwrap_or(LOGPIXELS_DEFAULT);
        b.scan();
        Some(b)
    }

    fn save(&self) -> std::io::Result<()> {
        let q = |s: &str| s.replace('\n', "\\n").replace('"', "'");
        let mut text = format!(
            "[Bottle]\n\"Template\" = \"{}\"\n\"Description\" = \"{}\"\n\"Engine\" = \"{}\"\n\n[EnvironmentVariables]\n\"CX_GRAPHICS_BACKEND\" = \"{}\"\n\"WINEMSYNC\" = \"{}\"\n\"D3DM_ENABLE_METALFX\" = \"{}\"\n\"DXMT_ENABLE_NVEXT\" = \"{}\"\n\n[Display]\n\"LogPixels\" = \"{}\"\n",
            self.template,
            q(&self.description),
            q(&self.engine),
            self.graphics,
            self.msync,
            self.metalfx,
            self.nvext,
            self.logpixels,
        );
        if self.retina {
            text.push_str("\"RetinaMode\" = \"y\"\n");
        }
        fs::write(self.dir.join("cxbottle.conf"), text)
    }

    // ponytail: Start Menu shortcuts plus .exe files up to 3 folders deep in Program Files;
    // reading shortcut targets would let us drop the helper .exe files of installed programs.
    fn scan(&mut self) {
        let c = self.dir.join("drive_c");
        let mut found = vec![];
        let menu = "Microsoft/Windows/Start Menu";
        collect(&c.join("ProgramData").join(menu), 3, "lnk", &mut found);
        for user in fs::read_dir(c.join("users")).into_iter().flatten().flatten() {
            collect(&user.path().join("AppData/Roaming").join(menu), 3, "lnk", &mut found);
        }
        for root in ["Program Files", "Program Files (x86)"] {
            collect(&c.join(root), 3, "exe", &mut found);
        }
        found.retain(|l| !l.path.components().any(|p| WINE_EXTRAS.iter().any(|x| p.as_os_str() == *x)));
        found.sort_by(|a, b| natural_cmp(&a.name, &b.name));
        found.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
        self.launchers = found;
    }
}

fn collect(dir: &Path, depth: u32, ext: &str, out: &mut Vec<Launcher>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if depth > 0 {
                collect(&p, depth - 1, ext, out);
            }
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case(ext)) {
            let name = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
            if !name.to_lowercase().starts_with("unins") {
                out.push(Launcher { name, path: p });
            }
        }
    }
}

/// The winecfg name for a bottle type.
fn windows_version(template: &str) -> &'static str {
    match template {
        "winxp_64" => "winxp64",
        "winvista_64" => "vista",
        "win7_64" => "win7",
        "win8_64" => "win8",
        "win11_64" => "win11",
        _ => "win10",
    }
}

/// A started program we keep an eye on.
struct Job {
    child: Child,
    what: String,
    setup: bool,
    started: Instant,
}

fn app_dir() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    home.join("Library/Application Support/Switch")
}

enum Progress {
    Step(String),
    Done(Result<(), String>),
}

enum Confirm {
    MSync,
    HighRes,
}

enum Dialog {
    None,
    New { name: String, template: String },
    Delete,
    Reboot(Confirm),
    Engine,
}

struct App {
    root: PathBuf,
    bottles: Vec<Bottle>,
    selected: usize,
    search: String,
    dialog: Dialog,
    renaming: Option<(usize, String)>,
    status: String,
    base: PathBuf,
    default_engine: String,
    default_ready: bool,
    installing: Option<mpsc::Receiver<Progress>>,
    host: Host,
    sample: bool,
    screenshot: Option<PathBuf>,
    frame: u32,
    scanned: Instant,
    jobs: Vec<Job>,
}

impl App {
    fn new(base: PathBuf, screenshot: Option<PathBuf>) -> Self {
        let mut app = App {
            root: base.join("Bottles"),
            default_engine: fs::read_to_string(base.join("default-engine")).map(|s| s.trim().to_string()).unwrap_or_else(|_| engine::BUILTIN.id.into()),
            base,
            default_ready: false,
            installing: None,
            bottles: vec![],
            selected: 0,
            search: String::new(),
            dialog: Dialog::None,
            renaming: None,
            status: String::new(),
            host: Host::detect(),
            sample: screenshot.is_some(),
            screenshot,
            frame: 0,
            scanned: Instant::now(),
            jobs: vec![],
        };
        if app.sample {
            app.bottles = sample_bottles();
        } else {
            app.reload();
            if !app.default_ready {
                app.dialog = Dialog::Engine;
            }
        }
        app
    }

    /// The engine for a bottle's pinned value; unpinned bottles use the default.
    fn engine_for(&self, pinned: &str) -> Option<engine::Engine> {
        let value = if pinned.is_empty() { &self.default_engine } else { pinned };
        engine::find(&self.base.join("Engines"), value)
    }

    fn refresh_engines(&mut self) {
        self.default_ready = self.engine_for("").is_some();
        let runtimes: Vec<_> = self.bottles.iter().map(|b| self.engine_for(&b.engine)).collect();
        for (b, r) in self.bottles.iter_mut().zip(runtimes) {
            b.runtime = r;
        }
    }

    /// Make `value` the default, and move the selected bottle to it if its own engine is gone.
    fn use_engine(&mut self, value: String) {
        self.default_engine = value.clone();
        let _ = fs::create_dir_all(&self.base);
        if let Err(e) = fs::write(self.base.join("default-engine"), &value) {
            self.status = format!("Couldn't remember the engine: {e}");
        }
        self.refresh_engines();
        let i = self.selected;
        if self.bottles.get(i).is_some_and(|b| b.runtime.is_none()) {
            self.bottles[i].engine = value;
            self.save_selected();
            self.refresh_engines();
        }
        // A bottle made before there was an engine still needs its Windows files.
        if self.bottles.get(self.selected).is_some_and(|b| !b.dir.join("system.reg").exists()) {
            self.set_up_bottle();
        }
    }

    fn start_install(&mut self, ctx: &egui::Context) {
        let (tx, rx) = mpsc::channel();
        let (engines, ctx) = (self.base.join("Engines"), ctx.clone());
        std::thread::spawn(move || {
            let send = |p| {
                let _ = tx.send(p);
                ctx.request_repaint();
            };
            let result = engine::install(&engines, &|s| send(Progress::Step(s)));
            send(Progress::Done(result));
        });
        self.installing = Some(rx);
        self.status = "Starting the engine download…".into();
    }

    fn poll_install(&mut self) {
        let Some(rx) = &self.installing else { return };
        let messages: Vec<Progress> = rx.try_iter().collect();
        for m in messages {
            match m {
                Progress::Step(s) => self.status = s,
                Progress::Done(result) => {
                    self.installing = None;
                    match result {
                        Ok(()) => {
                            self.status = "Windows engine installed.".into();
                            self.use_engine(engine::BUILTIN.id.into());
                        }
                        Err(e) => self.status = e,
                    }
                }
            }
        }
    }

    fn names_except(&self, skip: Option<usize>) -> Vec<&str> {
        self.bottles.iter().enumerate().filter(|(i, _)| Some(*i) != skip).map(|(_, b)| b.name.as_str()).collect()
    }

    // The original's list order is unordered (a set); natural name order stands in on start.
    fn reload(&mut self) {
        let _ = fs::create_dir_all(&self.root);
        let mut list: Vec<Bottle> = fs::read_dir(&self.root).map(|rd| rd.flatten().filter_map(|e| Bottle::load(&e.path())).collect()).unwrap_or_default();
        list.sort_by(|a, b| natural_cmp(&a.name, &b.name));
        self.bottles = list;
        self.selected = self.selected.min(self.bottles.len().saturating_sub(1));
        self.refresh_engines();
    }

    /// Installers run on their own, so look again rather than wait to be told.
    // ponytail: polls Program Files of the selected bottle; use file system events if big bottles stutter.
    fn rescan_selected(&mut self) {
        if !self.sample {
            if let Some(b) = self.bottles.get_mut(self.selected) {
                b.scan();
            }
        }
    }

    fn create_bottle(&mut self, name: &str, template: &str) -> Result<(), String> {
        check_name(name, &self.names_except(None), &self.root)?;
        let dir = self.root.join(name);
        let c = dir.join("drive_c");
        for sub in ["Program Files", "Program Files (x86)", "users/crossover/Documents", "windows/system32"] {
            fs::create_dir_all(c.join(sub)).map_err(|e| format!("Bottle creation failed: {e}"))?;
        }
        let mut b = Bottle::new(name, dir, template);
        b.runtime = self.engine_for("");
        if b.runtime.is_some() {
            b.engine = self.default_engine.clone();
        }
        b.save().map_err(|e| format!("Bottle creation failed: {e}"))?;
        // New bottles go to the end of the list and get selected.
        self.bottles.push(b);
        self.selected = self.bottles.len() - 1;
        self.set_up_bottle();
        Ok(())
    }

    fn rename_bottle(&mut self, i: usize, new: &str) -> Result<(), String> {
        if self.bottles[i].name == new {
            return Ok(());
        }
        check_name(new, &self.names_except(Some(i)), &self.root)?;
        let b = &mut self.bottles[i];
        let to = self.root.join(new);
        if !self.sample {
            fs::rename(&b.dir, &to).map_err(|e| e.to_string())?;
        }
        if b.description == format!("The {} bottle.", b.name) {
            b.description = format!("The {new} bottle.");
        }
        b.name = new.into();
        b.dir = to;
        b.scan();
        self.save_selected_at(i);
        Ok(())
    }

    fn delete_bottle(&mut self) {
        let Some(b) = self.bottles.get(self.selected) else { return };
        let name = b.name.clone();
        // Never delete anything outside our own bottles folder.
        let ok = self.sample || (b.dir.parent() == Some(self.root.as_path()) && fs::remove_dir_all(&b.dir).is_ok());
        if ok {
            self.bottles.remove(self.selected);
            self.selected = self.selected.min(self.bottles.len().saturating_sub(1));
            self.status = format!("Deleted the '{name}' bottle.");
        } else {
            self.status = format!("Could not delete '{name}'.");
        }
    }

    /// The one way anything Windows gets started. None = no engine (the dialog explains).
    fn command(&mut self, program: fn(&engine::Engine) -> &Path) -> Option<Command> {
        let i = self.selected;
        if self.sample || i >= self.bottles.len() {
            return None;
        }
        let Some(rt) = self.bottles[i].runtime.clone() else {
            self.dialog = Dialog::Engine;
            return None;
        };
        // First use pins the bottle, so a later engine change doesn't silently move it.
        if self.bottles[i].engine.is_empty() {
            self.bottles[i].engine = self.default_engine.clone();
            self.save_selected();
        }
        let b = &self.bottles[i];
        let mut cmd = Command::new(program(&rt));
        let dxmt = self.host.metal_ok() && b.graphics != "wined3d";
        cmd.envs(rt.env(&b.dir, b.msync_on(), dxmt)).stdout(Stdio::null()).stderr(Stdio::null());
        Some(cmd)
    }

    fn run_in_bottle(&mut self, args: &[String]) {
        let Some(mut cmd) = self.command(|e| &e.wine) else { return };
        if self.bottles[self.selected].runtime.as_ref().is_some_and(|r| r.frameworks.is_some()) {
            unity::fix_games(&self.bottles[self.selected].dir.join("drive_c"));
        }
        cmd.args(args);
        if let Some(parent) = args.last().and_then(|f| Path::new(f).parent()).filter(|p| p.is_dir()) {
            cmd.current_dir(parent);
        }
        let what = args.last().map(|a| Path::new(a).file_name().unwrap_or_default().to_string_lossy().into_owned()).unwrap_or_default();
        self.status = match cmd.spawn() {
            Ok(child) => {
                self.jobs.push(Job { child, what, setup: false, started: Instant::now() });
                format!("Started in '{}'.", self.bottles[self.selected].name)
            }
            Err(e) => format!("Unable to start this application: {e}"),
        };
    }

    /// Create the Windows files and set the Windows version, so the first program starts cleanly.
    fn set_up_bottle(&mut self) {
        let Some(b) = self.bottles.get(self.selected) else { return };
        let (name, version) = (b.name.clone(), windows_version(&b.template));
        if b.runtime.is_none() {
            return;
        }
        let Some(mut cmd) = self.command(|e| &e.wine) else { return };
        match cmd.args(["winecfg", "-v", version]).spawn() {
            Ok(child) => {
                self.status = format!("Setting up '{name}'… this takes about a minute.");
                self.jobs.push(Job { child, what: name, setup: true, started: Instant::now() });
            }
            Err(e) => self.status = format!("Couldn't set up '{name}': {e}"),
        }
    }

    /// Collect finished programs and say so when one failed.
    fn poll_jobs(&mut self) {
        let mut note = None;
        self.jobs.retain_mut(|j| {
            let Ok(Some(status)) = j.child.try_wait() else { return true };
            if j.setup {
                note = Some(if status.success() { format!("'{}' is ready.", j.what) } else { format!("Setting up '{}' failed ({status}).", j.what) });
            } else if !status.success() && !j.what.is_empty() && j.started.elapsed() < QUICK_EXIT {
                note = Some(format!("{} closed right away with an error ({status}).", j.what));
            }
            false
        });
        if let Some(n) = note {
            self.status = n;
        }
    }

    fn run_file(&mut self, file: &Path) {
        // Wine's "start" opens .exe, .msi, .bat and .lnk alike; /wait passes the exit code back.
        let f = file.to_string_lossy().to_string();
        self.run_in_bottle(&["start".into(), "/wait".into(), "/unix".into(), f]);
    }

    fn reboot_bottle(&mut self) {
        // A bottle with no engine has nothing running, so there is nothing to reboot.
        if self.bottles.get(self.selected).is_some_and(|b| b.runtime.is_some()) {
            if let Some(mut cmd) = self.command(|e| &e.wine) {
                let _ = cmd.args(["wineboot", "-r"]).spawn();
            }
        }
    }

    fn save_selected_at(&mut self, i: usize) {
        if !self.sample {
            if let Some(Err(e)) = self.bottles.get(i).map(Bottle::save) {
                self.status = format!("Couldn't save settings: {e}");
            }
        }
    }

    fn save_selected(&mut self) {
        self.save_selected_at(self.selected);
    }

    fn open_new_dialog(&mut self) {
        let name = unique_bottle_name(SUGGESTED_NAME, &self.names_except(None), &self.root);
        self.dialog = Dialog::New { name, template: DEFAULT_TEMPLATE.into() };
    }

    // ---------- UI ----------

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            ui.add_space(6.0);
            if ui.add(egui::Button::new(RichText::new("+  New Bottle").size(13.0))).clicked() {
                self.open_new_dialog();
            }
            let has = !self.bottles.is_empty();
            if ui.add_enabled(has, egui::Button::new(RichText::new("⬇  Install").size(13.0))).clicked() {
                self.install();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(6.0);
                ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("🔍 Search").desired_width(200.0));
            });
        });
    }

    fn install(&mut self) {
        if self.sample {
            return;
        }
        if let Some(f) = rfd::FileDialog::new().set_title("Choose installer").add_filter("Windows installer", &["exe", "msi"]).pick_file() {
            self.run_file(&f);
        }
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(10.0);
        ui.label(RichText::new("BOTTLES").size(11.0).strong().color(HEADER_GRAY));
        ui.add_space(4.0);
        let mut commit: Option<(usize, String)> = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for i in 0..self.bottles.len() {
                // In-place rename, as in -[MainWindowController renameBottle:].
                if let Some((ri, text)) = &mut self.renaming {
                    if *ri == i {
                        let before = text.clone();
                        let r = ui.add(egui::TextEdit::singleline(text).desired_width(f32::INFINITY));
                        if !name_edit_ok(text) {
                            *text = before;
                        }
                        r.request_focus();
                        if ui.input(|inp| inp.key_pressed(egui::Key::Escape)) {
                            self.renaming = None;
                        } else if r.lost_focus() {
                            commit = Some((i, text.clone()));
                        }
                        continue;
                    }
                }
                let sel = i == self.selected;
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), Sense::click());
                let p = ui.painter();
                if sel {
                    p.rect_filled(rect, CornerRadius::same(6), Color32::from_rgb(210, 210, 215));
                } else if resp.hovered() {
                    p.rect_filled(rect, CornerRadius::same(6), Color32::from_rgb(225, 225, 229));
                }
                let icon = egui::Rect::from_center_size(rect.left_center() + Vec2::new(16.0, 0.0), Vec2::new(10.0, 16.0));
                p.rect_filled(icon, CornerRadius::same(3), bottle_color(&self.bottles[i].name));
                p.text(rect.left_center() + Vec2::new(30.0, 0.0), egui::Align2::LEFT_CENTER, &self.bottles[i].name, egui::FontId::proportional(13.0), Color32::from_rgb(30, 30, 32));
                if resp.clicked() {
                    self.selected = i;
                }
                if resp.double_clicked() {
                    self.renaming = Some((i, self.bottles[i].name.clone()));
                }
                resp.context_menu(|ui| {
                    self.selected = i;
                    if ui.button("Rename Bottle…").clicked() {
                        self.renaming = Some((i, self.bottles[i].name.clone()));
                        ui.close();
                    }
                    if ui.button("Delete Bottle…").clicked() {
                        self.dialog = Dialog::Delete;
                        ui.close();
                    }
                });
            }
        });
        if let Some((i, name)) = commit {
            match self.rename_bottle(i, &name) {
                Ok(_) => self.renaming = None,
                Err(e) => {
                    self.status = e;
                    self.renaming = None;
                }
            }
        }
    }

    fn launchers_view(&mut self, ui: &mut egui::Ui) {
        let Some(b) = self.bottles.get(self.selected) else {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() * 0.35);
                ui.label(RichText::new("No Bottles").size(22.0).strong());
                ui.label("A bottle is a separate Windows setup for your programs.");
                ui.add_space(10.0);
                if ui.button(RichText::new("Create a Bottle").size(14.0)).clicked() {
                    self.open_new_dialog();
                }
            });
            return;
        };
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label(RichText::new(&b.name).size(22.0).strong().color(Color32::from_rgb(28, 28, 30)));
            ui.label(RichText::new(template_name(&b.template)).size(13.0).color(HEADER_GRAY));
        });
        ui.add_space(6.0);
        ui.separator();
        ui.add_space(4.0);
        ui.label(RichText::new("  Installed Software").size(12.0).strong().color(HEADER_GRAY));
        ui.add_space(8.0);

        let q = self.search.to_lowercase();
        let items: Vec<Launcher> = b.launchers.iter().filter(|l| l.name.to_lowercase().contains(&q)).cloned().collect();
        if items.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(60.0);
                ui.label(RichText::new("Nothing installed yet.").size(14.0).color(HEADER_GRAY));
                ui.add_space(8.0);
                if ui.button("Install Application into Bottle").clicked() {
                    self.install();
                }
            });
            return;
        }
        let mut run = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            let tile = Vec2::new(112.0, 112.0);
            let cols = ((ui.available_width() - 8.0) / tile.x).floor().max(1.0) as usize;
            for row in items.chunks(cols) {
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    for l in row {
                        let (rect, resp) = ui.allocate_exact_size(tile, Sense::click());
                        let p = ui.painter();
                        if resp.hovered() {
                            p.rect_filled(rect.shrink(2.0), CornerRadius::same(10), Color32::from_rgb(232, 236, 244));
                        }
                        let icon = egui::Rect::from_center_size(rect.center_top() + Vec2::new(0.0, 40.0), Vec2::splat(56.0));
                        let c = bottle_color(&l.name);
                        p.rect_filled(icon, CornerRadius::same(13), c);
                        let top = egui::Rect::from_min_max(icon.min, egui::pos2(icon.max.x, icon.center().y));
                        p.rect_filled(top, CornerRadius { nw: 13, ne: 13, sw: 0, se: 0 }, c.lerp_to_gamma(Color32::WHITE, 0.18));
                        p.text(icon.center(), egui::Align2::CENTER_CENTER, l.name.chars().next().unwrap_or('?').to_uppercase().to_string(), egui::FontId::proportional(26.0), Color32::WHITE);
                        let label: String = if l.name.chars().count() > 16 { l.name.chars().take(15).chain(['…']).collect() } else { l.name.clone() };
                        p.text(rect.center_top() + Vec2::new(0.0, 84.0), egui::Align2::CENTER_TOP, label, egui::FontId::proportional(12.0), Color32::from_rgb(30, 30, 32));
                        let resp = resp.on_hover_text(l.path.to_string_lossy());
                        if resp.double_clicked() {
                            run = Some(l.path.clone());
                        }
                        resp.context_menu(|ui| {
                            if ui.button("Run").clicked() {
                                run = Some(l.path.clone());
                            }
                        });
                    }
                });
                ui.add_space(6.0);
            }
        });
        if let Some(p) = run {
            self.run_file(&p);
        }
    }

    fn details(&mut self, ui: &mut egui::Ui) {
        if self.bottles.is_empty() {
            return;
        }
        let metal_ok = self.host.metal_ok();
        let macos = self.host.macos_major;
        let mut changed = false;
        let mut action: Option<&str> = None;
        let mut ask: Option<Confirm> = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.add_space(8.0);
            section(ui, "BOTTLE ACTIONS", |ui| {
                for a in ["Run Command", "Install Application into Bottle", "Open C: Drive", "Quit All Applications"] {
                    if link_button(ui, a, ACCENT) {
                        action = Some(a);
                    }
                }
                if link_button(ui, "Delete Bottle", Color32::from_rgb(215, 50, 40)) {
                    action = Some("Delete Bottle");
                }
            });
            section(ui, "CONTROL PANELS", |ui| {
                for (n, _) in CONTROL_PANELS {
                    if link_button(ui, n, ACCENT) {
                        action = Some(n);
                    }
                }
            });
            let self_sample = self.sample;
            let b = &mut self.bottles[self.selected];
            // Our engine has DXMT; D3DMetal (Apple licence) and DXVK are not connected.
            let gfx_ready = self.sample || (metal_ok && b.runtime.as_ref().is_some_and(|r| r.dxmt.is_some()));
            let msync_ok = self.sample || b.runtime.as_ref().is_some_and(|r| r.msync);
            section(ui, "BOTTLE DETAILS", |ui| {
                ui.label(RichText::new("Description").size(12.0).color(HEADER_GRAY));
                let r = ui.add(egui::TextEdit::multiline(&mut b.description).hint_text("Enter a description for this bottle").desired_rows(2).desired_width(f32::INFINITY));
                changed |= r.lost_focus();
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Bottle Type:").size(12.0).color(HEADER_GRAY));
                    ui.label(template_name(&b.template));
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Applications:").size(12.0).color(HEADER_GRAY));
                    ui.label(b.launchers.len().to_string());
                });
            });
            section(ui, "ADVANCED SETTINGS", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Graphics");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_enabled_ui(gfx_ready, |ui| egui::ComboBox::from_id_salt("gfx").selected_text(backend_label(&b.graphics)).width(110.0).show_ui(ui, |ui| {
                            for (label, value) in BACKENDS {
                                let ok = if self_sample { metal_ok || !matches!(value, "d3dmetal" | "dxmt") } else { matches!(value, "" | "dxmt" | "wined3d") };
                                let r = ui.add_enabled(ok, egui::Button::selectable(b.graphics == value, label));
                                if r.clicked() && b.graphics != value {
                                    b.graphics = value.into();
                                    changed = true;
                                }
                            }
                        }))
                        .response
                        .on_disabled_hover_text("This engine has no graphics layers");
                    });
                });
                let mut on = msync_ok && b.msync_on();
                ui.add_enabled_ui(msync_ok, |ui| {
                    if switch_row(ui, "MSync", &mut on) {
                        ask = Some(Confirm::MSync);
                    }
                })
                .response
                .on_disabled_hover_text("This engine has no MSync");
                let mut on = b.highres_on();
                if switch_row(ui, "High Resolution Mode", &mut on) {
                    ask = Some(Confirm::HighRes);
                }
                let dlss_ok = self_sample && metal_ok && matches!(b.graphics.as_str(), "d3dmetal" | "dxmt");
                let mut on = dlss_ok && b.dlss_on();
                ui.add_enabled_ui(dlss_ok, |ui| {
                    if switch_row(ui, "DLSS", &mut on) {
                        // enable_dlss / disable_dlss
                        if on {
                            b.metalfx = if macos >= METALFX_MIN_MACOS { "1" } else { "0" }.into();
                            b.nvext = "1".into();
                        } else {
                            b.metalfx = "0".into();
                            b.nvext = "0".into();
                        }
                        changed = true;
                    }
                })
                .response
                .on_disabled_hover_text("DLSS for D3DMetal and DXMT");
            });
        });
        if changed {
            self.save_selected();
        }
        if let Some(c) = ask {
            self.dialog = Dialog::Reboot(c);
        }
        if let Some(a) = action {
            self.do_action(a);
        }
    }

    fn do_action(&mut self, a: &str) {
        if a == "Delete Bottle" {
            self.dialog = Dialog::Delete;
            return;
        }
        if self.sample {
            return;
        }
        let b = self.bottles[self.selected].clone();
        match a {
            "Run Command" => {
                if let Some(f) = rfd::FileDialog::new().set_title(format!("Run a program in '{}'", b.name)).set_directory(b.dir.join("drive_c")).pick_file() {
                    self.run_file(&f);
                }
            }
            "Install Application into Bottle" => self.install(),
            "Open C: Drive" => {
                let _ = Command::new("open").arg(b.dir.join("drive_c")).spawn();
            }
            "Quit All Applications" => {
                if let Some(mut cmd) = self.command(|e| &e.server) {
                    self.status = match cmd.arg("-k").spawn() {
                        Ok(_) => {
                            let note = format!("Quit all applications in the '{}' bottle.", b.name);
                            // Programs we close on purpose are not crashes, so don't report them.
                            self.jobs.iter_mut().filter(|j| !j.setup).for_each(|j| j.what.clear());
                            note
                        }
                        Err(e) => format!("Couldn't quit: {e}"),
                    };
                }
            }
            other => {
                if let Some((_, exe)) = CONTROL_PANELS.iter().find(|(n, _)| *n == other) {
                    let mut args = vec![exe.to_string()];
                    if *exe == "wineboot" {
                        args.push("-r".into());
                    }
                    self.run_in_bottle(&args);
                }
            }
        }
    }

    /// Apply a confirmed MSync / High Resolution change (bottlewrapper.pyc).
    fn apply_reboot(&mut self, c: &Confirm) {
        let b = &mut self.bottles[self.selected];
        match c {
            Confirm::MSync => b.msync = if b.msync_on() { "0" } else { "1" }.into(),
            Confirm::HighRes => {
                if b.highres_on() {
                    b.retina = false;
                    b.logpixels /= 2;
                } else {
                    b.retina = true;
                    b.logpixels *= 2;
                }
            }
        }
        self.save_selected();
        self.reboot_bottle();
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let mut close = false;
        let mut create: Option<(String, String)> = None;
        let mut delete = false;
        let mut reboot = false;
        let existing: Vec<String> = self.bottles.iter().map(|b| b.name.clone()).collect();
        let existing: Vec<&str> = existing.iter().map(String::as_str).collect();
        let retina_display = ctx.pixels_per_point() >= 2.0; // stand-in for the NSScreen Retina check
        let mut download = false;
        let mut choose = false;
        match &mut self.dialog {
            Dialog::None => return,
            Dialog::Engine => {
                let busy = self.installing.is_some();
                egui::Modal::new(egui::Id::new("engine")).show(ctx, |ui| {
                    ui.set_width(420.0);
                    ui.heading("Switch needs a Windows engine");
                    let mb: u64 = engine::BUILTIN.parts.iter().map(|p| p.bytes).sum::<u64>() / 1_000_000;
                    ui.label(format!("Programs run on Wine. Switch can download it for free (about {mb} MB, from github.com/Sikarugir-App), or you can choose a Wine folder you already have."));
                    ui.label(RichText::new(engine::BUILTIN.label).size(11.0).color(HEADER_GRAY));
                    if engine::rosetta_missing() {
                        ui.colored_label(RED, "This Mac also needs Rosetta. Run this in Terminal first:\nsoftwareupdate --install-rosetta");
                    }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.add_enabled(!busy, egui::Button::new("Download")).clicked() {
                            download = true;
                        }
                        if ui.add_enabled(!busy, egui::Button::new("Choose a Folder…")).clicked() {
                            choose = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                });
            }
            Dialog::New { name, template } => {
                let check = check_name(name, &existing, &self.root);
                egui::Modal::new(egui::Id::new("new")).show(ctx, |ui| {
                    ui.set_width(420.0);
                    ui.heading("Create a Bottle");
                    ui.add_space(8.0);
                    egui::Grid::new("ng").num_columns(2).spacing([10.0, 10.0]).show(ui, |ui| {
                        ui.label("New Bottle Name:");
                        let before = name.clone();
                        let r = ui.add(egui::TextEdit::singleline(name).desired_width(240.0));
                        if !name_edit_ok(name) {
                            *name = before;
                        }
                        r.request_focus();
                        ui.end_row();
                        ui.label("New Bottle Type:");
                        egui::ComboBox::from_id_salt("tpl").selected_text(template_name(template)).width(240.0).show_ui(ui, |ui| {
                            for (id, label) in TEMPLATES {
                                if ENABLE_32BIT_BOTTLES || id.ends_with("_64") {
                                    ui.selectable_value(template, id.to_string(), label);
                                }
                            }
                        });
                        ui.end_row();
                    });
                    if let Err(e) = &check {
                        ui.colored_label(RED, e);
                    }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if ui.add_enabled(check.is_ok(), egui::Button::new("Create")).clicked() || (enter && check.is_ok()) {
                                create = Some((name.clone(), template.clone()));
                            }
                            if ui.button("Cancel").clicked() {
                                close = true;
                            }
                        });
                    });
                });
            }
            Dialog::Delete => {
                let n = self.bottles.get(self.selected).map(|b| b.name.clone()).unwrap_or_default();
                egui::Modal::new(egui::Id::new("del")).show(ctx, |ui| {
                    ui.set_width(380.0);
                    ui.label(RichText::new(format!("Delete the bottle '{n}'?")).strong());
                    ui.label("Every program and file on its C: drive is erased. This cannot be undone.");
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                        if ui.button(RichText::new("Delete").color(RED)).clicked() {
                            delete = true;
                        }
                    });
                });
            }
            Dialog::Reboot(c) => {
                let b = &self.bottles[self.selected];
                let (title, warning, button) = match c {
                    Confirm::MSync if b.msync_on() => ("Disable MSync", None, "Restart and Disable"),
                    Confirm::MSync => ("Enable MSync", Some(MSYNC_WARNING.to_string()), "Restart and Enable"),
                    Confirm::HighRes if b.highres_on() => ("Disable High Resolution", None, "Restart and Disable"),
                    Confirm::HighRes => {
                        let mut w = HIGHRES_WARNING.to_string();
                        if !retina_display {
                            w = format!("{w}\n\n{NO_RETINA_NOTE}");
                        }
                        ("Enable High Resolution", Some(w), "Restart and Enable")
                    }
                };
                egui::Modal::new(egui::Id::new("reboot")).show(ctx, |ui| {
                    ui.set_width(400.0);
                    ui.label(RichText::new(title).strong());
                    if let Some(w) = warning {
                        ui.label(w);
                        ui.add_space(4.0);
                    }
                    ui.label(REBOOT_TEXT);
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button(button).clicked() {
                            reboot = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                });
            }
        }
        if download {
            self.start_install(ctx);
            close = true;
        }
        if choose {
            if let Some(dir) = rfd::FileDialog::new().set_title("Choose a Wine folder (the one containing bin/wine)").pick_folder() {
                let value = dir.to_string_lossy().into_owned();
                if engine::find(&self.base.join("Engines"), &value).is_some() {
                    self.use_engine(value);
                    close = true;
                } else {
                    self.status = "That folder has no bin/wine and bin/wineserver.".into();
                }
            }
        }
        if let Some((n, t)) = create {
            match self.create_bottle(&n, &t) {
                Ok(_) => close = true,
                Err(e) => self.status = e,
            }
        }
        if delete {
            self.delete_bottle();
            close = true;
        }
        if reboot {
            if let Dialog::Reboot(c) = std::mem::replace(&mut self.dialog, Dialog::None) {
                self.apply_reboot(&c);
            }
        }
        if close {
            self.dialog = Dialog::None;
        }
    }
}

fn section(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::CollapsingHeader::new(RichText::new(title).size(11.0).strong().color(HEADER_GRAY)).default_open(true).show(ui, |ui| {
        add(ui);
        ui.add_space(4.0);
    });
    ui.add_space(4.0);
}

fn link_button(ui: &mut egui::Ui, text: &str, color: Color32) -> bool {
    ui.add(egui::Button::new(RichText::new(text).size(13.0).color(color)).frame(false)).clicked()
}

fn switch_row(ui: &mut egui::Ui, label: &str, on: &mut bool) -> bool {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| toggle(ui, on)).inner
    })
    .inner
}

fn toggle(ui: &mut egui::Ui, on: &mut bool) -> bool {
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(34.0, 20.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool(resp.id, *on);
    let bg = Color32::from_rgb(200, 200, 205).lerp_to_gamma(Color32::from_rgb(52, 199, 89), t);
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(10), if ui.is_enabled() { bg } else { bg.gamma_multiply(0.5) });
    let x = egui::lerp(rect.left() + 10.0..=rect.right() - 10.0, t);
    p.circle(egui::pos2(x, rect.center().y), 8.0, Color32::WHITE, Stroke::new(0.5, Color32::from_gray(180)));
    resp.changed()
}

fn bottle_color(name: &str) -> Color32 {
    let h = name.bytes().fold(5381u32, |h, c| h.wrapping_mul(33) ^ c as u32);
    const PALETTE: [Color32; 6] = [
        Color32::from_rgb(0, 122, 255),
        Color32::from_rgb(88, 86, 214),
        Color32::from_rgb(255, 149, 0),
        Color32::from_rgb(52, 199, 89),
        Color32::from_rgb(255, 59, 48),
        Color32::from_rgb(90, 200, 250),
    ];
    PALETTE[(h % 6) as usize]
}

fn sample_bottles() -> Vec<Bottle> {
    let mk = |name: &str, tpl: &str, gfx: &str, msync: &str, apps: &[&str]| {
        let mut b = Bottle::new(name, PathBuf::from(name), tpl);
        b.graphics = gfx.into();
        b.msync = msync.into();
        b.launchers = apps.iter().map(|a| Launcher { name: a.to_string(), path: PathBuf::from(format!("C:/Program Files/{a}/{a}.exe")) }).collect();
        b.launchers.sort_by(|a, b| natural_cmp(&a.name, &b.name));
        b
    };
    vec![
        mk("Games", "win10_64", "", "1", &["Game Launcher", "Puzzle Quest", "Racing Demo", "Map Editor", "Settings Tool"]),
        mk("Office Tools", "win11_64", "", "0", &["Spreadsheet", "Notes", "Viewer"]),
        mk("Legacy", "win7_64", "wined3d", "0", &[]),
    ]
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_install();
        self.poll_jobs();
        if self.scanned.elapsed() >= RESCAN_EVERY {
            self.scanned = Instant::now();
            self.rescan_selected();
        }
        ctx.request_repaint_after(RESCAN_EVERY);
        egui::Panel::top("toolbar").exact_size(44.0).frame(egui::Frame::new().fill(Color32::from_rgb(246, 246, 248)).inner_margin(4)).show(ui, |ui| self.toolbar(ui));
        egui::Panel::bottom("status").exact_size(24.0).frame(egui::Frame::new().fill(Color32::from_rgb(246, 246, 248)).inner_margin(egui::Margin::symmetric(10, 4))).show(ui, |ui| {
            let txt = if !self.status.is_empty() {
                self.status.clone()
            } else {
                format!("{} bottles", self.bottles.len())
            };
            ui.horizontal(|ui| {
                ui.label(RichText::new(txt).size(11.0).color(HEADER_GRAY));
                let missing = match self.bottles.get(self.selected) {
                    Some(b) => b.runtime.is_none(),
                    None => !self.default_ready,
                };
                if missing && !self.sample && self.installing.is_none() && link_button(ui, "Engine missing: set up…", ACCENT) {
                    self.dialog = Dialog::Engine;
                }
            });
        });
        egui::Panel::left("bottles").exact_size(210.0).resizable(false).frame(egui::Frame::new().fill(SIDEBAR_BG).inner_margin(egui::Margin::symmetric(10, 4))).show(ui, |ui| self.sidebar(ui));
        egui::Panel::right("details").exact_size(280.0).resizable(false).frame(egui::Frame::new().fill(Color32::from_rgb(248, 248, 250)).inner_margin(egui::Margin::symmetric(12, 4))).show(ui, |ui| self.details(ui));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::WHITE).inner_margin(8)).show(ui, |ui| self.launchers_view(ui));
        self.dialogs(&ctx);

        if let Some(path) = self.screenshot.clone() {
            self.frame += 1;
            ctx.request_repaint();
            if self.frame == 120 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            }
            let shot = ctx.input(|i| {
                i.events.iter().find_map(|e| match e {
                    egui::Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(img) = shot {
                let [w, h] = img.size;
                let bytes: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
                if let Some(dir) = path.parent() {
                    let _ = fs::create_dir_all(dir);
                }
                if let Err(e) = image::save_buffer(&path, &bytes, w as u32, h as u32, image::ExtendedColorType::Rgba8) {
                    eprintln!("screenshot failed: {e}");
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--self-test") {
        self_test();
        return Ok(());
    }
    let screenshot = args.iter().position(|a| a == "--screenshot").and_then(|i| args.get(i + 1)).map(PathBuf::from);
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([WIN_W, WIN_H]).with_min_inner_size([800.0, 480.0]).with_title("Switch").with_icon(egui::IconData::default()),
        ..Default::default()
    };
    eframe::run_native(
        "Switch",
        opts,
        Box::new(move |cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::light());
            Ok(Box::new(App::new(app_dir(), screenshot)))
        }),
    )
}

/// Runnable self-check: `switch --self-test`.
fn self_test() {
    let tmp = std::env::temp_dir().join(format!("switch-test-{}", std::process::id()));
    fs::create_dir_all(&tmp).unwrap();

    // sanitize_bottlename / name rules
    assert_eq!(sanitize_bottlename("My:Bottle"), "My_Bottle");
    assert_eq!(sanitize_bottlename(".hidden"), "hidden");
    assert_eq!(sanitize_bottlename("a__b"), "a_b");
    assert_eq!(sanitize_bottlename("a_-b"), "a-b");
    assert_eq!(sanitize_bottlename("name_ "), "name");
    assert!(!name_edit_ok("a/b") && !name_edit_ok(".x") && name_edit_ok("Steam 2"));
    let ex = ["Games", "New Bottle"];
    assert_eq!(unique_bottle_name("New Bottle", &ex, &tmp), "New Bottle-2");
    assert_eq!(unique_bottle_name("Tie", &[], &tmp), "Tie-2");
    assert!(check_name("", &ex, &tmp).is_err());
    assert!(check_name("games", &ex, &tmp).is_err());
    assert!(check_name("logs", &ex, &tmp).is_err());
    assert!(check_name("Work ", &ex, &tmp).is_err());
    assert!(check_name("Work", &ex, &tmp).is_ok());

    // ordering and types
    assert_eq!(natural_cmp("App 2", "app 10"), Ordering::Less);
    assert_eq!(template_name(DEFAULT_TEMPLATE), "Windows 10");
    assert_eq!(backend_label("wined3d"), "Wine");

    // create / settings round trip / rename / delete
    let mut app = App::new(tmp.clone(), None);
    app.root = tmp.clone();
    app.reload();
    assert!(app.engine_for("").is_none() && matches!(app.dialog, Dialog::Engine));
    let n = unique_bottle_name(SUGGESTED_NAME, &app.names_except(None), &tmp);
    app.create_bottle(&n, "win11_64").unwrap();
    assert_eq!(n, "New Bottle");
    fs::create_dir_all(tmp.join("New Bottle/drive_c/Program Files/Tool")).unwrap();
    for f in ["tool 10.exe", "Tool 2.exe", "unins000.exe"] {
        fs::write(tmp.join("New Bottle/drive_c/Program Files/Tool").join(f), b"MZ").unwrap();
    }
    app.bottles[0].graphics = "dxvk".into();
    app.apply_reboot(&Confirm::MSync);
    app.apply_reboot(&Confirm::HighRes);
    app.reload();
    let b = &app.bottles[0];
    assert_eq!((b.template.as_str(), b.msync_on(), b.graphics.as_str()), ("win11_64", true, "dxvk"));
    assert_eq!((b.highres_on(), b.logpixels), (true, 192));
    assert_eq!(b.launchers.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["Tool 2", "tool 10"]);
    assert_eq!(b.description, "The New Bottle bottle.");
    app.apply_reboot(&Confirm::HighRes);
    assert_eq!((app.bottles[0].highres_on(), app.bottles[0].logpixels), (false, 96));
    app.rename_bottle(0, "Renamed").unwrap();
    assert_eq!(app.bottles[0].description, "The Renamed bottle.");
    app.delete_bottle();
    assert!(app.bottles.is_empty());

    // a program installed while the app is open is picked up
    app.create_bottle("Fresh", "win10_64").unwrap();
    assert!(app.bottles[app.selected].launchers.is_empty());
    fs::write(tmp.join("Fresh/drive_c/Program Files/later.exe"), b"MZ").unwrap();
    app.rescan_selected();
    assert_eq!(app.bottles[app.selected].launchers.len(), 1);
    // Start Menu shortcuts are listed; Wine's own extras and doubles are not
    let fresh = tmp.join("Fresh/drive_c");
    for f in ["ProgramData/Microsoft/Windows/Start Menu/Programs/My Tool.lnk", "Program Files/Internet Explorer/iexplore.exe", "Program Files (x86)/later.exe"] {
        fs::create_dir_all(fresh.join(f).parent().unwrap()).unwrap();
        fs::write(fresh.join(f), b"x").unwrap();
    }
    app.rescan_selected();
    assert_eq!(app.bottles[app.selected].launchers.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["later", "My Tool"]);
    assert_eq!(windows_version("win11_64"), "win11");
    app.delete_bottle();

    // checksum gate
    let blob = tmp.join("blob");
    fs::write(&blob, b"abc").unwrap();
    assert!(engine::verify(&blob, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad").is_ok());
    assert!(engine::verify(&blob, engine::BUILTIN.parts[0].sha256).is_err());

    // a fake engine folder: found, pinned, and described to Wine
    let fake = tmp.join("fake");
    fs::create_dir_all(fake.join("bin")).unwrap();
    fs::write(fake.join("bin/wine"), b"x").unwrap();
    fs::write(fake.join("bin/wineserver"), b"..WINEMSYNC..").unwrap();
    app.use_engine(fake.to_string_lossy().into_owned());
    app.create_bottle("Pinned", "win10_64").unwrap();
    app.reload();
    let b = &app.bottles[0];
    assert_eq!(b.engine, fake.to_string_lossy());
    let env = b.runtime.as_ref().unwrap().env(&b.dir, true, true);
    let get = |k: &str| env.iter().find(|e| e.0 == k).map(|e| e.1.clone());
    assert_eq!(get("WINEPREFIX").unwrap(), b.dir.to_string_lossy());
    assert_eq!(get("WINESERVER").unwrap(), fake.join("bin/wineserver").to_string_lossy());
    assert_eq!(get("WINEMSYNC").unwrap(), "1");
    assert!(get("PATH").unwrap().starts_with(&*fake.join("bin").to_string_lossy()));
    assert!(get("CX_GRAPHICS_BACKEND").is_none() && get("DYLD_FALLBACK_LIBRARY_PATH").is_none());
    // a custom engine gets no Unity shim override; our own (with Frameworks) does, joined with DXMT's
    assert!(get("WINEDLLOVERRIDES").is_none() || !get("WINEDLLOVERRIDES").unwrap().contains("version"));
    let own = engine::Engine { wine: fake.join("bin/wine"), server: fake.join("bin/wineserver"), frameworks: Some(fake.join("Frameworks")), dxmt: Some(fake.join("dxmt")), msync: false };
    let oe = own.env(&b.dir, false, true);
    assert_eq!(oe.iter().find(|e| e.0 == "WINEDLLOVERRIDES").unwrap().1, "dxgi,d3d11,d3d10core=b;version=n,b");
    // Unity 6 mouse shim: only next to a UnityPlayer.dll that asks for EnableMouseInPointer, never over another version.dll
    let c = tmp.join("unity/drive_c/Program Files");
    for (dir, player) in [("Six", &b"MZ..EnableMouseInPointer.."[..]), ("Old", &b"MZ..nothing.."[..]), ("Own", &b"MZ..EnableMouseInPointer.."[..])] {
        fs::create_dir_all(c.join(dir)).unwrap();
        fs::write(c.join(dir).join("UnityPlayer.dll"), player).unwrap();
    }
    fs::write(c.join("Own/version.dll"), b"theirs").unwrap();
    fs::create_dir_all(c.join("Stale")).unwrap();
    fs::write(c.join("Stale/UnityPlayer.dll"), b"MZ..EnableMouseInPointer..").unwrap();
    fs::write(c.join("Stale/version.dll"), b"MZ an older unity6_ptrfix build").unwrap();
    assert_eq!(unity::fix_games(&tmp.join("unity/drive_c")), 2);
    assert_eq!(fs::read(c.join("Stale/version.dll")).unwrap().len(), include_bytes!("../shim/version.dll").len());
    assert_eq!(fs::read(c.join("Six/version.dll")).unwrap().len(), include_bytes!("../shim/version.dll").len());
    assert!(!c.join("Old/version.dll").exists());
    assert_eq!(fs::read(c.join("Own/version.dll")).unwrap(), b"theirs");
    assert_eq!(unity::fix_games(&tmp.join("unity/drive_c")), 0);
    // Vulkan: the engine archive ships libMoltenVK.dylib as a link to the loader, which has no driver
    let fw = tmp.join("vk/Frameworks");
    fs::create_dir_all(&fw).unwrap();
    let link = fw.join("libMoltenVK.dylib");
    std::os::unix::fs::symlink("libvulkan.1.dylib", &link).unwrap();
    engine::link_moltenvk(&fw); // no driver to point at: left alone
    assert_eq!(fs::read_link(&link).unwrap(), Path::new("libvulkan.1.dylib"));
    fs::write(fw.join("libMVK.dylib"), b"driver").unwrap();
    engine::link_moltenvk(&fw);
    engine::link_moltenvk(&fw);
    assert_eq!(fs::read_link(&link).unwrap(), Path::new("libMVK.dylib"));
    // a pinned engine that disappears is reported, not swapped for another
    fs::remove_file(fake.join("bin/wine")).unwrap();
    app.reload();
    assert!(app.bottles[0].runtime.is_none() && !app.bottles[0].engine.is_empty());

    let _ = fs::remove_dir_all(&tmp);
    println!("self-test ok");
}
