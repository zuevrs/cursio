//! Tailscale status reader and classification for unreachable computers.
//!
//! Asked at most once per failure episode on a background thread with a 2-second limit;
//! never on the UI thread, never in a loop, and silent when Tailscale is not installed.

use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::ffi::{OsStr, OsString};
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::server::threads;

const STATUS_TIMEOUT: Duration = Duration::from_secs(2);
const MACOS_TAILSCALE_APP: &str = "/Applications/Tailscale.app/Contents/MacOS/Tailscale";

#[derive(Deserialize)]
struct StatusDoc {
    #[serde(rename = "BackendState", default)]
    backend_state: Option<String>,
    #[serde(rename = "Peer", default)]
    peer: Option<BTreeMap<String, PeerNode>>,
}

#[derive(Deserialize)]
struct PeerNode {
    #[serde(rename = "HostName", default)]
    host_name: String,
    #[serde(rename = "DNSName", default)]
    dns_name: String,
    #[serde(rename = "TailscaleIPs", default)]
    tailscale_ips: Vec<String>,
    #[serde(rename = "Online", default)]
    online: bool,
}

type Waiter = Box<dyn FnOnce(Option<String>) + Send>;

enum Episode {
    Running(Vec<Waiter>),
    Done(Option<String>),
}

fn episodes() -> &'static Mutex<HashMap<String, Episode>> {
    static STATE: OnceLock<Mutex<HashMap<String, Episode>>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Clears the failure-episode state and note for `machine` when a connection succeeds or a fresh retry is requested.
pub fn clear_episode(machine: &str) {
    let key = machine.trim();
    if key.is_empty() {
        return;
    }
    episodes()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(key);
}

/// Returns the Tailscale classification note recorded for `machine` in its current failure episode, if any.
pub fn note_for(machine: &str) -> Option<String> {
    let key = machine.trim();
    if key.is_empty() {
        return None;
    }
    match episodes()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(key)
    {
        Some(Episode::Done(note)) => note.clone(),
        _ => None,
    }
}

/// Asks `tailscale status --json` at most once per failure episode for `machine` on a background thread
/// with a 2-second timeout. If a query for this episode is already in flight, registers `on_done` to run
/// when it finishes; if it already completed in this episode, returns immediately without spawning again.
pub fn ask_once(machine: &str, host: &str, on_done: impl FnOnce(Option<String>) + Send + 'static) {
    let name = machine.trim().to_string();
    let host = host.trim().to_string();
    if name.is_empty() || host.is_empty() {
        return;
    }
    {
        let mut state = episodes().lock().unwrap_or_else(|e| e.into_inner());
        match state.get_mut(&name) {
            Some(Episode::Done(_)) => return,
            Some(Episode::Running(waiters)) => {
                waiters.push(Box::new(on_done));
                return;
            }
            None => {
                state.insert(name.clone(), Episode::Running(vec![Box::new(on_done)]));
            }
        }
    }
    let (for_thread, for_failure) = (name.clone(), name);
    let started = threads::named("tailscale status".into()).spawn(move || {
        let name = for_thread;
        // A thread that dies leaves an episode that runs for ever.
        let _dies = threads::on_panic({
            let name = name.clone();
            move || forget_running(&name)
        });
        let note = query_status(&name, &host);
        let waiters = end_episode(&name, note.clone());
        for waiter in waiters {
            waiter(note.clone());
        }
    });
    if started.is_err() {
        forget_running(&for_failure);
    }
}

/// Takes back the episode of `name` when it still runs and the thread that was to end it could not be made or died: the next ask starts it again, where it would else add its waiter to a
/// list that nothing tells. What waited in it is let go of, and not told, once the lock is let go of.
fn forget_running(name: &str) {
    let forgotten = {
        let mut state = episodes().lock().unwrap_or_else(|e| e.into_inner());
        if matches!(state.get(name), Some(Episode::Running(_))) { state.remove(name) } else { None }
    };
    drop(forgotten);
}

/// Writes the answer of a query down as the end of the episode of `name` and gives back the ones that waited for it, to be told. Only an episode that is still running takes
/// an answer: one that `clear_episode` ended (the connection came up while the query was on the way) or that another query of the name has answered has no one to be answered,
/// and what is put down for it would stand for the next failure, which `ask_once` finds done and asks nothing for.
fn end_episode(name: &str, note: Option<String>) -> Vec<Waiter> {
    let mut state = episodes().lock().unwrap_or_else(|e| e.into_inner());
    let Some(episode) = state.get_mut(name) else { return Vec::new() };
    if !matches!(episode, Episode::Running(_)) {
        return Vec::new();
    }
    match std::mem::replace(episode, Episode::Done(note)) {
        Episode::Running(waiters) => waiters,
        Episode::Done(_) => Vec::new(),
    }
}

