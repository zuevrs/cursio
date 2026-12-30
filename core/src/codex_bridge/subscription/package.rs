//! Discovery never opens a device, launches an agent or signs in. Both binaries
//! must belong to one physical package. A manifest alone is not a health check.
use super::*;
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Package {
    root: PathBuf,
    helper: PathBuf,
    cli: PathBuf,
    commit: String,
    stamp: Vec<(u64, std::time::SystemTime)>,
}

impl Package {
    fn at(root: &Path, windows: bool) -> Option<Self> {
        if !root.is_absolute() { return None }
        let root = root.canonicalize().ok()?;
        let voice = root.join("codex-resources").join("voice");
        let (helper, library, cli) = if windows {
            (voice.join("bin").join("codex-voice-host.exe"), voice.join("bin").join("gstreamer-1.0-0.dll"), root.join("bin").join("codex.exe"))
        } else {
            let app = root.join("CodexCLI.app").join("Contents").join("MacOS").join("codex");
            (voice.join("bin").join("codex-voice-host"), voice.join("lib").join("libgstreamer-1.0.0.dylib"),
                if app.is_file() { app } else { root.join("bin").join("codex") })
        };
        let manifest = voice.join("manifest.json");
        let mut stamp = Vec::new();
        for path in [&helper, &cli, &library, &manifest] {
            let meta = path.metadata().ok()?;
            if !meta.is_file() || meta.len() == 0 || path.canonicalize().ok()? != *path { return None }
            #[cfg(unix)]
            if !windows && (path == &helper || path == &cli) {
                use std::os::unix::fs::PermissionsExt;
                if meta.permissions().mode() & 0o111 == 0 { return None }
            }
            stamp.push((meta.len(), meta.modified().ok()?));
        }
        let meta: Value = serde_json::from_reader(std::fs::File::open(manifest).ok()?.take(1024 * 1024)).ok()?;
        let target = meta["voiceTarget"].as_str()?;
        let commit = meta["buildCommit"].as_str()?;
        if meta["schemaVersion"] != 1 || !target.ends_with(if windows { "-pc-windows-msvc" } else { "-apple-darwin" })
            || commit.len() != 40 || !commit.bytes().all(|c| c.is_ascii_hexdigit()) { return None }
        Some(Self { root, helper, cli, commit: commit.into(), stamp })
    }

    pub(super) fn find() -> Option<Self> {
        if !cfg!(any(target_os = "macos", all(windows, target_env = "msvc"))) { return None }
        let mut roots = vec![];
        if let Some(home) = std::env::var_os("CODEX_HOME").map(PathBuf::from) {
            if !home.is_absolute() || !home.is_dir() { return None }
            roots.extend([home.join("codex-cli"), home]);
        }
        #[cfg(target_os = "macos")]
        roots.push("/Applications/ChatGPT.app/Contents/Resources/codex-cli".into());
        #[cfg(windows)]
        {
            for base in ["LOCALAPPDATA", "ProgramFiles"].into_iter().filter_map(std::env::var_os).map(PathBuf::from) {
                for app in [PathBuf::from("Programs").join("Codex"), "Codex".into(), PathBuf::from("Programs").join("ChatGPT"), "ChatGPT".into()] {
                    roots.push(base.join(&app).join("resources").join("codex-cli"));
                    roots.push(base.join(&app).join("resources"));
                }
            }
            if let Some(paths) = std::env::var_os("PATH") {
                for bin in std::env::split_paths(&paths).filter(|p| p.is_absolute() && p.join("codex.exe").is_file()) {
                    if let Ok(path) = bin.join("codex.exe").canonicalize()
                        && let Some(root) = path.parent().and_then(Path::parent) {
                        roots.push(root.to_owned());
                    }
                }
            }
        }
        roots.iter().find_map(|root| Self::at(root, cfg!(windows)))
    }

    pub(super) fn command(&self, media: bool, folder: &Path, home: &Path) -> Command {
        let mut cmd = crate::os_exec::command(if media { &self.helper } else { &self.cli });
        cmd.env_clear().env("HOME", home).env("TMPDIR", folder);
        #[cfg(windows)]
        {
            cmd.env("TEMP", folder).env("TMP", folder).env("USERPROFILE", home);
            for name in ["SystemRoot", "windir", "LOCALAPPDATA", "APPDATA"] {
                if let Some(value) = std::env::var_os(name) { cmd.env(name, value); }
            }
        }
        #[cfg(unix)]
        cmd.env("PATH", "/usr/bin:/bin");
        if media {
            cmd.current_dir(&self.root);
            for name in ["GST_PLUGIN_PATH", "GST_PLUGIN_PATH_1_0", "GST_PLUGIN_SYSTEM_PATH", "GST_PLUGIN_SYSTEM_PATH_1_0"] {
                cmd.env(name, "");
            }
            cmd.env("GST_REGISTRY", if cfg!(windows) { "NUL" } else { "/dev/null" })
                .env("GST_REGISTRY_UPDATE", "no").env("GST_REGISTRY_FORK", "no");
        } else {
            if let Some(dir) = std::env::var_os("CODEX_HOME") { cmd.env("CODEX_HOME", dir); }
            cmd.current_dir(folder).args(["app-server","--stdio","--forced-login-method","chatgpt","-c","mcp_servers={}"]);
        }
        cmd
    }