fn query_status(name: &str, host: &str) -> Option<String> {
    let bin = find_tailscale_binary()?;
    let json = run_status_json(&bin, STATUS_TIMEOUT)?;
    classify_status(&json, name, host)
}

fn find_tailscale_binary() -> Option<PathBuf> {
    let installed = if cfg!(windows) { installed_dirs(|name| std::env::var_os(name)) } else { Vec::new() };
    if let Some(found) = find_in(std::env::var_os("PATH").as_deref(), &installed) {
        return Some(found);
    }
    if std::env::var_os("CURSIO_SCRIPT").is_none() {
        let app = PathBuf::from(MACOS_TAILSCALE_APP);
        if is_executable(&app) {
            return Some(app);
        }
    }
    None
}

/// The program in the first folder that has it: the folders of the PATH (the ones named from the root only, `agents::path_dirs`), then the ones its installer
/// makes (`installed_dirs`), for a PATH that was made before it was installed, as an app opened from the Start menu or the Dock may have.
fn find_in(path: Option<&OsStr>, installed: &[PathBuf]) -> Option<PathBuf> {
    let on_path = path.map(crate::agents::path_dirs).unwrap_or_default();
    on_path.iter().chain(installed.iter().filter(|dir| dir.is_absolute())).find_map(|dir| program_in(dir))
}

/// `tailscale` in a folder: a file that can be run, and for Windows the `tailscale.exe` that it is.
fn program_in(dir: &Path) -> Option<PathBuf> {
    let candidate = dir.join("tailscale");
    if !is_executable(&candidate) {
        return None;
    }
    Some(if cfg!(windows) { candidate.with_extension("exe") } else { candidate })
}

/// Where the installer of Tailscale for Windows puts `tailscale.exe`: `Tailscale` in the `Program Files` that Windows says (`ProgramFiles`, and `ProgramW6432`
/// for a program that is not of the bits of the system), and in the `Program Files` of `C:` whatever it says. `var` is how an environment variable is read.
fn installed_dirs(var: impl Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    let said = ["ProgramFiles", "ProgramW6432"].into_iter().filter_map(|name| var(name).map(PathBuf::from)).filter(|base| base.is_absolute());
    let mut dirs: Vec<PathBuf> = said.map(|base| base.join("Tailscale")).collect();
    dirs.push(PathBuf::from(r"C:\Program Files\Tailscale"));
    let mut seen = Vec::new();
    dirs.retain(|dir| {
        let new = !seen.contains(dir);
        seen.push(dir.clone());
        new
    });
    dirs
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use crate::os_fs::PermissionsExt as _;
    std::fs::metadata(path)
        .map(|meta| meta.is_file() && (meta.permissions().mode() & 0o111) != 0)
        .unwrap_or(false)
}

/// Windows has no execute bit: a program is a file that the system runs, which is one with the extension `.exe` (`program_in` names the file
/// with it).
#[cfg(windows)]
fn is_executable(path: &Path) -> bool {
    path.with_extension("exe").is_file()
}

fn run_status_json(bin: &Path, timeout: Duration) -> Option<String> {
    let mut child = crate::os_exec::command(bin)
        .arg("status")
        .arg("--json")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let (tx, rx) = std::sync::mpsc::channel();
    let _ = std::thread::Builder::new()
        .name("tailscale stdout".into())
        .spawn(move || {
            let mut buf = String::new();
            let _ = stdout.read_to_string(&mut buf);
            let _ = tx.send(buf);
        });

    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    return None;
                }
                return rx.recv_timeout(Duration::from_millis(200)).ok();
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

fn extract_ssh_target(host: &str) -> &str {
    let s = host.trim();
    let s = s.strip_prefix("ssh://").unwrap_or(s);
    let s = match s.rsplit_once('@') {
        Some((_, after)) => after,
        None => s,
    };
    let s = if let Some(bracketed) = s.strip_prefix('[') {
        bracketed.split(']').next().unwrap_or(s)
    } else if s.matches(':').count() == 1 {
        s.split(':').next().unwrap_or(s)
    } else {
        s
    };
    s.trim_end_matches('.')
}

fn peer_matches(peer: &PeerNode, target: &str) -> bool {
    if target.is_empty() {
        return false;
    }
    if peer.host_name.trim_end_matches('.').eq_ignore_ascii_case(target) {
        return true;
    }
    let dns = peer.dns_name.trim_end_matches('.');
    if !dns.is_empty() {
        if dns.eq_ignore_ascii_case(target) {
            return true;
            }
        if let Some((short, _)) = dns.split_once('.')
            && short.eq_ignore_ascii_case(target)
        {
            return true;
        }
    }
    peer.tailscale_ips
        .iter()
        .any(|ip| ip.trim().eq_ignore_ascii_case(target))
}

fn peer_ipv4(peer: &PeerNode) -> Option<&str> {
    peer.tailscale_ips
        .iter()
        .map(|s| s.trim())
        .find(|ip| !ip.is_empty() && !ip.contains(':'))
        .or_else(|| peer.tailscale_ips.first().map(|s| s.trim()).filter(|s| !s.is_empty()))
}

/// What this Mac's own Tailscale says of itself when it is not `Running`, in the words of what is true: a Tailscale that is signed out is not off, and nor is one that
/// waits for an admin to approve this Mac or one that is still coming up, and each has a different thing to do (sign in, ask, wait). A state that is none of these (`Stopped`,
/// `NoState`, and a word of a newer Tailscale) is told as off, as it always was.
fn backend_words(state: &str) -> String {
    let here = crate::os_words::system_words("this Mac");
    match state {
        "NeedsLogin" => format!("Tailscale is signed out on {here}"),
        "NeedsMachineAuth" => format!("Tailscale on {here} waits for an admin of your tailnet to approve it"),
        "Starting" => format!("Tailscale is starting on {here}"),
        _ => format!("Tailscale is off on {here}"),
    }
}

/// Pure parser of `tailscale status --json` output for a machine named `name` with ssh `host`.
pub fn classify_status(json: &str, name: &str, host: &str) -> Option<String> {
    let trimmed = json.trim();
    if trimmed.is_empty() {
        return None;
    }
    let doc: StatusDoc = serde_json::from_str(trimmed).ok()?;
    let backend = doc.backend_state.as_deref().map(str::trim).unwrap_or("");
    if !backend.is_empty() && backend != "Running" {
        return Some(backend_words(backend));
    }
    let peers = doc.peer?;
    let target = extract_ssh_target(host);
    let matched = peers
        .values()
        .find(|peer| peer_matches(peer, target) || peer_matches(peer, name.trim().trim_end_matches('.')))?;
    let display_name = name.trim();
    if !matched.online {
        Some(format!("{display_name} is asleep or off (Tailscale lists it as offline)"))
    } else {
        let ip = peer_ipv4(matched)?;
        Some(format!(
            "{display_name} is on Tailscale at {ip}; the ssh name in your config is not reaching it"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stopped_backend_reports_tailscale_is_off_on_this_mac() {
        let json = r#"{
            "BackendState": "Stopped",
            "Peer": {}
        }"#;
        assert_eq!(
            classify_status(json, "box", "me@box"),
            Some("Tailscale is off on this Mac".to_string())
        );
    }

    #[test]
    fn a_signed_out_tailscale_says_it_is_signed_out_and_not_that_it_is_off() {
        let json = r#"{
            "BackendState": "NeedsLogin",
            "Peer": {}
        }"#;
        assert_eq!(
            classify_status(json, "box", "me@box"),
            Some("Tailscale is signed out on this Mac".to_string())
        );
    }

    #[test]
    fn a_tailscale_that_waits_for_an_admin_says_it_waits_for_approval() {
        let json = r#"{
            "BackendState": "NeedsMachineAuth",
            "Peer": {}
        }"#;
        assert_eq!(
            classify_status(json, "box", "me@box"),
            Some("Tailscale on this Mac waits for an admin of your tailnet to approve it".to_string())
        );
    }

    #[test]
    fn a_tailscale_that_is_coming_up_says_it_is_starting_and_a_state_nobody_named_stays_off() {
        let starting = r#"{
            "BackendState": "Starting",
            "Peer": {}
        }"#;
        assert_eq!(
            classify_status(starting, "box", "me@box"),
            Some("Tailscale is starting on this Mac".to_string())
        );
        let unknown = r#"{
            "BackendState": "SomethingNewer",
            "Peer": {}
        }"#;
        assert_eq!(
            classify_status(unknown, "box", "me@box"),
            Some("Tailscale is off on this Mac".to_string())
        );
    }

    #[test]
    fn offline_peer_matches_by_hostname_dnsname_user_at_host_and_tailscale_ip() {
        let json = r#"{
            "BackendState": "Running",
            "Peer": {
                "nodekey:abc": {
                    "HostName": "devbox",
                    "DNSName": "devbox.tail1234.ts.net.",
                    "TailscaleIPs": ["100.64.0.7", "fd7a:115c:a1e0::7"],
                    "Online": false
                }
            }
        }"#;
        let expected = Some("box is asleep or off (Tailscale lists it as offline)".to_string());
        // Match by HostName
        assert_eq!(classify_status(json, "box", "devbox"), expected);
        // Match by user@host
        assert_eq!(classify_status(json, "box", "casey@devbox"), expected);
        // Match by short DNSName
        assert_eq!(classify_status(json, "box", "devbox.tail1234.ts.net"), expected);
        // Match by full DNSName. with trailing dot
        assert_eq!(classify_status(json, "box", "me@devbox.tail1234.ts.net."), expected);
        // Match by TailscaleIPs entry
        assert_eq!(classify_status(json, "box", "me@100.64.0.7"), expected);
        assert_eq!(classify_status(json, "box", "fd7a:115c:a1e0::7"), expected);
    }

    #[test]
    fn online_peer_reports_tailscale_ipv4_when_ssh_name_is_not_reaching_it() {
        let json = r#"{
            "BackendState": "Running",
            "Peer": {
                "nodekey:abc": {
                    "HostName": "devbox",
                    "DNSName": "devbox.tail1234.ts.net.",
                    "TailscaleIPs": ["100.64.0.7", "fd7a:115c:a1e0::7"],
                    "Online": true
                }
            }
        }"#;
        assert_eq!(
            classify_status(json, "box", "me@devbox"),
            Some("box is on Tailscale at 100.64.0.7; the ssh name in your config is not reaching it".to_string())
        );
    }

    #[test]
    fn unknown_peer_malformed_json_and_empty_output_return_none() {
        let json = r#"{
            "BackendState": "Running",
            "Peer": {
                "nodekey:abc": {
                    "HostName": "devbox",
                    "DNSName": "devbox.tail1234.ts.net.",
                    "TailscaleIPs": ["100.64.0.7"],
                    "Online": false
                }
            }
        }"#;
        assert_eq!(classify_status(json, "other", "me@unknown-host"), None);
        assert_eq!(classify_status("not json {", "box", "me@devbox"), None);
        assert_eq!(classify_status("", "box", "box"), None);
    }

    /// The program of this system in a folder, made (as a file that can be run, empty).
    fn put_program(dir: &Path) -> PathBuf {
        std::fs::create_dir_all(dir).unwrap();
        let file = dir.join(if cfg!(windows) { "tailscale.exe" } else { "tailscale" });
        std::fs::write(&file, b"").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        file
    }

    #[test]
    fn the_program_is_found_on_the_path_and_where_its_installer_puts_it_when_the_path_has_not_got_it() {
        let scratch = crate::testkit::scratch::Scratch::new("tailscale-find");
        let tree = scratch.create().to_path_buf();
        let (empty, on_path) = (tree.join("empty"), tree.join("bin"));
        std::fs::create_dir_all(&empty).unwrap();
        let on_path_program = put_program(&on_path);
        let installed_program = put_program(&tree.join("Program Files").join("Tailscale"));
        let path = std::env::join_paths([&empty, &on_path]).unwrap();
        let installed = installed_dirs(|name| (name == "ProgramFiles").then(|| tree.join("Program Files").into_os_string()));
        // On the PATH: in the first folder of it that has it, and the installer's folder is not looked in while the PATH has it.
        assert_eq!(find_in(Some(&path), &installed), Some(on_path_program.clone()));
        assert_eq!(find_in(Some(&path), &[]), Some(on_path_program));
        // Not on it (a PATH made before the install): where the installer put it.
        let without = std::env::join_paths([&empty]).unwrap();
        assert_eq!(find_in(Some(&without), &installed), Some(installed_program.clone()));
        assert_eq!(find_in(None, &installed), Some(installed_program));
        // Nowhere: none, and a folder that is not named from the root is no place.
        assert_eq!(find_in(Some(&without), &[]), None);
        assert_eq!(find_in(None, &[PathBuf::from("Tailscale")]), None);
    }

    #[cfg(windows)]
    #[test]
    fn the_folders_of_the_installer_are_the_program_files_that_windows_says_and_the_one_of_c() {
        let program_files = |name: &str| (name == "ProgramFiles" || name == "ProgramW6432").then(|| OsString::from(r"D:\Programs"));
        assert_eq!(installed_dirs(program_files), [PathBuf::from(r"D:\Programs\Tailscale"), PathBuf::from(r"C:\Program Files\Tailscale")]);
        assert_eq!(installed_dirs(|_| None), [PathBuf::from(r"C:\Program Files\Tailscale")]);
        assert_eq!(installed_dirs(|_| Some(OsString::from(r"C:\Program Files"))), [PathBuf::from(r"C:\Program Files\Tailscale")]);
        assert_eq!(installed_dirs(|_| Some(OsString::from("Program Files"))), [PathBuf::from(r"C:\Program Files\Tailscale")], "a relative one is no place");
    }
}

#[cfg(test)]
mod episode_tests;