    pub(super) fn initialize(&self, mut exchange: impl FnMut(Value, &'static str) -> Result<Value>) -> Result<()> {
        exchange(json!({"type":"hello","protocol":1,"buildCommit":self.commit}), "ready")?;
        exchange(json!({"type":"initializeRuntime"}), "runtimeReady")?;
        Ok(())
    }

    fn healthy(&self) -> Result<()> {
        let folder = Folder::new()?;
        let mut host = Pipe::open(self, true, &folder.0, &home()?, Arc::default())?;
        host.until = Instant::now() + SECOND * 12;
        self.initialize(|request, expected| host.exchange(request, expected, &AtomicBool::new(false)))?;
        Ok(())
    }
}

pub(super) fn home() -> Result<PathBuf> {
    crate::os_paths::home_var().map(PathBuf::from).filter(|p| p.is_absolute()).ok_or("Voice home")
}

pub(super) fn lock_path(home: &Path) -> Result<Value> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).filter(|p| p.is_absolute()).ok_or("Local data")?;
        let path = base.join("com.openai.codex").join("voice.lock");
        let _ = home;
        Ok(json!({"Windows":path.as_os_str().encode_wide().collect::<Vec<_>>()}))
    }
    #[cfg(unix)]
    {
        let path = home.join("Library").join("Application Support").join("com.openai.codex").join("voice.lock");
        Ok(json!({"Unix":path.as_os_str().as_encoded_bytes()}))
    }
}

pub(super) struct Folder(pub PathBuf);
impl Folder {
    pub(super) fn new() -> Result<Self> {
        #[cfg(unix)]
        let base = std::env::temp_dir();
        #[cfg(windows)]
        let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).filter(|p| p.is_absolute()).ok_or("Local data")?;
        let folder = base.join(format!("cursio-voice-{}", session_id()?));
        crate::peer::private_folder(&folder).map_err(|_| "Voice folder")?;
        Ok(Self(folder))
    }
}
impl Drop for Folder {
    fn drop(&mut self) { let _ = std::fs::remove_dir(&self.0); }
}

// Settings and call entry share the result, invalidated on a binary or runtime change.
static VERIFIED: Mutex<Option<(Package, Option<bool>, Instant)>> = Mutex::new(None);

// Never wait for GStreamer on the window thread. A package under test
// cannot advertise Live, nor can a pending check silently start Local.
pub fn verification() -> Option<bool> {
    if cfg!(test) || crate::flavour::scripted() { return Some(false) }
    let Some(package) = Package::find() else { return Some(false) };
    let Ok(mut cache) = VERIFIED.lock() else { return Some(false) };
    if let Some((checked, result, at)) = cache.as_ref()
        && *checked == package && (*result != Some(false) || at.elapsed() < SECOND * 10) { return *result }
    *cache = Some((package.clone(), None, Instant::now()));
    if std::thread::Builder::new().name("Voice runtime check".into()).spawn(move || {
        let ok = package.healthy().is_ok();
        if let Ok(mut cache) = VERIFIED.lock() && cache.as_ref().is_some_and(|(p, _, _)| *p == package) {
            *cache = Some((package, Some(ok), Instant::now()));
        }
    }).is_err() {
        *cache = None;
        return Some(false)
    }
    None
}

pub fn installed() -> bool { verification() == Some(true) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_requires_the_runtime_and_matching_protocol_before_devices() {
        let dir = Folder::new().unwrap();
        let voice = dir.0.join("codex-resources").join("voice");
        let dll = voice.join("bin").join("gstreamer-1.0-0.dll");
        for file in [dir.0.join("bin").join("codex.exe"), voice.join("bin").join("codex-voice-host.exe"), voice.join("manifest.json")] {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            let meta = json!({"schemaVersion":1,"voiceTarget":"x86_64-pc-windows-msvc","buildCommit":"a".repeat(40)});
            crate::atomic_file::write(&file, meta.to_string().as_bytes(), crate::atomic_file::PRIVATE).unwrap();
        }
        assert!(Package::at(&dir.0, true).is_none());
        crate::atomic_file::write(&dll, b"runtime", crate::atomic_file::PRIVATE).unwrap();
        let package = Package::at(&dir.0, true).unwrap();
        for fail in [Some("ready"), Some("runtimeReady"), None] {
            let mut replies = vec![];
            let ok = package.initialize(|v, reply| {
                if replies.is_empty() { assert_eq!(v["protocol"], 1); assert_eq!(v["buildCommit"], "a".repeat(40)); }
                if Some(reply) == fail { return Err("unavailable") }
                replies.push(reply);
                Ok(json!({"type":reply}))
            });
            assert_eq!(ok.is_ok(), fail.is_none());
            if fail.is_none() { assert_eq!(replies, ["ready","runtimeReady"]); }
        }
        std::fs::remove_dir_all(&dir.0).unwrap();
    }
}
