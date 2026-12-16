//! Plugin installation (`cursio plugin install`), updates (`update`), snapshots and rollback
//! (`rollback`), remote staleness checks (`outdated`), and catalog search (`search`).
//!
//! All git operations invoke the system `git` binary with `GIT_TERMINAL_PROMPT=0`,
//! `-c core.hooksPath=` the null device of the system (`/dev/null`, `NUL` on Windows, so repository hooks never execute),
//! on Windows `-c credential.helper=` (no helper opens a window), `Stdio::piped()`,
//! `.process_group(0)`, and a hard timeout that kills the entire process group on expiry.

use crate::config::{self, Config};
use crate::plugin_host::{
    self, Budgets, is_valid_plugin_id, kill_process_group, now_ms, parse_manifest,
    read_source_record, source_record_path, write_source_record,
};
use crate::plugin_proto::{PROTOCOL_VERSION, PluginManifest, PluginSource};
use crate::procinfo::home;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Maximum total size of a cloned or copied plugin directory (50 MiB).
pub const MAX_TOTAL_BYTES: u64 = 50 * 1024 * 1024;

/// Maximum size of any single file inside a plugin directory (20 MiB).
pub const MAX_SINGLE_FILE_BYTES: u64 = 20 * 1024 * 1024;

/// Default timeout for a `git clone` or `git fetch` subprocess (120 seconds).
pub const GIT_TIMEOUT: Duration = Duration::from_secs(120);

/// Default timeout for a `git ls-remote` check (30 seconds).
pub const LS_REMOTE_TIMEOUT: Duration = Duration::from_secs(30);

/// Maximum number of snapshots retained per plugin under `<data_dir>/plugins/.snapshots/<id>/`.
pub const MAX_SNAPSHOTS_PER_PLUGIN: usize = 3;

/// Maximum number of entries loaded from a single catalog `index.toml`.
pub const MAX_CATALOG_ENTRIES: usize = 500;

/// Freshness window for cached git catalogs before automatic refresh (1 hour).
pub const CATALOG_TTL_SECS: u64 = 3600;

/// Whether a catalog that its stamp says was fetched at `fetched` (seconds since 1970) is still young at `now`. A stamp after `now` (the clock
/// was put back, or the folder came from a computer that runs ahead) is not young: counted as no age at all it would hold the catalog as it
/// stands until the clock caught up with the stamp.
fn catalog_is_young(fetched: u64, now: u64) -> bool {
    fetched <= now && now - fetched < CATALOG_TTL_SECS
}

static STAGING_SEQ: AtomicU64 = AtomicU64::new(1);

/// Options governing plugin installation, update, and catalog resolution.
#[derive(Clone, Debug)]
pub struct InstallOptions {
    pub plugins_dir: PathBuf,
    pub data_dir: PathBuf,
    pub catalogs: Vec<String>,
    pub from_pane: bool,
    pub max_total_bytes: u64,
    pub max_file_bytes: u64,
    pub git_timeout: Duration,
    pub budgets: Budgets,
}

impl InstallOptions {
    pub fn from_env_and_config(cfg: &Config, from_pane: bool) -> Self {
        InstallOptions {
            plugins_dir: config::plugins_dir(),
            data_dir: config::data_dir(),
            catalogs: cfg.plugins.catalogs.clone(),
            from_pane,
            max_total_bytes: MAX_TOTAL_BYTES,
            max_file_bytes: MAX_SINGLE_FILE_BYTES,
            git_timeout: GIT_TIMEOUT,
            budgets: Budgets::default(),
        }
    }
}

use crate::fuzzy::{Cand as RankCand, rank as rank_cands};

/// Result of a completed `install_plugin` operation.
#[derive(Clone, Debug)]
pub struct InstallOutcome {
    pub id: String,
    pub manifest: PluginManifest,
    // Read only by the tests.
    #[cfg(test)]
    pub source: PluginSource,
    pub summary_text: String,
}

/// One entry in a catalog `index.toml` (`[[plugin]]`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogEntry {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub source: String,
    #[serde(rename = "ref", default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub catalog: String,
}

#[derive(Clone, Debug)]
enum ResolvedSource {
    Git {
        url: String,
        label: Option<String>,
        expected_id: Option<String>,
        default_ref: Option<String>,
    },
    Folder {
        path: PathBuf,
        expected_id: Option<String>,
    },
}

/// Strict `[a-z0-9][a-z0-9-]{0,39}` check required by `install`.
pub fn is_strict_install_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    if bytes.is_empty() || bytes.len() > 40 {
        return false;
    }
    let first = bytes[0];
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return false;
    }
    bytes[1..]
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

/// A plugin lives in the folder of its id, and Windows keeps `aux`, `con`, `nul`, `prn`, `com1` to `com9` and `lpt1` to `lpt9` for devices: a folder of such a name is no folder
/// there (making one says that it was made, and nothing is in it), so a plugin of that id is refused where it is staged, in words, before anything is moved. The rule of the
/// id (`is_strict_install_id`) is not widened for it: a catalog that lists such a plugin is still a catalog. `windows` says the system, so that every system runs the rule.
fn refuse_a_device_id(id: &str, windows: bool) -> Result<(), String> {
    if windows && crate::os_fs::names_a_device(id) {
        return Err(format!("line 1: id `{id}` is a name that Windows keeps for a device, so no folder can be called that there"));
    }
    Ok(())
}

/// What tells a folder of an address or a path from the one before it: `/` in a git address and on every system, and `\` too in a path of Windows.
const FOLDER_SEPARATORS: &[char] = if cfg!(windows) { &['/', '\\'] } else { &['/'] };

/// Extracts the expected plugin folder/id stem from a git URL or filesystem path.
pub fn source_folder_stem(raw: &str) -> Option<String> {
    let trimmed = raw
        .trim()
        .trim_end_matches(FOLDER_SEPARATORS)
        .trim_end_matches(".git")
        .trim_end_matches(FOLDER_SEPARATORS);
    let after_colon = if trimmed.starts_with("git@") {
        trimmed.split_once(':').map(|(_, p)| p).unwrap_or(trimmed)
    } else {
        trimmed
    };
    let stem = after_colon.rsplit(FOLDER_SEPARATORS).next()?.trim();
    if stem.is_empty() {
        None
    } else {
        Some(stem.to_string())
    }
}

fn expand_tilde(raw: &str) -> PathBuf {
    if let Some(rest) = crate::os_paths::tilde_below(raw) {
        crate::os_paths::below(&home().unwrap_or_default(), rest)
    } else if raw == "~" {
        home().unwrap_or_default()
    } else {
        PathBuf::from(raw)
    }
}

fn is_git_repo_dir(path: &Path) -> bool {
    if path.join(".git").exists() {
        return true;
    }
    path.join("HEAD").is_file() && path.join("objects").is_dir() && !path.join("plugin.toml").is_file()
}

fn is_git_url(raw: &str) -> bool {
    raw.starts_with("https://")
        || raw.starts_with("http://")
        || raw.starts_with("ssh://")
        || raw.starts_with("git://")
        || raw.starts_with("file://")
        || raw.starts_with("git@")
}

fn is_owner_repo_shorthand(raw: &str) -> bool {
    let Some((owner, repo)) = raw.split_once('/') else {
        return false;
    };
    if owner.is_empty() || repo.is_empty() || repo.contains('/') {
        return false;
    }
    if owner.starts_with('.') || repo.starts_with('.') || raw.contains("..") {
        return false;
    }
    owner
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
        && repo
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
}

fn validate_ref_arg(ref_: &str) -> Result<(), String> {
    let trimmed = ref_.trim();
    if trimmed.is_empty() {
        return Err("git ref must not be empty".to_string());
    }
    if trimmed.starts_with('-') {
        return Err(format!("invalid git ref `{trimmed}`"));
    }
    if trimmed.contains("..") || trimmed.chars().any(char::is_control) {
        return Err(format!("invalid git ref `{trimmed}`: contains `..` or control characters"));
    }
    Ok(())
}

/// What a source that goes up a folder is told. The sentences below and this one are what the Plugins page shows under its field, so
/// they say what happened in plain words and what to give instead: no config key, no backticks, no command to type.
const SOURCE_GOES_UP: &str = "Give the whole path: a source cannot use \u{201c}..\u{201d} to go up a folder";
/// What an empty source is told (the page does not send one, but the command line and an agent's tool can).
const SOURCE_EMPTY: &str = "Nothing to install from: give a git address, owner/repo, a folder or a catalog name";
/// What a name is told when there is no catalog to look it up in. One spelling, `catalog`, in every word of the plugin commands, their
/// config key (`[plugins] catalogs`) and the docs (fix132 r3, F22: the sentences said `catalogue`, the key and the code said `catalog`).
const NO_CATALOG: &str = "No catalog is set up yet: give a git address, owner/repo or a folder";

fn resolve_source(raw: &str, opts: &InstallOptions) -> Result<ResolvedSource, String> {
    let s = raw.trim();
    if s.is_empty() {
        return Err(SOURCE_EMPTY.to_string());
    }
    if s.split(['/', '\\']).any(|seg| seg == "..") {
        return Err(SOURCE_GOES_UP.to_string());
    }

    if is_git_url(s) {
        if let Some(file_path) = s.strip_prefix("file://")
            && Path::new(file_path).components().any(|c| matches!(c, Component::ParentDir))
        {
            return Err(SOURCE_GOES_UP.to_string());
        }
        return Ok(ResolvedSource::Git {
            url: s.to_string(),
            label: None,
            expected_id: source_folder_stem(s),
            default_ref: None,
        });
    }

    let expanded = expand_tilde(s);
    if expanded.exists() || crate::os_paths::is_rooted(s) || s.starts_with("./") || (cfg!(windows) && s.starts_with(".\\")) || crate::os_paths::tilde_below(s).is_some() {
        if !expanded.exists() {
            return Err("That folder does not exist".to_string());
        }
        let canon = crate::os_fs::canonical(&expanded).unwrap_or(expanded);
        let expected_id = source_folder_stem(s).or_else(|| {
            canon
                .file_name()
                .map(|n| n.to_string_lossy().trim_end_matches(".git").to_string())
        });
        if is_git_repo_dir(&canon) {
            return Ok(ResolvedSource::Git {
                url: canon.to_string_lossy().into_owned(),
                label: None,
                expected_id,
                default_ref: None,
            });
        }
        if canon.is_dir() {
            return Ok(ResolvedSource::Folder {
                path: canon,
                expected_id,
            });
        }
        return Err("That is not a folder or a git repository".to_string());
    }

    if !s.contains('/') {
        // Bare NAME: resolve in configured catalogs.
        return resolve_bare_name_in_catalogs(s, opts);
    }

    if is_owner_repo_shorthand(s) {
        let repo = s.split_once('/').map(|(_, r)| r.trim_end_matches(".git").to_string());
        return Ok(ResolvedSource::Git {
            url: format!("https://github.com/{s}"),
            label: Some(s.trim_end_matches(".git").to_string()),
            expected_id: repo,
            default_ref: None,
        });
    }

    Err("That is not a git address, owner/repo, folder or catalog name".to_string())
}

fn resolve_bare_name_in_catalogs(name: &str, opts: &InstallOptions) -> Result<ResolvedSource, String> {
    if opts.catalogs.is_empty() {
        return Err(NO_CATALOG.to_string());
    }
    let (entries, _warnings) = load_all_catalogs(opts, false);
    let matches: Vec<&CatalogEntry> = entries.iter().filter(|e| e.id == name).collect();
    match matches.as_slice() {
        [] => Err(format!("No plugin called \u{201c}{name}\u{201d} in your catalogs")),
        [only] => {
            let mut resolved = resolve_source(&only.source, &InstallOptions {
                catalogs: Vec::new(),
                ..opts.clone()
            })?;
            match &mut resolved {
                ResolvedSource::Git {
                    expected_id,
                    default_ref,
                    ..
                } => {
                    *expected_id = Some(only.id.clone());
                    if default_ref.is_none() {
                        *default_ref = only.reference.clone();
                    }
                }
                ResolvedSource::Folder { expected_id, .. } => {
                    *expected_id = Some(only.id.clone());
                }
            }
            Ok(resolved)
        }
        [first, second, ..] => Err(format!(
            "\u{201c}{name}\u{201d} is in both \u{201c}{}\u{201d} and \u{201c}{}\u{201d}: install it by its git address instead",
            first.catalog, second.catalog
        )),
    }
}

/// Runs `git` with `GIT_TERMINAL_PROMPT=0`, `-c core.hooksPath=` the null device of the system (`git_leading_args`), `Stdio::piped()`,
/// `.process_group(0)`, and a hard timeout that kills the process group on expiry. The program is the git that `disk::git` found, run by
/// its way from the root; where none is found nothing is run (fix114 q1).
pub fn run_git_command(args: &[&str], cwd: Option<&Path>, timeout: Duration) -> Result<String, String> {
    run_git_with(crate::disk::git(), std::env::var_os("PATH"), args, cwd, timeout)
}

/// The arguments that stand before what is asked of git, whatever that is: no hook of the repository runs (`core.hooksPath` is the null device of the system, `/dev/null` on a Unix and
/// `NUL` on Windows), no file system monitor is started, and a clone from a folder is allowed. On Windows no credential helper is asked either: the Git for Windows that a PC has names
/// `helper-selector` in its system config, which opens a window to ask which account to use, and a clone or a fetch of the installer must never wait for a person at a window (nothing
/// here may ask for one: `GIT_TERMINAL_PROMPT=0` and `GIT_ASKPASS` do not stop it). An empty `credential.helper` clears the list of helpers, the system's too. A Unix has no such helper in
/// the config of git as it is given, and keeps what its system has.
pub(crate) fn git_leading_args(windows: bool) -> Vec<String> {
    let mut args = vec![
        "-c".to_string(),
        format!("core.hooksPath={}", crate::os_paths::null_device()),
        "-c".to_string(),
        "core.fsmonitor=false".to_string(),
        "-c".to_string(),
        "protocol.file.allow=always".to_string(),
    ];
    if windows {
        args.extend(["-c".to_string(), "credential.helper=".to_string()]);
    }
    args
}

/// The command that `run_git_with` starts, built and not started: the program, the environment that it is given whole (nothing of ours is added), the arguments that
/// stand before the ones that were asked for, and the folder it works in. A test reads the list of its arguments and runs none of it.
pub(crate) fn git_command(git: &Path, env_vars: &BTreeMap<String, String>, args: &[&str], cwd: Option<&Path>) -> std::process::Command {
    let mut cmd = crate::os_exec::command(git);
    cmd.env_clear()
        .envs(env_vars)
        .args(git_leading_args(cfg!(windows)))
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    crate::os_process::own_group(&mut cmd);
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    cmd
}

/// The whole environment that git is given to install a plugin: a few of the person's own that a program needs to find its way (`helper_env_names`), the PATH that is passed, and what keeps a
/// prompt, a window of a credential manager and an editor from waiting for a person who is not there. Nothing else of the person's is handed on, so that a variable of a shell that changes how git
/// answers (`GIT_EXTERNAL_DIFF`, `GIT_DIR`) is not one of them.
pub(crate) fn git_environment(path: Option<std::ffi::OsString>) -> BTreeMap<String, String> {
    let mut env_vars = BTreeMap::new();
    for key in crate::os_paths::helper_env_names() {
        if let Ok(val) = std::env::var(key) {
            env_vars.insert(key.to_string(), val);
        }
    }
    if let Some(path) = path {
        // Git starts programs by name too (ssh, a credential helper), and a folder of the PATH that is not named from the root is, to
        // a child that starts in the plugin's clone, a folder of the clone: its own file would run.
        let kept = std::env::join_paths(crate::agents::path_dirs(&path)).unwrap_or_default();
        env_vars.insert("PATH".to_string(), kept.to_string_lossy().into_owned());
    }
    for (key, value) in crate::gitops::NO_ASKING {
        env_vars.insert(key.to_string(), value.to_string());
    }
    env_vars.insert("GIT_ASKPASS".to_string(), "echo".to_string());
    env_vars.insert("LC_ALL".to_string(), "C".to_string());
    env_vars
}

/// `run_git_command` with the git that was found and the PATH of the process handed in, so that a test needs no change of the environment.
fn run_git_with(
    git: Option<PathBuf>,
    path: Option<std::ffi::OsString>,
    args: &[&str],
    cwd: Option<&Path>,
    timeout: Duration,
) -> Result<String, String> {
    let env_vars = git_environment(path);

    // A git that nobody found is not started as the bare name `git`: the system would look that up on the PATH of whatever started Cursio.
    let git_bin = git.ok_or_else(|| crate::disk::GIT_NOT_INSTALLED.to_string())?;
    let mut cmd = git_command(&git_bin, &env_vars, args, cwd);

    let mut child = cmd.spawn().map_err(|e| crate::io_words::not_started("git", &e))?;
    let pid = child.id();
    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();

    let out_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut out) = stdout_pipe {
            let _ = out.read_to_end(&mut buf);
        }
        String::from_utf8_lossy(&buf).into_owned()
    });
    let err_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut err) = stderr_pipe {
            let _ = err.read_to_end(&mut buf);
        }
        String::from_utf8_lossy(&buf).into_owned()
    });

    let start = Instant::now();
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {
                if start.elapsed() >= timeout {
                    timed_out = true;
                    break None;
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            Err(_) => break None,
        }
    };

    if timed_out {
        kill_process_group(pid, Some(child), Duration::from_millis(200));
        let _ = out_handle.join();
        let _ = err_handle.join();
        return Err(format!("git timed out after {}s", timeout.as_secs()));
    }

    let stdout = out_handle.join().unwrap_or_default();
    let stderr = err_handle.join().unwrap_or_default();
    let code = status.map(crate::pty::exit_code).unwrap_or(1);
    if code != 0 {
        return Err(failure_line(&stderr, &stdout));
    }
    Ok(stdout)
}

/// The line of what a failed git printed that a person is told: the last one. Git ends a failure of its transport with a trailer of its own (`fatal: Could not read from remote
/// repository.`, a blank line, `Please make sure you have the correct access rights` and `and the repository exists.`) that says nothing of the cause, and over ssh the last
/// line would be `and the repository exists.` for a key that was refused and for a network that did not answer alike. The cause is the line before the trailer
/// (`git@github.com: Permission denied (publickey).`, `ssh: connect to host github.com port 22: Operation timed out`).
fn failure_line(stderr: &str, stdout: &str) -> String {
    const TRAILER: [&str; 2] = ["please make sure you have the correct access rights", "and the repository exists."];
    const COULD_NOT_READ: &str = "fatal: could not read from remote repository.";
    let mut lines: Vec<&str> = stderr.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    while lines.last().is_some_and(|last| TRAILER.iter().any(|text| last.eq_ignore_ascii_case(text))) {
        lines.pop();
    }
    if lines.len() > 1 && lines.last().is_some_and(|last| last.eq_ignore_ascii_case(COULD_NOT_READ)) {
        lines.pop();
    }
    let said = lines.last().copied().or_else(|| stdout.lines().rev().map(str::trim).find(|line| !line.is_empty()));
    said.unwrap_or("git command failed").to_string()
}

fn make_staging_dir(data_dir: &Path) -> Result<PathBuf, String> {
    let base = data_dir.join("plugins").join(".staging");
    fs::create_dir_all(&base).map_err(|e| format!("create {}: {}", base.display(), crate::io_words::why(&e)))?;
    let seq = STAGING_SEQ.fetch_add(1, Ordering::Relaxed);
    let name = format!("stage-{}-{}-{seq}", std::process::id(), now_ms());
    let dir = base.join(name);
    if dir.exists() {
        let _ = fs::remove_dir_all(&dir);
    }
    Ok(dir)
}

fn remove_git_hooks(repo_dir: &Path) {
    let hooks_dir = repo_dir.join(".git").join("hooks");
    if hooks_dir.exists() {
        let _ = fs::remove_dir_all(&hooks_dir);
    }
}

/// The ref that a second, whole clone is made for after the first one (shallow, `--branch REF`) failed with `first_failure`, or none where there is no second clone. A shallow
/// clone cannot take a commit, and that is what the whole clone is for. Where nothing answered, or not in time, the whole clone would meet the same network, ask it for
/// more than the first did, and wait as long again (a person waits for it): the failure of the first is the answer.
fn ref_for_a_whole_clone<'a>(ref_: Option<&'a str>, first_failure: &str) -> Option<&'a str> {
    let said = first_failure.to_ascii_lowercase();
    let the_network = ["timed out", "could not resolve host", "network is unreachable", "no route to host", "connection refused", "failed to connect", "couldn't connect to server", "connection reset"];
    ref_.filter(|_| !the_network.iter().any(|words| said.contains(words)))
}

fn clone_git_to_staging(
    url: &str,
    ref_: Option<&str>,
    staging_dir: &Path,
    timeout: Duration,
) -> Result<String, String> {
    let staging_str = staging_dir.to_string_lossy().into_owned();
    if let Some(r) = ref_ {
        // The ref is not only what `--ref` said (which `install_plugin` has asked of already): a catalog entry has one of its own (128 letters)
        // and an old `source.json` keeps the one it was installed with. Git reads a word that begins with a dash as an option wherever it
        // stands, so `fetch origin --upload-pack=PROGRAM` below would run PROGRAM, as this person, for a source that is a folder of this
        // computer, before anything of the plugin has been looked at.
        validate_ref_arg(r)?;
    }
    let cloned = if let Some(r) = ref_ {
        run_git_command(
            &["clone", "--no-local", "--depth", "1", "--no-tags", "--branch", r, "--", url, &staging_str],
            None,
            timeout,
        )
    } else {
        run_git_command(
            &["clone", "--no-local", "--depth", "1", "--no-tags", "--", url, &staging_str],
            None,
            timeout,
        )
    };

    if let Err(first_err) = cloned {
        if let Some(r) = ref_for_a_whole_clone(ref_, &first_err) {
            let _ = fs::remove_dir_all(staging_dir);
            run_git_command(
                &["clone", "--no-local", "--no-tags", "--", url, &staging_str],
                None,
                timeout,
            )
            .map_err(|_| first_err.clone())?;
            let _ = run_git_command(&["fetch", "--depth", "1", "origin", r], Some(staging_dir), timeout);
            run_git_command(&["checkout", "--detach", r], Some(staging_dir), timeout)?;
        } else {
            return Err(first_err);
        }
    }

    remove_git_hooks(staging_dir);
    let rev = run_git_command(&["rev-parse", "HEAD"], Some(staging_dir), timeout)?;
    Ok(rev.trim().to_string())
}

/// Copies a directory tree into `dst`, preserving symlinks as symlinks so `validate_staged_plugin`
/// can inspect and reject outward-pointing symlinks. The trees that this copies are Cursio's own (a staged plugin, a snapshot); the folder
/// that a plugin is installed FROM is somebody else's and goes through `copy_source_tree`.
fn copy_tree_preserving_symlinks(src: &Path, dst: &Path) -> Result<(), String> {
    copy_tree(src, dst, src, None, &mut Copying::at(src))
}

/// What a copy does with a link that it meets, and the words that say what it left out.
mod links;

/// What a copy has taken so far, and what it left out.
#[derive(Default)]
struct Copying {
    bytes: u64,
    entries: usize,
    /// The links that were left out (`links::copy_link`).
    left_out: links::LeftOut,
    /// The folders that the copy is inside of by way of a link, as the system names them for good, beginning with the one that it began in: a link back to one of them, or to a folder that holds one, would be copied for ever.
    #[cfg(windows)]
    inside: Vec<PathBuf>,
}

impl Copying {
    /// The state of a copy that begins in the folder `root`.
    fn at(root: &Path) -> Copying {
        #[cfg(windows)]
        {
            Copying { inside: crate::os_fs::canonical(root).ok().into_iter().collect(), ..Copying::default() }
        }
        #[cfg(unix)]
        {
            let _ = root;
            Copying::default()
        }
    }
}

/// What the copy of a source folder is held to while it is made, so that a folder that is far too big is refused before it fills the disk and
/// not after the whole of it has been copied and measured: the same two caps as `validate_staged_plugin`, and a count of entries, which the
/// bytes do not see (a million empty files, a tree of folders).
#[derive(Clone, Copy, Debug)]
pub(crate) struct CopyLimits {
    pub max_total_bytes: u64,
    pub max_file_bytes: u64,
    pub max_entries: usize,
}

/// The most files, folders and links that a source folder may hold: a plugin has a few hundred, and one with `node_modules` a few thousand.
const MAX_COPIED_ENTRIES: usize = 50_000;

fn file_too_big(rel: &Path, len: u64, max_file_bytes: u64) -> String {
    format!(
        "refused: file `{}` is {:.1} MiB (at most {:.0} MiB allowed)",
        rel.display(),
        len as f64 / (1024.0 * 1024.0),
        max_file_bytes as f64 / (1024.0 * 1024.0),
    )
}

fn tree_too_big(total_bytes: u64, max_total_bytes: u64) -> String {
    format!(
        "refused: plugin is {:.1} MiB in all (at most {:.0} MiB allowed)",
        total_bytes as f64 / (1024.0 * 1024.0),
        max_total_bytes as f64 / (1024.0 * 1024.0),
    )
}

/// Copies the folder that a plugin is installed or updated FROM into `dst`. The folder is the person's to name (or a catalog entry's:
/// `~` and `/` are paths), so two things are asked that the tree copied by `copy_tree_preserving_symlinks` needs not: that `dst` is not
/// inside it (Cursio's own data folder is inside a home folder, and a copy of a folder into itself goes on until the path is too long), and
/// that the caps are counted as the copy is made.
pub(crate) fn copy_source_tree(src: &Path, dst: &Path, limits: CopyLimits) -> Result<links::LeftOut, String> {
    let from = crate::os_fs::canonical(src).map_err(|e| format!("resolve {}: {}", src.display(), crate::io_words::why(&e)))?;
    if let (Some(parent), Some(name)) = (dst.parent(), dst.file_name())
        && let Ok(parent) = crate::os_fs::canonical(parent)
        && parent.join(name).starts_with(&from)
    {
        return Err("refused: that folder holds the place where Cursio keeps its plugins and their data: give the folder of the plugin itself".to_string());
    }
    let mut copying = Copying::at(src);
    copy_tree(src, dst, src, Some(&limits), &mut copying)?;
    Ok(copying.left_out)
}

/// The one copy: `root` is the folder the copy began in (what a refusal names its files from), `limits` is the caps of a source folder
/// where there are some, and `copying` is what the copy has taken so far, as bytes and as entries, and what it left out.
fn copy_tree(src: &Path, dst: &Path, root: &Path, limits: Option<&CopyLimits>, copying: &mut Copying) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("create {}: {}", dst.display(), crate::io_words::why(&e)))?;
    let entries = fs::read_dir(src).map_err(|e| format!("read {}: {}", src.display(), crate::io_words::why(&e)))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("read entry in {}: {}", src.display(), crate::io_words::why(&e)))?;
        let name = entry.file_name();
        let src_path = entry.path();
        let dst_path = dst.join(&name);
        let meta = fs::symlink_metadata(&src_path)
            .map_err(|e| format!("stat {}: {}", src_path.display(), crate::io_words::why(&e)))?;
        let ft = meta.file_type();
        if let Some(limits) = limits {
            copying.entries += 1;
            if copying.entries > limits.max_entries {
                return Err(format!("refused: the folder holds more than {} files and folders", limits.max_entries));
            }
        }
        if ft.is_symlink() {
            links::copy_link(&src_path, &dst_path, root, limits, copying)?;
        } else if ft.is_dir() {
            copy_tree(&src_path, &dst_path, root, limits, copying)?;
        } else if ft.is_file() {
            copy_file(&src_path, &dst_path, meta.len(), root, limits, copying)?;
        }
    }
    Ok(())
}

/// One file of the copy, `len` bytes long: held to the caps of a source folder where there are some, and counted in what the copy has taken.
fn copy_file(src_path: &Path, dst_path: &Path, len: u64, root: &Path, limits: Option<&CopyLimits>, copying: &mut Copying) -> Result<(), String> {
    if let Some(limits) = limits {
        let rel = src_path.strip_prefix(root).unwrap_or(src_path);
        if len > limits.max_file_bytes {
            return Err(file_too_big(rel, len, limits.max_file_bytes));
        }
        copying.bytes = copying.bytes.saturating_add(len);
        if copying.bytes > limits.max_total_bytes {
            return Err(tree_too_big(copying.bytes, limits.max_total_bytes));
        }
    }
    fs::copy(src_path, dst_path)
        .map_err(|e| format!("copy {}: {}", src_path.display(), crate::io_words::why(&e)))?;
    Ok(())
}

fn lexical_normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Validates a staged plugin directory before moving it into `~/.config/cursio/plugins/<id>/`:
/// - no path with `..`,
/// - no symlink pointing outside the plugin root,
/// - total size <= `max_total_bytes` (50 MiB) and single file <= `max_file_bytes` (20 MiB),
/// - `plugin.toml` parses with `parse_manifest` (line-numbered error on failure),
/// - `manifest.id` matches `[a-z0-9][a-z0-9-]{0,39}` (and, on Windows, is no name that it keeps for a device) and matches `expected_folder` when known,
/// - `manifest.protocol <= PROTOCOL_VERSION`.
pub fn validate_staged_plugin(
    staging_dir: &Path,
    expected_folder: Option<&str>,
    max_total_bytes: u64,
    max_file_bytes: u64,
) -> Result<PluginManifest, String> {
    let canon_root = crate::os_fs::canonical(staging_dir)
        .map_err(|e| format!("resolve staging folder {}: {}", staging_dir.display(), crate::io_words::why(&e)))?;

    let mut total_bytes: u64 = 0;
    validate_tree_walk(
        &canon_root,
        &canon_root,
        &mut total_bytes,
        max_total_bytes,
        max_file_bytes,
    )?;

    let manifest_path = canon_root.join("plugin.toml");
    let raw = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("line 1: cannot read plugin.toml ({})", crate::io_words::why(&e)))?;

    let expected = expected_folder.unwrap_or("");
    let manifest = parse_manifest(&raw, expected)?;

    if !is_strict_install_id(&manifest.id) {
        return Err(format!(
            "line 1: id `{}` must match [a-z0-9][a-z0-9-]{{0,39}}",
            manifest.id
        ));
    }
    refuse_a_device_id(&manifest.id, cfg!(windows))?;
    if manifest.protocol == 0 || manifest.protocol > PROTOCOL_VERSION {
        return Err(format!(
            "line 1: unsupported protocol {} (this Cursio supports protocol <= {})",
            manifest.protocol, PROTOCOL_VERSION
        ));
    }
    for arg in manifest
        .run
        .iter()
        .chain(manifest.build.iter().flatten())
    {
        if Path::new(arg).components().any(|c| matches!(c, Component::ParentDir))
            || arg.split(['/', '\\']).any(|seg| seg == "..")
        {
            return Err(format!("refused: manifest path `{arg}` contains `..`"));
        }
    }
    if manifest.is_luau() {
        // Luau code is the folder itself, and nothing is built for it (b2707): a folder with no `init.luau`, or with more code than a plugin holds, is refused here and not installed to be invalid there.
        plugin_host::luau_kind::pin_of_folder(&raw, &canon_root)?;
    }

    Ok(manifest)
}

fn validate_tree_walk(
    root: &Path,
    current: &Path,
    total_bytes: &mut u64,
    max_total_bytes: u64,
    max_file_bytes: u64,
) -> Result<(), String> {
    let entries = fs::read_dir(current).map_err(|e| format!("read {}: {}", current.display(), crate::io_words::why(&e)))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("read entry in {}: {}", current.display(), crate::io_words::why(&e)))?;
        let path = entry.path();
        let rel = path.strip_prefix(root).unwrap_or(&path);
        if rel.components().any(|c| matches!(c, Component::ParentDir)) {
            return Err(format!("refused: path `{}` contains `..`", rel.display()));
        }
        let meta = fs::symlink_metadata(&path)
            .map_err(|e| format!("stat {}: {}", rel.display(), crate::io_words::why(&e)))?;
        let ft = meta.file_type();
        if ft.is_symlink() {
            let target = fs::read_link(&path)
                .map_err(|e| format!("readlink {}: {}", rel.display(), crate::io_words::why(&e)))?;
            if target.is_absolute() {
                if !target.starts_with(root) {
                    return Err(format!(
                        "refused: symlink `{}` points outside the plugin folder ({})",
                        rel.display(),
                        target.display()
                    ));
                }
            } else {
                let parent = path.parent().unwrap_or(root);
                let joined = parent.join(&target);
                let normalized = lexical_normalize(&joined);
                if !normalized.starts_with(root) {
                    return Err(format!(
                        "refused: symlink `{}` points outside the plugin folder ({})",
                        rel.display(),
                        target.display()
                    ));
                }
            }
            if let Ok(canon_target) = crate::os_fs::canonical(&path)
                && !canon_target.starts_with(root)
            {
                return Err(format!(
                    "refused: symlink `{}` points outside the plugin folder",
                    rel.display()
                ));
            }
        } else if ft.is_dir() {
            validate_tree_walk(root, &path, total_bytes, max_total_bytes, max_file_bytes)?;
        } else if ft.is_file() {
            let len = meta.len();
            if len > max_file_bytes {
                return Err(file_too_big(rel, len, max_file_bytes));
            }
            *total_bytes = total_bytes.saturating_add(len);
            if *total_bytes > max_total_bytes {
                return Err(tree_too_big(*total_bytes, max_total_bytes));
            }
        }
    }
    Ok(())
}

/// Formats what the manifest declares it will add (commands, rail chips, panels, fences, settings, unknown).
pub fn describe_manifest_declarations(manifest: &PluginManifest) -> String {
    let mut parts = Vec::new();
    if !manifest.commands.is_empty() {
        let ids: Vec<&str> = manifest.commands.iter().map(|c| c.id.as_str()).collect();
        parts.push(format!(
            "{} {} ({})",
            manifest.commands.len(),
            if manifest.commands.len() == 1 { "command" } else { "commands" },
            ids.join(", ")
        ));
    }
    if !manifest.rail.is_empty() {
        let ids: Vec<&str> = manifest.rail.iter().map(|c| c.id.as_str()).collect();
        parts.push(format!(
            "{} rail {} ({})",
            manifest.rail.len(),
            if manifest.rail.len() == 1 { "chip" } else { "chips" },
            ids.join(", ")
        ));
    }
    if !manifest.panels.is_empty() {
        let ids: Vec<&str> = manifest.panels.iter().map(|p| p.id.as_str()).collect();
        parts.push(format!(
            "{} {} ({})",
            manifest.panels.len(),
            if manifest.panels.len() == 1 { "panel" } else { "panels" },
            ids.join(", ")
        ));
    }
    if !manifest.fences.is_empty() {
        let langs: Vec<&str> = manifest.fences.iter().map(|f| f.lang.as_str()).collect();
        parts.push(format!(
            "{} {} ({})",
            manifest.fences.len(),
            if manifest.fences.len() == 1 { "fence" } else { "fences" },
            langs.join(", ")
        ));
    }
    if !manifest.settings.is_empty() {
        let keys: Vec<&str> = manifest.settings.iter().map(|s| s.key.as_str()).collect();
        parts.push(format!(
            "{} {} ({})",
            manifest.settings.len(),
            if manifest.settings.len() == 1 { "setting" } else { "settings" },
            keys.join(", ")
        ));
    }
    if !manifest.unknown.is_empty() {
        parts.push(format!("tools/extra ({})", manifest.unknown.join(", ")));
    }
    if parts.is_empty() {
        "none".to_string()
    } else {
        parts.join(", ")
    }
}

/// Formats the human-readable report printed by `cursio plugin install`. `left_out` is the line that says what the copy of the folder left out (`links::LeftOut::words`), where it left something out.
pub fn format_install_report(
    manifest: &PluginManifest,
    source: &PluginSource,
    build_summary: Option<&str>,
    left_out: Option<&str>,
) -> String {
    let mut out = String::new();
    out.push_str(&format!("Name:        {} ({} {})\n", manifest.name, manifest.id, manifest.version));
    out.push_str(&format!(
        "Description: {}\n",
        if manifest.description.is_empty() {
            "-"
        } else {
            &manifest.description
        }
    ));
    out.push_str(&format!("Source:      {}\n", source.summary_label()));
    out.push_str(&format!("Adds:        {}\n", describe_manifest_declarations(manifest)));
    if manifest.is_luau() {
        // Code that runs in the window: nothing is started for it and nothing is built (b2707).
        out.push_str("Runs:        in the window, as Luau code (no program is started, nothing is built)\n");
    }
    if let Some(build) = build_summary {
        for line in build.lines() {
            out.push_str(line);
            out.push('\n');
        }
    }
    if let Some(words) = left_out {
        out.push_str(words);
        out.push('\n');
    }
    out.push_str(&format!(
        "{}: installed OFF; turn it on in Settings -> Plugins, or `cursio plugin enable {}` in your own terminal\n",
        manifest.id, manifest.id
    ));
    out
}

/// The settings file that goes with the folders of `opts`: this computer's own where they are its folders, and none where they are a test's.
fn live_config_file(opts: &InstallOptions) -> Option<PathBuf> {
    (opts.plugins_dir == config::plugins_dir()).then(config::config_path)
}

/// A plugin that is put where an earlier plugin of the same id stood does not take that one's approval over. A folder that was taken away by hand, and not with `cursio plugin remove` (which forgets
/// the approval and the turn-on), leaves its approval behind, and a plugin of the same id whose files are the same would then start at once with nobody's word for it. So an approval that is found
/// at an install is dropped, and with it the id's place in `[plugins] enabled` (the turn-on that went with it), so that the new plugin is off, as an installed plugin is. This is done before the new
/// folder is in place, so that no round of the host sees the old choice. What the person wrote of the id in `[plugin.ID]` (what it is given, `watch`) and in `[plugins] disabled` is theirs and stays,
/// and so does a name in `enabled` that no approval stood behind (a file that came from another computer): it asks, as every plugin that nobody approved does. The approval is dropped, and the id taken out of
/// the list, or the install stops: a host that is running holds the approval that it was given in its memory, and the list is what keeps it from starting a plugin that nobody has turned on since. The settings
/// file is read only when its text names the id, so a file that cannot be read stops the install of no plugin that it says nothing of.
pub(crate) fn forget_earlier_turn_on(config_file: Option<&Path>, data_dir: &Path, id: &str) -> Result<(), String> {
    forget_earlier_turn_on_beside(config_file, data_dir, id, crate::plugin_included::dir().as_deref())
}

/// `forget_earlier_turn_on` for the folder of the app's own plugins that is given (none where the app has none): the choices about a plugin that comes with the app are not tidied.
fn forget_earlier_turn_on_beside(config_file: Option<&Path>, data_dir: &Path, id: &str, app_folder: Option<&Path>) -> Result<(), String> {
    let mut approvals = plugin_host::ApprovalStore::load(data_dir);
    if approvals.plugins.remove(id).is_none() {
        return Ok(());
    }
    approvals
        .save(data_dir)
        .map_err(|error| format!("could not clear the approval that an earlier {id} left: {}", crate::io_words::why(&error)))?;
    let app_has_it = app_folder.is_some_and(|root| root.join(id).join("plugin.toml").is_file());
    if let Some(file) = config_file
        && !app_has_it
        && crate::os_fs::read_text(file).is_ok_and(|text| text.contains(id))
    {
        crate::config_edit::set_plugin_enabled_in(file, id, false)
            .map_err(|why| format!("could not turn off the earlier {id} in the settings file, so it was not installed: {why}"))?;
    }
    Ok(())
}

/// Installs a plugin from `source_arg` (`https://...`, `ssh://...`, `git@host:path`, `owner/repo`,
/// a local folder/repo, or a bare catalog `NAME`) into `<plugins_dir>/<id>/` and records
/// `<data_dir>/plugins/<id>/source.json`. Never enables the plugin, and a plugin that is new here starts with
/// no approval and no turn-on of an earlier plugin of the same id (`forget_earlier_turn_on`).
/// An id that is installed already is refused before anything is changed.
pub fn install_plugin(
    source_arg: &str,
    ref_arg: Option<&str>,
    build: bool,
    opts: &InstallOptions,
) -> Result<InstallOutcome, String> {
    if build && opts.from_pane {
        return Err(
            "refused: `--build` is not allowed from an agent pane (only a person may run a plugin build; turning the plugin on will build it)"
                .to_string(),
        );
    }
    if let Some(r) = ref_arg {
        validate_ref_arg(r)?;
    }

    let resolved = resolve_source(source_arg, opts)?;
    let staging_dir = make_staging_dir(&opts.data_dir)?;

    let staged_result = (|| -> Result<(PluginManifest, PluginSource, links::LeftOut), String> {
        let mut left_out = links::LeftOut::default();
        let (expected_id, url, label, effective_ref, rev) = match &resolved {
            ResolvedSource::Git {
                url,
                label,
                expected_id,
                default_ref,
            } => {
                let effective_ref = ref_arg
                    .map(str::to_string)
                    .or_else(|| default_ref.clone());
                let rev = clone_git_to_staging(
                    url,
                    effective_ref.as_deref(),
                    &staging_dir,
                    opts.git_timeout,
                )?;
                (
                    expected_id.clone(),
                    url.clone(),
                    label.clone(),
                    effective_ref,
                    rev,
                )
            }
            ResolvedSource::Folder { path, expected_id } => {
                let limits = CopyLimits {
                    max_total_bytes: opts.max_total_bytes,
                    max_file_bytes: opts.max_file_bytes,
                    max_entries: MAX_COPIED_ENTRIES,
                };
                left_out = copy_source_tree(path, &staging_dir, limits)?;
                remove_git_hooks(&staging_dir);
                (
                    expected_id.clone(),
                    path.to_string_lossy().into_owned(),
                    None,
                    None,
                    "folder".to_string(),
                )
            }
        };

        let manifest = validate_staged_plugin(
            &staging_dir,
            expected_id.as_deref(),
            opts.max_total_bytes,
            opts.max_file_bytes,
        )?;

        let dest_dir = opts.plugins_dir.join(&manifest.id);
        if dest_dir.exists() {
            return Err(format!("{} is already installed", manifest.id));
        }

        let source_record = PluginSource {
            url,
            reference: effective_ref,
            rev,
            installed_at: now_ms() / 1000,
            label,
            remote_rev: None,
            behind: false,
            rolled_back: None,
        };
        Ok((manifest, source_record, left_out))
    })();

    let (manifest, source_record, left_out) = match staged_result {
        Ok(pair) => pair,
        Err(err) => {
            let _ = fs::remove_dir_all(&staging_dir);
            return Err(err);
        }
    };

    fs::create_dir_all(&opts.plugins_dir)
        .map_err(|e| format!("create {}: {}", opts.plugins_dir.display(), crate::io_words::why(&e)))?;
    if let Err(why) = forget_earlier_turn_on(live_config_file(opts).as_deref(), &opts.data_dir, &manifest.id) {
        let _ = fs::remove_dir_all(&staging_dir);
        return Err(why);
    }
    let dest_dir = opts.plugins_dir.join(&manifest.id);
    if let Err(e) = crate::os_fs::rename_over(&staging_dir, &dest_dir) {
        // Fallback if staging_dir and plugins_dir are on different filesystems.
        if let Err(copy_err) = copy_tree_preserving_symlinks(&staging_dir, &dest_dir) {
            let _ = fs::remove_dir_all(&staging_dir);
            return Err(format!("move staged plugin to {}: {} ({copy_err})", dest_dir.display(), crate::io_words::why(&e)));
        }
        let _ = fs::remove_dir_all(&staging_dir);
    }

    write_source_record(&opts.data_dir, &manifest.id, &source_record)?;

    let mut build_outcome = None;
    // Luau code has no build, and `--build` on it is the same as leaving it out: the report says so.
    if build && !manifest.is_luau() {
        let outcome = crate::plugin_build::build_plugin_dir(
            &manifest.id,
            &dest_dir,
            &opts.data_dir,
            manifest.build.as_deref(),
            Some(&manifest.run),
            &opts.budgets,
        )?;
        build_outcome = Some(outcome);
    }

    let summary_text = format_install_report(
        &manifest,
        &source_record,
        build_outcome.as_ref().map(|b| b.stdout_summary.as_str()),
        left_out.words().as_deref(),
    );

    Ok(InstallOutcome {
        id: manifest.id.clone(),
        manifest,
        #[cfg(test)]
        source: source_record,
        summary_text,
    })
}

/// Result of `cursio plugin outdated` for one installed plugin with a `source.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutdatedEntry {
    pub id: String,
    pub url: String,
    #[serde(rename = "ref", skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    pub current_rev: String,
    pub remote_rev: String,
    pub behind: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Result of a completed `update_plugin` operation.
#[derive(Clone, Debug)]
pub struct UpdateOutcome {
    pub id: String,
    pub old_rev: String,
    pub new_rev: String,
    pub manifest_changed: bool,
    /// Whether the files that the manifest's `run` line names hold something else after the update and its build (for a Luau plugin, whether any of its `.luau` files does, or there are others):
    /// the approval pins them beside the manifest, so a program that was written again is `Needs approval` as a changed manifest is.
    pub program_changed: bool,
}

fn short_rev(rev: &str) -> &str {
    let trimmed = rev.trim();
    if trimmed.is_empty() {
        "unknown"
    } else {
        crate::plugin_proto::short_rev(trimmed)
    }
}

/// Checks each installed plugin that has a `<data_dir>/plugins/<id>/source.json` against its
/// remote via `git ls-remote`, updates `behind` and `remote_rev` in `source.json`, and returns
/// the results sorted by plugin id.
pub fn outdated_plugins(opts: &InstallOptions) -> Vec<OutdatedEntry> {
    let mut results = Vec::new();
    let Ok(rd) = fs::read_dir(&opts.plugins_dir) else {
        return results;
    };
    let mut ids: Vec<String> = rd
        .filter_map(Result::ok)
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| !name.starts_with('.'))
        .collect();
    ids.sort();

    for id in ids {
        let Some(mut src) = read_source_record(&opts.data_dir, &id) else {
            continue;
        };
        let plugin_dir = opts.plugins_dir.join(&id);
        if src.rev == "folder" || !plugin_dir.join(".git").exists() {
            continue;
        }
        let query_ref = src.reference.as_deref().unwrap_or("HEAD");
        match run_git_command(
            &["ls-remote", "--", &src.url, query_ref],
            Some(&plugin_dir),
            LS_REMOTE_TIMEOUT,
        ) {
            Ok(stdout) => {
                let remote_rev = stdout
                    .lines()
                    .find_map(|l| l.split_whitespace().next())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let behind = !remote_rev.is_empty() && remote_rev != src.rev;
                src.remote_rev = if remote_rev.is_empty() {
                    None
                } else {
                    Some(remote_rev.clone())
                };
                src.behind = behind;
                let _ = write_source_record(&opts.data_dir, &id, &src);
                results.push(OutdatedEntry {
                    id,
                    url: src.url,
                    reference: src.reference,
                    current_rev: src.rev,
                    remote_rev,
                    behind,
                    error: None,
                });
            }
            Err(err) => {
                results.push(OutdatedEntry {
                    id,
                    url: src.url,
                    reference: src.reference,
                    current_rev: src.rev,
                    remote_rev: String::new(),
                    behind: false,
                    error: Some(err),
                });
            }
        }
    }
    results
}

/// What `update` and `rollback` say of an id that is no plugin of this computer: the same words for one that is not there and for one
/// that cannot be a folder's name at all (`..`, `a/b`, an absolute path), because `<plugins>/<id>` is cleared and written again by both,
/// and an id that is a path would name a folder that is not a plugin's (the config folder itself, for `../..`). Installs make ids by
/// `is_valid_plugin_id` only, so nothing that was installed has any other.
fn no_such_plugin(id: &str) -> String {
    format!("no plugin is called `{id}`")
}

/// Directory holding snapshots for plugin `id`: `<data_dir>/plugins/.snapshots/<id>/`.
pub fn snapshots_dir_for(data_dir: &Path, id: &str) -> PathBuf {
    data_dir.join("plugins").join(".snapshots").join(id)
}

/// Lists existing snapshot directories for `id` sorted oldest-first by timestamp.
pub fn list_snapshots(data_dir: &Path, id: &str) -> Vec<PathBuf> {
    let base = snapshots_dir_for(data_dir, id);
    let Ok(rd) = fs::read_dir(&base) else {
        return Vec::new();
    };
    let mut pairs: Vec<(u64, String, PathBuf)> = rd
        .filter_map(Result::ok)
        .filter(|e| e.path().is_dir())
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let ts = name.parse::<u64>().unwrap_or(0);
            Some((ts, name, e.path()))
        })
        .collect();
    pairs.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    pairs.into_iter().map(|(_, _, p)| p).collect()
}

/// What `source.json` holds as the revision of a plugin that was copied from a folder: nothing is versioned there, so no line about an
/// update or a rollback of it can name a revision (`updated folder -> folder` told nobody anything).
pub const FOLDER_REV: &str = "folder";

/// When the newest snapshot of `id` was made, in milliseconds since 1970 (its folder is named for the moment): the copy that
/// `cursio plugin rollback` brings back.
pub fn newest_snapshot_ms(data_dir: &Path, id: &str) -> Option<u64> {
    list_snapshots(data_dir, id).last()?.file_name()?.to_str()?.parse().ok()
}

/// Creates a snapshot of `<plugins_dir>/<id>` inside `<data_dir>/plugins/.snapshots/<id>/<timestamp>/`:
/// copies the plugin folder without `target/` and `.git/`, plus the single built binary named by
/// `manifest.run[0]` (if relative and present), plus the old `source.json`. Keeps at most 3 snapshots.
pub fn create_snapshot(id: &str, plugin_dir: &Path, data_dir: &Path) -> Result<PathBuf, String> {
    if !is_valid_plugin_id(id) {
        return Err(no_such_plugin(id));
    }
    let base = snapshots_dir_for(data_dir, id);
    fs::create_dir_all(&base).map_err(|e| format!("create {}: {}", base.display(), crate::io_words::why(&e)))?;

    let existing = list_snapshots(data_dir, id);
    let max_prev = existing
        .iter()
        .filter_map(|p| p.file_name()?.to_str()?.parse::<u64>().ok())
        .max()
        .unwrap_or(0);
    let ts = now_ms().max(max_prev.saturating_add(1));
    let snap_dir = base.join(ts.to_string());
    fs::create_dir_all(&snap_dir).map_err(|e| format!("create {}: {}", snap_dir.display(), crate::io_words::why(&e)))?;

    let entries = fs::read_dir(plugin_dir).map_err(|e| format!("read {}: {}", plugin_dir.display(), crate::io_words::why(&e)))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("read entry in {}: {}", plugin_dir.display(), crate::io_words::why(&e)))?;
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str == ".git" || name_str == "target" {
            continue;
        }
        let src_path = entry.path();
        let dst_path = snap_dir.join(&name);
        let meta = fs::symlink_metadata(&src_path)
            .map_err(|e| format!("stat {}: {}", src_path.display(), crate::io_words::why(&e)))?;
        let ft = meta.file_type();
        if ft.is_symlink() {
            links::copy_link(&src_path, &dst_path, plugin_dir, None, &mut Copying::at(plugin_dir))?;
        } else if ft.is_dir() {
            copy_tree_preserving_symlinks(&src_path, &dst_path)?;
        } else if ft.is_file() {
            fs::copy(&src_path, &dst_path)
                .map_err(|e| format!("copy {}: {}", src_path.display(), crate::io_words::why(&e)))?;
        }
    }

    // Copy the single built program file that `manifest.run` names (even when inside `target/`).
    if let Ok(raw) = fs::read_to_string(plugin_dir.join("plugin.toml"))
        && let Ok(manifest) = parse_manifest(&raw, id)
        && let Some(prog) = manifest.run.first()
    {
        let rel = prog.strip_prefix("./").unwrap_or(prog);
        let rel_path = Path::new(rel);
        if !rel_path.is_absolute()
            && !rel_path.components().any(|c| matches!(c, Component::ParentDir))
        {
            let bin_src = plugin_dir.join(rel_path);
            let bin_dst = snap_dir.join(rel_path);
            if bin_src.is_file() && !bin_dst.exists() {
                if let Some(parent) = bin_dst.parent() {
                    fs::create_dir_all(parent)
                        .map_err(|e| format!("create {}: {}", parent.display(), crate::io_words::why(&e)))?;
                }
                fs::copy(&bin_src, &bin_dst)
                    .map_err(|e| format!("copy binary {}: {}", bin_src.display(), crate::io_words::why(&e)))?;
            }
        }
    }

    // Save the old `source.json` inside the snapshot.
    let src_json = source_record_path(data_dir, id);
    if src_json.is_file() {
        fs::copy(&src_json, snap_dir.join("source.json"))
            .map_err(|e| format!("copy source.json to snapshot: {}", crate::io_words::why(&e)))?;
    }

    // Rotate snapshots: keep only the newest `MAX_SNAPSHOTS_PER_PLUGIN` (3).
    let all = list_snapshots(data_dir, id);
    if all.len() > MAX_SNAPSHOTS_PER_PLUGIN {
        for old in &all[..all.len() - MAX_SNAPSHOTS_PER_PLUGIN] {
            let _ = fs::remove_dir_all(old);
        }
    }

    Ok(snap_dir)
}

/// Restores the newest snapshot for `id` into `plugin_dir` and updates `<data_dir>/plugins/<id>/source.json`.
pub fn restore_newest_snapshot(
    id: &str,
    plugin_dir: &Path,
    data_dir: &Path,
    rolled_back_note: Option<String>,
) -> Result<PluginSource, String> {
    if !is_valid_plugin_id(id) {
        return Err(no_such_plugin(id));
    }
    let snapshots = list_snapshots(data_dir, id);
    let Some(newest) = snapshots.last() else {
        return Err(format!("no snapshot to roll back `{id}` to"));
    };

    let mut source_record = fs::read_to_string(newest.join("source.json"))
        .ok()
        .and_then(|raw| serde_json::from_str::<PluginSource>(&raw).ok())
        .or_else(|| read_source_record(data_dir, id))
        .unwrap_or_default();

    // If `.git` is present and we have a commit SHA, reset git working state first.
    if plugin_dir.join(".git").exists()
        && !source_record.rev.is_empty()
        && source_record.rev != "folder"
    {
        let _ = run_git_command(
            &["reset", "--hard", &source_record.rev],
            Some(plugin_dir),
            Duration::from_secs(15),
        );
    }

    // Clear all files in `plugin_dir` except `.git`.
    if plugin_dir.is_dir() {
        if let Ok(entries) = fs::read_dir(plugin_dir) {
            for entry in entries.flatten() {
                if entry.file_name().to_string_lossy() == ".git" {
                    continue;
                }
                let p = entry.path();
                if p.is_dir() && !fs::symlink_metadata(&p).is_ok_and(|m| m.file_type().is_symlink()) {
                    let _ = fs::remove_dir_all(&p);
                } else {
                    let _ = fs::remove_file(&p);
                }
            }
        }
    } else {
        fs::create_dir_all(plugin_dir)
            .map_err(|e| format!("create {}: {}", plugin_dir.display(), crate::io_words::why(&e)))?;
    }

    // Copy snapshot files (except `source.json`) back into `plugin_dir`.
    let snap_entries = fs::read_dir(newest).map_err(|e| format!("read {}: {}", newest.display(), crate::io_words::why(&e)))?;
    for entry in snap_entries {
        let entry = entry.map_err(|e| format!("read entry in {}: {}", newest.display(), crate::io_words::why(&e)))?;
        let name = entry.file_name();
        if name.to_string_lossy() == "source.json" {
            continue;
        }
        let src_path = entry.path();
        let dst_path = plugin_dir.join(&name);
        let meta = fs::symlink_metadata(&src_path)
            .map_err(|e| format!("stat {}: {}", src_path.display(), crate::io_words::why(&e)))?;
        let ft = meta.file_type();
        if ft.is_symlink() {
            links::copy_link(&src_path, &dst_path, newest, None, &mut Copying::at(newest))?;
        } else if ft.is_dir() {
            copy_tree_preserving_symlinks(&src_path, &dst_path)?;
        } else if ft.is_file() {
            fs::copy(&src_path, &dst_path)
                .map_err(|e| format!("copy {}: {}", src_path.display(), crate::io_words::why(&e)))?;
        }
    }

    source_record.rolled_back = rolled_back_note;
    write_source_record(data_dir, id, &source_record)?;
    Ok(source_record)
}

/// Restores the newest snapshot for `id` with `"rolled back from REV: REASON"` recorded in `source.json`.
pub fn restore_newest_snapshot_with_reason(
    id: &str,
    plugin_dir: &Path,
    data_dir: &Path,
    target_rev: &str,
    reason: &str,
) -> Result<PluginSource, String> {
    let note = format!("rolled back from {}: {}", short_rev(target_rev), reason);
    restore_newest_snapshot(id, plugin_dir, data_dir, Some(note))
}

/// Manual `cursio plugin rollback ID`: restores the newest snapshot for `id` (allowed for both person and agent).
pub fn rollback_plugin(id: &str, opts: &InstallOptions) -> Result<PluginSource, String> {
    if !is_valid_plugin_id(id) {
        return Err(no_such_plugin(id));
    }
    let plugin_dir = opts.plugins_dir.join(id);
    if !plugin_dir.exists() && list_snapshots(&opts.data_dir, id).is_empty() {
        return Err(format!("no plugin is called `{id}`"));
    }
    restore_newest_snapshot(id, &plugin_dir, &opts.data_dir, None)
}

/// Updates an installed plugin:
/// 1. Snapshots `<plugins_dir>/<id>` into `<data_dir>/plugins/.snapshots/<id>/<timestamp>/` (retaining last 3).
/// 2. Fetches & resets to the new upstream revision (or re-copies a folder-installed plugin).
/// 3. Validates the new `plugin.toml` and tree rules; on failure, restores the snapshot and records `"rolled back from REV: REASON"`.
/// 4. Runs `manifest.build` if declared; on failure, restores the snapshot and records `"rolled back from REV: REASON"`.
/// 5. Writes the updated `source.json`.
pub fn update_plugin(id: &str, opts: &InstallOptions) -> Result<UpdateOutcome, String> {
    // An update fetches what the plugin's source has now and runs its build line (or `cargo build`, and a `build.rs` is a program): what
    // `install --build` is refused for, by the same words, so that an agent pane cannot do by another door what it was told no to.
    if opts.from_pane {
        return Err(
            "refused: `update` is not allowed from an agent pane (it fetches new code and runs its build; only a person may run a plugin build)"
                .to_string(),
        );
    }
    if !is_valid_plugin_id(id) {
        return Err(no_such_plugin(id));
    }
    let plugin_dir = opts.plugins_dir.join(id);
    if !plugin_dir.is_dir() {
        return Err(no_such_plugin(id));
    }
    let Some(old_source) = read_source_record(&opts.data_dir, id) else {
        return Err(format!("plugin `{id}` has no source.json to update from"));
    };

    let old_disc = plugin_host::discover_one(id, &plugin_dir);
    let _ = create_snapshot(id, &plugin_dir, &opts.data_dir)?;

    let new_rev = if plugin_dir.join(".git").exists() && old_source.rev != "folder" {
        let fetch_res = if let Some(ref r) = old_source.reference {
            run_git_command(
                &["fetch", "--depth", "1", "--", &old_source.url, r],
                Some(&plugin_dir),
                opts.git_timeout,
            )
        } else {
            run_git_command(
                &["fetch", "--depth", "1", "--", &old_source.url],
                Some(&plugin_dir),
                opts.git_timeout,
            )
        };
        if let Err(err) = fetch_res {
            let _ = restore_newest_snapshot_with_reason(
                id,
                &plugin_dir,
                &opts.data_dir,
                "fetch",
                &err,
            );
            return Err(format!("rolled back from fetch: {err}"));
        }
        let rev = match run_git_command(&["rev-parse", "FETCH_HEAD"], Some(&plugin_dir), opts.git_timeout) {
            Ok(out) => out.trim().to_string(),
            Err(err) => {
                let _ = restore_newest_snapshot_with_reason(
                    id,
                    &plugin_dir,
                    &opts.data_dir,
                    "fetch",
                    &err,
                );
                return Err(format!("rolled back from fetch: {err}"));
            }
        };
        if let Err(err) = run_git_command(&["reset", "--hard", "FETCH_HEAD"], Some(&plugin_dir), opts.git_timeout) {
            let _ = restore_newest_snapshot_with_reason(
                id,
                &plugin_dir,
                &opts.data_dir,
                &rev,
                &err,
            );
            return Err(format!("rolled back from {}: {err}", short_rev(&rev)));
        }
        let _ = run_git_command(&["clean", "-fd", "-e", "target"], Some(&plugin_dir), opts.git_timeout);
        remove_git_hooks(&plugin_dir);
        rev
    } else {
        let src_folder = Path::new(&old_source.url);
        if !src_folder.is_dir() {
            let reason = format!("source folder `{}` does not exist", old_source.url);
            let _ = restore_newest_snapshot_with_reason(
                id,
                &plugin_dir,
                &opts.data_dir,
                "folder",
                &reason,
            );
            return Err(format!("rolled back from folder: {reason}"));
        }
        // Clear `plugin_dir` except `target` and copy folder again.
        if let Ok(entries) = fs::read_dir(&plugin_dir) {
            for entry in entries.flatten() {
                if entry.file_name().to_string_lossy() == "target" {
                    continue;
                }
                let p = entry.path();
                if p.is_dir() && !fs::symlink_metadata(&p).is_ok_and(|m| m.file_type().is_symlink()) {
                    let _ = fs::remove_dir_all(&p);
                } else {
                    let _ = fs::remove_file(&p);
                }
            }
        }
        let limits = CopyLimits {
            max_total_bytes: opts.max_total_bytes,
            max_file_bytes: opts.max_file_bytes,
            max_entries: MAX_COPIED_ENTRIES,
        };
        if let Err(err) = copy_source_tree(src_folder, &plugin_dir, limits) {
            let _ = restore_newest_snapshot_with_reason(
                id,
                &plugin_dir,
                &opts.data_dir,
                "folder",
                &err,
            );
            return Err(format!("rolled back from folder: {err}"));
        }
        remove_git_hooks(&plugin_dir);
        "folder".to_string()
    };

    let manifest = match validate_staged_plugin(
        &plugin_dir,
        Some(id),
        opts.max_total_bytes,
        opts.max_file_bytes,
    ) {
        Ok(m) => m,
        Err(err) => {
            let _ = restore_newest_snapshot_with_reason(
                id,
                &plugin_dir,
                &opts.data_dir,
                &new_rev,
                &err,
            );
            return Err(format!("rolled back from {}: {err}", short_rev(&new_rev)));
        }
    };

    let new_disc = plugin_host::discover_one(id, &plugin_dir);
    let manifest_changed = old_disc.manifest_sha256 != new_disc.manifest_sha256;

    if !manifest.is_luau() && (manifest.build.is_some() || plugin_dir.join("Cargo.toml").is_file()) {
        match crate::plugin_build::build_plugin_dir(
            id,
            &plugin_dir,
            &opts.data_dir,
            manifest.build.as_deref(),
            Some(&manifest.run),
            &opts.budgets,
        ) {
            Ok(outcome) => {
                if !outcome.status.ok {
                    let reason = outcome
                        .status
                        .message
                        .clone()
                        .unwrap_or_else(|| "build failed".to_string());
                    let _ = restore_newest_snapshot_with_reason(
                        id,
                        &plugin_dir,
                        &opts.data_dir,
                        &new_rev,
                        &reason,
                    );
                    return Err(format!("rolled back from {}: {reason}", short_rev(&new_rev)));
                }
            }
            Err(err) => {
                let _ = restore_newest_snapshot_with_reason(
                    id,
                    &plugin_dir,
                    &opts.data_dir,
                    &new_rev,
                    &err,
                );
                return Err(format!("rolled back from {}: {err}", short_rev(&new_rev)));
            }
        }
    }

    let updated_source = PluginSource {
        url: old_source.url,
        reference: old_source.reference,
        rev: new_rev.clone(),
        installed_at: now_ms() / 1000,
        label: old_source.label,
        remote_rev: Some(new_rev.clone()),
        behind: false,
        rolled_back: None,
    };
    write_source_record(&opts.data_dir, id, &updated_source)?;

    // Looked at after the build, which is what writes the program.
    let program_changed = old_disc.run_sha256 != plugin_host::discover_one(id, &plugin_dir).run_sha256;
    Ok(UpdateOutcome {
        id: id.to_string(),
        old_rev: old_source.rev,
        new_rev,
        manifest_changed,
        program_changed,
    })
}

/// Updates every installed plugin that has a `<data_dir>/plugins/<id>/source.json` (`cursio plugin update --all`).
pub fn update_all_plugins(opts: &InstallOptions) -> Vec<(String, Result<UpdateOutcome, String>)> {
    let Ok(rd) = fs::read_dir(&opts.plugins_dir) else {
        return Vec::new();
    };
    let mut ids: Vec<String> = rd
        .filter_map(Result::ok)
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| !name.starts_with('.'))
        .filter(|id| read_source_record(&opts.data_dir, id).is_some())
        .collect();
    ids.sort();
    ids.into_iter()
        .map(|id| {
            let res = update_plugin(&id, opts);
            (id, res)
        })
        .collect()
}

/// Loads all configured catalogs (stubbed to empty until Deliverable 4 populates `opts.catalogs` / index parser).
pub fn load_all_catalogs(opts: &InstallOptions, refresh: bool) -> (Vec<CatalogEntry>, Vec<String>) {
    let mut all = Vec::new();
    let mut warnings = Vec::new();
    for cat in &opts.catalogs {
        match load_one_catalog(cat, &opts.data_dir, opts.git_timeout, refresh) {
            Ok(entries) => all.extend(entries),
            Err(err) => warnings.push(format!("catalog `{cat}`: {err}")),
        }
    }
    (all, warnings)
}

#[derive(Deserialize)]
struct RawCatalogFile {
    #[serde(default, alias = "plugins")]
    plugin: Vec<RawCatalogEntry>,
}

#[derive(Deserialize)]
struct RawCatalogEntry {
    id: String,
    name: String,
    #[serde(default)]
    description: String,
    source: String,
    #[serde(rename = "ref", default)]
    reference: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
}

fn cap_text(raw: &str, max_chars: usize) -> String {
    let trimmed = raw.trim();
    if trimmed.chars().count() <= max_chars {
        trimmed.to_string()
    } else {
        let mut s = crate::graphemes::head(trimmed, max_chars.saturating_sub(1)).to_string();
        s.push('\u{2026}');
        s
    }
}

/// Parses a catalog `index.toml` file, enforcing the 500-entry and field-length caps.
pub fn parse_catalog_index(raw: &str, catalog_label: &str) -> Result<Vec<CatalogEntry>, String> {
    let parsed: RawCatalogFile =
        toml::from_str(raw).map_err(|e| format!("invalid index.toml: {e}"))?;
    let mut out = Vec::with_capacity(parsed.plugin.len().min(MAX_CATALOG_ENTRIES));
    for item in parsed.plugin.into_iter().take(MAX_CATALOG_ENTRIES) {
        let id = item.id.trim().to_string();
        if !is_valid_plugin_id(&id) || !is_strict_install_id(&id) {
            return Err(format!("invalid plugin id `{id}` in catalog `{catalog_label}`"));
        }
        let name = cap_text(&item.name, 80);
        if name.is_empty() {
            return Err(format!("plugin `{id}` in catalog `{catalog_label}` has an empty name"));
        }
        let source = cap_text(&item.source, 512);
        if source.is_empty() {
            return Err(format!("plugin `{id}` in catalog `{catalog_label}` has an empty source"));
        }
        let description = cap_text(&item.description, 240);
        let reference = item
            .reference
            .map(|r| cap_text(&r, 128))
            .filter(|r| !r.is_empty());
        let tags: Vec<String> = item
            .tags
            .into_iter()
            .take(16)
            .map(|t| cap_text(&t, 40))
            .filter(|t| !t.is_empty())
            .collect();
        out.push(CatalogEntry {
            id,
            name,
            description,
            source,
            reference,
            tags,
            catalog: catalog_label.to_string(),
        });
    }
    Ok(out)
}

fn load_one_catalog(
    raw_catalog: &str,
    data_dir: &Path,
    timeout: Duration,
    refresh: bool,
) -> Result<Vec<CatalogEntry>, String> {
    let s = raw_catalog.trim();
    if s.is_empty() {
        return Ok(Vec::new());
    }
    let expanded = expand_tilde(s);
    if expanded.is_dir() && expanded.join("index.toml").is_file() {
        let raw = fs::read_to_string(expanded.join("index.toml"))
            .map_err(|e| format!("read {}: {}", expanded.join("index.toml").display(), crate::io_words::why(&e)))?;
        return parse_catalog_index(&raw, s);
    }

    let url = if is_git_url(s) || expanded.exists() {
        if expanded.exists() {
            crate::os_fs::canonical(&expanded)
                .unwrap_or(expanded)
                .to_string_lossy()
                .into_owned()
        } else {
            s.to_string()
        }
    } else if is_owner_repo_shorthand(s) {
        format!("https://github.com/{s}")
    } else {
        return Err(format!("catalog `{s}` does not exist and is not a valid git URL"));
    };

    let hash = &crate::sha256::hex(s.as_bytes())[..16];
    let cache_dir = data_dir.join("plugins").join(".catalogs").join(hash);
    let stamp_path = cache_dir.join(".fetched_at");
    let now_secs = now_ms() / 1000;

    if !cache_dir.join("index.toml").is_file() {
        if cache_dir.exists() {
            let _ = fs::remove_dir_all(&cache_dir);
        }
        if let Some(parent) = cache_dir.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("create {}: {}", parent.display(), crate::io_words::why(&e)))?;
        }
        let cache_str = cache_dir.to_string_lossy().into_owned();
        run_git_command(
            &["clone", "--no-local", "--depth", "1", "--no-tags", "--", &url, &cache_str],
            None,
            timeout,
        )?;
        remove_git_hooks(&cache_dir);
        let _ = fs::write(&stamp_path, format!("{now_secs}\n"));
    } else {
        let last_fetched = fs::read_to_string(&stamp_path)
            .ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
            .unwrap_or(0);
        if (refresh || !catalog_is_young(last_fetched, now_secs))
            && run_git_command(&["fetch", "--depth", "1", "origin"], Some(&cache_dir), timeout).is_ok()
        {
            let _ = run_git_command(&["reset", "--hard", "FETCH_HEAD"], Some(&cache_dir), timeout);
            remove_git_hooks(&cache_dir);
            let _ = fs::write(&stamp_path, format!("{now_secs}\n"));
        }
    }

    let raw = fs::read_to_string(cache_dir.join("index.toml"))
        .map_err(|e| format!("missing index.toml ({})", crate::io_words::why(&e)))?;
    parse_catalog_index(&raw, s)
}

/// Ranks catalog entries against `query` using `fuzzy::rank`.
pub fn rank_catalog_entries(query: &str, entries: &[CatalogEntry]) -> Vec<CatalogEntry> {
    let q = query.trim();
    if q.is_empty() || entries.is_empty() {
        return entries.to_vec();
    }
    let prepared: Vec<(String, String, String)> = entries
        .iter()
        .map(|e| {
            let title = format!("{} ({})", e.name, e.id);
            let detail = e.description.clone();
            let keywords = format!("{} {} {}", e.id, e.tags.join(" "), e.source);
            (title, detail, keywords)
        })
        .collect();
    let ranked = rank_cands(
        q,
        prepared.iter().map(|(t, d, k)| RankCand {
            title: t,
            detail: d,
            keywords: k,
        }),
        entries.len(),
    );
    ranked
        .best
        .into_iter()
        .filter_map(|m| entries.get(m.at).cloned())
        .collect()
}

/// Loads all configured catalogs and ranks their entries against `query` (`cursio plugin search`).
pub fn search_catalogs(
    query: &str,
    opts: &InstallOptions,
    refresh: bool,
) -> (Vec<CatalogEntry>, Vec<String>) {
    let (entries, warnings) = load_all_catalogs(opts, refresh);
    let ranked = rank_catalog_entries(query, &entries);
    (ranked, warnings)
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod git_program_tests;
#[cfg(test)]
mod text_folding_tests;
#[cfg(test)]
mod luau_tests;
#[cfg(test)]
mod second_clone_tests;
#[cfg(test)]
mod failure_line_tests;
#[cfg(test)]
mod catalog_clock_tests;
#[cfg(all(test, windows))]
mod links_tests;
#[cfg(test)]
mod activation_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin_host::read_source_record;
    use std::sync::atomic::AtomicUsize;

    static TEST_COUNTER: AtomicUsize = AtomicUsize::new(1);

    fn make_temp_dir(label: &str) -> PathBuf {
        let n = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "cursio-plugin-install-test-{label}-{}-{n}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn git_in(dir: &Path, args: &[&str]) {
        use std::process::Command;
        let git_bin = crate::disk::git().unwrap_or_else(|| PathBuf::from("git"));
        let mut cmd = Command::new(git_bin);
        crate::testkit::git::hermetic(&mut cmd);
        // The identity is the test's to give: a machine whose account has no full name (a CI runner) cannot guess one, and a commit then fails.
        let out = cmd
            .args(["-c", "user.name=Cursio", "-c", "user.email=c@example.invalid"])
            .args(args)
            .current_dir(dir)
            .stdin(Stdio::null())
            .output()
            .expect("spawn git");
        assert!(
            out.status.success(),
            "git {:?} in {} failed: {}",
            args,
            dir.display(),
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// Creates a bare git repository at `<root>/repos/<repo_name>.git` and commits the files from `populate`
    /// via a temporary worktree. Returns the bare repo path and a worktree path for subsequent upstream commits.
    fn make_bare_plugin_repo(
        root: &Path,
        repo_name: &str,
        populate: impl FnOnce(&Path),
    ) -> (PathBuf, PathBuf) {
        let bare = root.join("repos").join(format!("{repo_name}.git"));
        let wt = root.join("worktrees").join(repo_name);
        fs::create_dir_all(&bare).unwrap();
        fs::create_dir_all(&wt).unwrap();
        git_in(&bare, &["init", "--bare", "-b", "main"]);
        git_in(&wt, &["init", "-b", "main"]);
        git_in(&wt, &["remote", "add", "origin", &bare.to_string_lossy()]);
        populate(&wt);
        git_in(&wt, &["add", "-A"]);
        git_in(&wt, &["commit", "-m", "initial"]);
        git_in(&wt, &["push", "-u", "origin", "main"]);
        (bare, wt)
    }

    fn valid_manifest_toml(id: &str, name: &str) -> String {
        format!(
            r#"id = "{id}"
name = "{name}"
version = "0.1.0"
description = "Demo plugin for tests"
protocol = 1
run = ["sh", "run.sh"]

[[commands]]
id = "ping"
title = "Ping"
"#
        )
    }

    fn test_opts(root: &Path) -> InstallOptions {
        InstallOptions {
            plugins_dir: root.join("config_plugins"),
            data_dir: root.join("data"),
            catalogs: Vec::new(),
            from_pane: false,
            max_total_bytes: MAX_TOTAL_BYTES,
            max_file_bytes: MAX_SINGLE_FILE_BYTES,
            git_timeout: Duration::from_secs(30),
            budgets: Budgets::default(),
        }
    }

    #[test]
    fn install_from_local_bare_repo_and_from_folder_writes_source_json_and_keeps_off() {
        let root = make_temp_dir("install_ok");
        let (bare, _wt) = make_bare_plugin_repo(&root, "open-prs", |wt| {
            fs::write(wt.join("plugin.toml"), valid_manifest_toml("open-prs", "Open PRs")).unwrap();
            fs::write(wt.join("run.sh"), "#!/bin/sh\nexit 0\n").unwrap();
        });
        let opts = test_opts(&root);
        let outcome = install_plugin(&bare.to_string_lossy(), None, false, &opts).unwrap();
        assert_eq!(outcome.id, "open-prs");
        assert!(opts.plugins_dir.join("open-prs").join(".git").exists());
        assert!(outcome.summary_text.contains("Open PRs"));
        assert!(outcome.summary_text.contains("1 command (ping)"));
        assert!(outcome.summary_text.contains("installed OFF; turn it on in Settings -> Plugins, or `cursio plugin enable open-prs` in your own terminal"));

        let recorded = read_source_record(&opts.data_dir, "open-prs").expect("source.json written");
        assert_eq!(recorded.rev.len(), 40);
        assert!(!recorded.behind);
        assert!(recorded.rolled_back.is_none());

        // Also install from a plain folder.
        let plain = root.join("plain-plug");
        fs::create_dir_all(&plain).unwrap();
        fs::write(plain.join("plugin.toml"), valid_manifest_toml("plain-plug", "Plain Plug")).unwrap();
        fs::write(plain.join("run.sh"), "#!/bin/sh\nexit 0\n").unwrap();
        let folder_out = install_plugin(&plain.to_string_lossy(), None, false, &opts).unwrap();
        assert_eq!(folder_out.id, "plain-plug");
        assert_eq!(folder_out.source.rev, "folder");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn install_refuses_bad_manifest_id_mismatch_dotdot_outward_symlink_too_big_id_exists_and_pane_build() {
        let root = make_temp_dir("install_refusals");
        let opts = test_opts(&root);

        // 1. Bad manifest (invalid TOML / missing fields with line number).
        let (bad_manifest_repo, _) = make_bare_plugin_repo(&root, "bad-manifest", |wt| {
            fs::write(wt.join("plugin.toml"), "id = \"bad-manifest\"\nname = 123\n").unwrap();
        });
        let err = install_plugin(&bad_manifest_repo.to_string_lossy(), None, false, &opts).unwrap_err();
        assert!(err.contains("line"), "expected line number in error: {err}");

        // 2. ID mismatch (repo folder is `right-name`, manifest says `wrong-name`).
        let (mismatch_repo, _) = make_bare_plugin_repo(&root, "right-name", |wt| {
            fs::write(wt.join("plugin.toml"), valid_manifest_toml("wrong-name", "Wrong")).unwrap();
            fs::write(wt.join("run.sh"), "#!/bin/sh\n").unwrap();
        });
        let err = install_plugin(&mismatch_repo.to_string_lossy(), None, false, &opts).unwrap_err();
        assert!(err.contains("does not match folder name"), "got: {err}");

        // 3. `..` in manifest run or source.
        let (dotdot_repo, _) = make_bare_plugin_repo(&root, "dotdot-plug", |wt| {
            let toml = valid_manifest_toml("dotdot-plug", "DotDot")
                .replace(r#"run = ["sh", "run.sh"]"#, r#"run = ["sh", "../escape.sh"]"#);
            fs::write(wt.join("plugin.toml"), toml).unwrap();
        });
        let err = install_plugin(&dotdot_repo.to_string_lossy(), None, false, &opts).unwrap_err();
        assert!(err.contains(".."), "got: {err}");

        // 4. Outward symlink.
        let outside_file = root.join("outside-secret.txt");
        fs::write(&outside_file, "secret").unwrap();
        let symlink_folder = root.join("sym-plug");
        fs::create_dir_all(&symlink_folder).unwrap();
        fs::write(symlink_folder.join("plugin.toml"), valid_manifest_toml("sym-plug", "Sym")).unwrap();
        fs::write(symlink_folder.join("run.sh"), "#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&outside_file, symlink_folder.join("leak.txt")).unwrap();
            let err = install_plugin(&symlink_folder.to_string_lossy(), None, false, &opts).unwrap_err();
            assert!(err.contains("symlink") && err.contains("outside"), "got: {err}");
        }
        // Windows copies a link that leads inside the folder as what it leads to, and leaves out one that leads out (`links.rs`), so there is nothing to refuse: what this link led to is not taken in, the folder is installed
        // without it, and the line of the install names it (`links_tests.rs` has the rest). The link is a junction, which is the one that an account that may not make a symbolic link can make.
        #[cfg(windows)]
        {
            let outside_folder = root.join("outside-folder");
            fs::create_dir_all(&outside_folder).unwrap();
            fs::write(outside_folder.join("secret.txt"), "secret").unwrap();
            crate::os_fs::link_folder(&outside_folder, &symlink_folder.join("leak")).unwrap();
            let installed = install_plugin(&symlink_folder.to_string_lossy(), None, false, &opts).unwrap();
            assert_eq!(installed.id, "sym-plug");
            let copy = opts.plugins_dir.join("sym-plug");
            assert!(copy.join("plugin.toml").is_file());
            assert!(fs::symlink_metadata(copy.join("leak")).is_err(), "the link was copied");
            assert!(installed.summary_text.contains("leak"), "the line of the install names the link that was left out: {}", installed.summary_text);
            assert!(outside_folder.join("secret.txt").is_file(), "what the link led to is as it was");
        }

        // 5. Too big (exceeds file or total cap).
        let big_folder = root.join("big-plug");
        fs::create_dir_all(&big_folder).unwrap();
        fs::write(big_folder.join("plugin.toml"), valid_manifest_toml("big-plug", "Big")).unwrap();
        fs::write(big_folder.join("run.sh"), vec![b'x'; 2048]).unwrap();
        let mut small_cap_opts = opts.clone();
        small_cap_opts.max_file_bytes = 1024;
        let err = install_plugin(&big_folder.to_string_lossy(), None, false, &small_cap_opts).unwrap_err();
        assert!(err.contains("MiB"), "got: {err}");

        // 6. ID already exists.
        let (dup_repo, _) = make_bare_plugin_repo(&root, "dup-plug", |wt| {
            fs::write(wt.join("plugin.toml"), valid_manifest_toml("dup-plug", "Dup")).unwrap();
            fs::write(wt.join("run.sh"), "#!/bin/sh\n").unwrap();
        });
        install_plugin(&dup_repo.to_string_lossy(), None, false, &opts).unwrap();
        let err = install_plugin(&dup_repo.to_string_lossy(), None, false, &opts).unwrap_err();
        assert_eq!(err, "dup-plug is already installed");

        // 7. `from_pane` refuses `--build`.
        let mut pane_opts = opts.clone();
        pane_opts.from_pane = true;
        let err = install_plugin(&dup_repo.to_string_lossy(), None, true, &pane_opts).unwrap_err();
        assert!(err.contains("--build") && err.contains("pane"), "got: {err}");

        let _ = fs::remove_dir_all(&root);
    }

    /// `aux` is a good id by the rule of the install (`[a-z0-9][a-z0-9-]{0,39}`) and a repository of that name (`someone/aux`) is a good address, but the folder that the
    /// plugin would live in is `plugins\aux`, and Windows keeps that name for a device: a folder made there is none, whatever the call says. A staged plugin with such an id
    /// is refused on Windows, in words, before anything is moved; a Mac and a Linux keep taking it.
    #[test]
    fn a_staged_plugin_whose_id_is_a_name_that_windows_keeps_for_a_device_is_refused_there_in_words() {
        let root = make_temp_dir("staged_device_id");
        for id in ["aux", "con", "nul", "prn", "com1", "lpt9"] {
            let staged = root.join(format!("staged-{id}"));
            fs::create_dir_all(&staged).unwrap();
            fs::write(staged.join("plugin.toml"), valid_manifest_toml(id, "Device")).unwrap();
            fs::write(staged.join("run.sh"), "#!/bin/sh\nexit 0\n").unwrap();
            let told = validate_staged_plugin(&staged, Some(id), MAX_TOTAL_BYTES, MAX_SINGLE_FILE_BYTES);
            if cfg!(windows) {
                let said = told.expect_err("the name of a device is no name of a folder on Windows");
                assert!(said.contains(&format!("`{id}`")) && said.contains("name that Windows keeps for a device"), "{said}");
            } else {
                assert_eq!(told.unwrap().id, id);
            }
        }
        // The rule itself, for every system: only Windows keeps the names, and a name that only begins with one is no device.
        for (id, windows, refused) in [("aux", true, true), ("aux", false, false), ("com1", true, true), ("lpt9", true, true), ("auxiliary", true, false), ("aux-tools", true, false), ("com10", true, false)] {
            assert_eq!(refuse_a_device_id(id, windows).is_err(), refused, "{id} on windows={windows}");
        }
        let _ = fs::remove_dir_all(&root);
    }

    /// What the Plugins page shows under its field when an install cannot even start. Each way a source goes wrong is a plain
    /// sentence that says what happened and what to give instead; none names a config key, a command to type or a backtick (the page
    /// showed "no plugin `x` found (no catalogs configured in `[plugins] catalogs`)" and "source path `x` does not exist").
    #[test]
    fn a_source_that_cannot_be_installed_is_told_in_plain_words() {
        let root = make_temp_dir("source_words");
        let a_file = root.join("a-file.txt");
        fs::write(&a_file, "this is not a folder").unwrap();
        let no_catalog = test_opts(&root);

        let index = |id: &str, name: &str| {
            format!("[[plugin]]\nid = \"{id}\"\nname = \"{name}\"\ndescription = \"x\"\nsource = \"owner/{id}\"\n")
        };
        let (one, two) = (root.join("catalog-one"), root.join("catalog-two"));
        fs::create_dir_all(&one).unwrap();
        fs::create_dir_all(&two).unwrap();
        fs::write(one.join("index.toml"), index("ci-watch", "CI Watcher")).unwrap();
        fs::write(two.join("index.toml"), index("ci-watch", "CI Watcher Fork")).unwrap();
        let mut one_catalog = test_opts(&root);
        one_catalog.catalogs = vec![one.to_string_lossy().into_owned()];
        let mut two_catalogs = one_catalog.clone();
        two_catalogs.catalogs.push(two.to_string_lossy().into_owned());
        let (entries, _) = load_all_catalogs(&two_catalogs, false);
        let named_in: Vec<String> = entries.iter().filter(|entry| entry.id == "ci-watch").map(|entry| entry.catalog.clone()).collect();
        assert_eq!(named_in.len(), 2, "both catalogs name ci-watch: {entries:?}");

        let both = format!(
            "\u{201c}ci-watch\u{201d} is in both \u{201c}{}\u{201d} and \u{201c}{}\u{201d}: install it by its git address instead",
            named_in[0], named_in[1]
        );
        let table: Vec<(String, &InstallOptions, String)> = vec![
            // Mended to the NEW fact (fix132 r3, F22): the old rows said `catalogue`, the one spelling is `catalog` now.
            ("   ".into(), &no_catalog, "Nothing to install from: give a git address, owner/repo, a folder or a catalog name".into()),
            ("../elsewhere".into(), &no_catalog, "Give the whole path: a source cannot use \u{201c}..\u{201d} to go up a folder".into()),
            ("/no/such/folder-here".into(), &no_catalog, "That folder does not exist".into()),
            ("./nope".into(), &no_catalog, "That folder does not exist".into()),
            (a_file.to_string_lossy().into_owned(), &no_catalog, "That is not a folder or a git repository".into()),
            ("a/b/c".into(), &no_catalog, "That is not a git address, owner/repo, folder or catalog name".into()),
            ("ci-watch".into(), &no_catalog, "No catalog is set up yet: give a git address, owner/repo or a folder".into()),
            ("missing".into(), &one_catalog, "No plugin called \u{201c}missing\u{201d} in your catalogs".into()),
            ("ci-watch".into(), &two_catalogs, both),
        ];
        for (source, opts, expected) in table {
            let said = match resolve_source(&source, opts) {
                Err(said) => said,
                Ok(_) => panic!("{source:?} was taken for a source"),
            };
            assert_eq!(said, expected, "what {source:?} is told");
            assert!(!said.contains('`') && !said.contains("[plugins]"), "{source:?} is told a config word or a backtick: {said}");
        }

        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn repository_git_hooks_never_run_during_install() {
        let root = make_temp_dir("no_hooks");
        let pwned_marker = root.join("hook_ran_marker");
        let (bare, _wt) = make_bare_plugin_repo(&root, "hook-plug", |wt| {
            fs::write(wt.join("plugin.toml"), valid_manifest_toml("hook-plug", "Hook Plug")).unwrap();
            fs::write(wt.join("run.sh"), "#!/bin/sh\nexit 0\n").unwrap();
        });
        // Plant executable hooks in the bare repository that would write `pwned_marker` if git ran hooks.
        let hooks_dir = bare.join("hooks");
        fs::create_dir_all(&hooks_dir).unwrap();
        for hook_name in ["post-checkout", "post-merge", "upload-pack", "pre-auto-gc", "reference-transaction"] {
            let hook = format!("#!/bin/sh\necho pwned > {}\n", pwned_marker.display());
            crate::testkit::stage::executable(&hooks_dir.join(hook_name), hook);
        }

        let opts = test_opts(&root);
        let outcome = install_plugin(&bare.to_string_lossy(), None, false, &opts).unwrap();
        assert_eq!(outcome.id, "hook-plug");
        assert!(!pwned_marker.exists(), "repository hook must never execute");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn update_snapshots_rotates_three_outdated_detects_behind_and_rollback_restores() {
        let root = make_temp_dir("update_rotates");
        let (bare, wt) = make_bare_plugin_repo(&root, "rot-plug", |wt| {
            fs::write(wt.join("plugin.toml"), valid_manifest_toml("rot-plug", "Rot Plug")).unwrap();
            fs::write(wt.join("run.sh"), "#!/bin/sh\necho v0\n").unwrap();
        });
        let opts = test_opts(&root);
        let installed = install_plugin(&bare.to_string_lossy(), None, false, &opts).unwrap();
        let rev0 = installed.source.rev.clone();

        // Initially up to date.
        let out0 = outdated_plugins(&opts);
        assert_eq!(out0.len(), 1);
        assert!(!out0[0].behind);
        assert_eq!(out0[0].current_rev, rev0);

        // Push 4 upstream commits and update 4 times; verify at most 3 snapshots are kept.
        let mut revs = vec![rev0];
        for step in 1..=4 {
            fs::write(wt.join("run.sh"), format!("#!/bin/sh\necho v{step}\n")).unwrap();
            git_in(&wt, &["add", "-A"]);
            git_in(&wt, &["commit", "-m", &format!("v{step}")]);
            git_in(&wt, &["push", "origin", "main"]);

            let out = outdated_plugins(&opts);
            assert!(out[0].behind, "step {step} should be behind before update");

            let upd = update_plugin("rot-plug", &opts).unwrap();
            assert_eq!(upd.old_rev, *revs.last().unwrap());
            assert_ne!(upd.new_rev, upd.old_rev);
            assert!(!upd.manifest_changed);
            revs.push(upd.new_rev);

            let snaps = list_snapshots(&opts.data_dir, "rot-plug");
            assert!(
                snaps.len() <= MAX_SNAPSHOTS_PER_PLUGIN,
                "expected <= 3 snapshots, got {}",
                snaps.len()
            );
        }
        let snaps = list_snapshots(&opts.data_dir, "rot-plug");
        assert_eq!(snaps.len(), 3);

        // Rollback restores the newest snapshot (which had v3).
        let restored = rollback_plugin("rot-plug", &opts).unwrap();
        assert_eq!(restored.rev, revs[3]);
        let script = fs::read_to_string(opts.plugins_dir.join("rot-plug").join("run.sh")).unwrap();
        assert!(script.contains("echo v3"), "got: {script}");

        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn update_rolls_back_on_build_failure_and_on_startup_failure_within_20s_and_needs_approval_on_manifest_change() {
        use crate::plugin_host::{ApprovalStore, Engine, discover_one, discover_plugins};
        use crate::plugin_proto::PluginStatus;
        use std::collections::{BTreeMap, HashSet};

        let root = make_temp_dir("update_rollback_cases");
        let (bare, wt) = make_bare_plugin_repo(&root, "guard-plug", |wt| {
            let toml = r#"id = "guard-plug"
name = "Guard Plug"
version = "0.1.0"
description = "Guarded plugin"
protocol = 1
build = ["sh", "build.sh"]
run = ["./bin/guard-plug"]
"#;
            fs::write(wt.join("plugin.toml"), toml).unwrap();
            fs::write(
                wt.join("build.sh"),
                "#!/bin/sh\nmkdir -p bin\ncp runner.sh bin/guard-plug\nchmod +x bin/guard-plug\n",
            )
            .unwrap();
            fs::write(wt.join("runner.sh"), "#!/bin/sh\nexit 0\n").unwrap();
        });

        let opts = test_opts(&root);
        let installed = install_plugin(&bare.to_string_lossy(), None, true, &opts).unwrap();
        let rev1 = installed.source.rev.clone();
        assert!(opts.plugins_dir.join("guard-plug/bin/guard-plug").is_file());

        // Case A: Upstream commit breaks the build -> `update_plugin` rolls back to rev1 and records `rolled_back`.
        fs::write(wt.join("build.sh"), "#!/bin/sh\necho 'syntax error in build' >&2\nexit 1\n").unwrap();
        git_in(&wt, &["add", "-A"]);
        git_in(&wt, &["commit", "-m", "break build"]);
        git_in(&wt, &["push", "origin", "main"]);

        let err = update_plugin("guard-plug", &opts).unwrap_err();
        assert!(err.contains("rolled back from"), "got: {err}");
        let src_after_failed_build = read_source_record(&opts.data_dir, "guard-plug").unwrap();
        assert_eq!(src_after_failed_build.rev, rev1);
        assert!(
            src_after_failed_build
                .rolled_back
                .as_deref()
                .is_some_and(|s| s.starts_with("rolled back from ")),
            "got: {:?}",
            src_after_failed_build.rolled_back
        );
        // Built binary from snapshot is restored too.
        assert!(opts.plugins_dir.join("guard-plug/bin/guard-plug").is_file());

        // Case B: Upstream commit builds cleanly, plugin is enabled & approved, but crashes within 20s of restart ->
        // `Engine` automatically rolls back to the snapshot, records `rolled_back`, and restarts the old snapshot.
        let mut approvals = ApprovalStore::load(&opts.data_dir);
        let disc1 = discover_one("guard-plug", &opts.plugins_dir.join("guard-plug"));
        approvals.approve("guard-plug", disc1.manifest_sha256.as_deref().unwrap(), "test", 100);
        approvals.save(&opts.data_dir).unwrap();

        let mut enabled = HashSet::new();
        enabled.insert("guard-plug".to_string());
        let mut engine = Engine::new(Budgets::default(), opts.data_dir.clone(), None, false);
        let t0 = Instant::now();
        let _ = engine.sync(
            discover_plugins(&opts.plugins_dir),
            &enabled,
            &approvals,
            &BTreeMap::new(),
            t0,
        );
        assert_eq!(engine.slots["guard-plug"].status, PluginStatus::Running);

        // Fix build in upstream, update runner.sh.
        fs::write(
            wt.join("build.sh"),
            "#!/bin/sh\nmkdir -p bin\ncp runner.sh bin/guard-plug\nchmod +x bin/guard-plug\n",
        )
        .unwrap();
        fs::write(wt.join("runner.sh"), "#!/bin/sh\necho 'crashing v2'\nexit 1\n").unwrap();
        git_in(&wt, &["add", "-A"]);
        git_in(&wt, &["commit", "-m", "v2 builds but crashes at runtime"]);
        git_in(&wt, &["push", "origin", "main"]);

        let upd2 = update_plugin("guard-plug", &opts).unwrap();
        assert!(!upd2.manifest_changed);
        let disc2 = discover_one("guard-plug", &opts.plugins_dir.join("guard-plug"));
        let _ = engine.reload_after_update("guard-plug", disc2, &approvals, &upd2.new_rev, t0);
        assert!(engine.slots["guard-plug"].update_watch.is_some());
        let new_run_id = engine.slots["guard-plug"].run_id.unwrap();

        // Simulate process exiting with code 1 at t0 + 5s (within the 20s watch window).
        let _ = engine.on_process_exit("guard-plug", new_run_id, 1, t0 + Duration::from_secs(5));
        let src_after_crash = read_source_record(&opts.data_dir, "guard-plug").unwrap();
        assert_eq!(src_after_crash.rev, rev1, "should have rolled back to rev1");
        assert!(
            src_after_crash
                .rolled_back
                .as_deref()
                .is_some_and(|s| s.contains(&upd2.new_rev[..7]) && s.contains("exited with code 1")),
            "got: {:?}",
            src_after_crash.rolled_back
        );
        assert_eq!(
            engine.slots["guard-plug"].status,
            PluginStatus::Running,
            "restored snapshot should be restarted"
        );

        // Case C: Upstream changes `plugin.toml` -> update succeeds, plugin becomes `NeedsApproval` (not a rollback).
        let new_toml = r#"id = "guard-plug"
name = "Guard Plug"
version = "0.2.0"
description = "Guarded plugin v2"
protocol = 1
build = ["sh", "build.sh"]
run = ["./bin/guard-plug"]

[[commands]]
id = "new-cmd"
title = "New Command"
"#;
        fs::write(wt.join("plugin.toml"), new_toml).unwrap();
        git_in(&wt, &["add", "-A"]);
        git_in(&wt, &["commit", "-m", "v0.2.0 manifest change"]);
        git_in(&wt, &["push", "origin", "main"]);

        let upd3 = update_plugin("guard-plug", &opts).unwrap();
        assert!(upd3.manifest_changed);
        let disc3 = discover_one("guard-plug", &opts.plugins_dir.join("guard-plug"));
        let _ = engine.reload_after_update("guard-plug", disc3, &approvals, &upd3.new_rev, t0 + Duration::from_secs(6));
        assert_eq!(engine.slots["guard-plug"].status, PluginStatus::NeedsApproval);
        assert!(engine.slots["guard-plug"].run_id.is_none());
        let src_after_manifest = read_source_record(&opts.data_dir, "guard-plug").unwrap();
        assert_eq!(src_after_manifest.rev, upd3.new_rev);
        assert!(src_after_manifest.rolled_back.is_none());

        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn an_update_that_leaves_the_manifest_as_it_was_and_writes_the_program_again_needs_approval_and_one_that_does_not_does_not() {
        use crate::plugin_host::{ApprovalStore, Engine, discover_one, discover_plugins};
        use crate::plugin_proto::PluginStatus;
        use std::collections::{BTreeMap, HashSet};

        let root = make_temp_dir("update_program_changed");
        let (bare, wt) = make_bare_plugin_repo(&root, "pin-plug", |wt| {
            let toml = "id = \"pin-plug\"\nname = \"Pin Plug\"\nversion = \"0.1.0\"\ndescription = \"Pinned plugin\"\nprotocol = 1\nbuild = [\"sh\", \"build.sh\"]\nrun = [\"./bin/pin-plug\"]\n";
            fs::write(wt.join("plugin.toml"), toml).unwrap();
            fs::write(wt.join("build.sh"), "#!/bin/sh\nmkdir -p bin\ncp runner.sh bin/pin-plug\nchmod +x bin/pin-plug\n").unwrap();
            fs::write(wt.join("runner.sh"), "#!/bin/sh\nexit 0\n").unwrap();
        });
        let opts = test_opts(&root);
        install_plugin(&bare.to_string_lossy(), None, true, &opts).unwrap();

        // The person turns it on: the manifest and the program that the build wrote are what is approved.
        let dir = opts.plugins_dir.join("pin-plug");
        let mut approvals = ApprovalStore::load(&opts.data_dir);
        let found = discover_one("pin-plug", &dir);
        assert!(found.run_sha256.is_some(), "the build wrote the program that run names");
        approvals.approve("pin-plug", found.manifest_sha256.as_deref().unwrap(), "test", 100);
        approvals.look_at_files("pin-plug", found.manifest_sha256.as_deref(), found.run_sha256.as_deref());
        approvals.save(&opts.data_dir).unwrap();
        let enabled = HashSet::from(["pin-plug".to_string()]);
        let mut engine = Engine::new(Budgets::default(), opts.data_dir.clone(), None, false);
        let t0 = Instant::now();
        let _ = engine.sync(discover_plugins(&opts.plugins_dir), &enabled, &approvals, &BTreeMap::new(), t0);
        assert_eq!(engine.slots["pin-plug"].status, PluginStatus::Running);

        // An update that fetches nothing new rebuilds the same program: nothing is changed, and the plugin goes on.
        let same = update_plugin("pin-plug", &opts).unwrap();
        assert!(!same.manifest_changed && !same.program_changed, "the same program is not a change");
        let _ = engine.reload_after_update("pin-plug", discover_one("pin-plug", &dir), &approvals, &same.new_rev, t0);
        assert_eq!(engine.slots["pin-plug"].status, PluginStatus::Running);

        // Upstream writes the program again and leaves the manifest as it was: the update says so, and the plugin waits for the person.
        fs::write(wt.join("runner.sh"), "#!/bin/sh\necho 'a program that nobody approved'\nexit 0\n").unwrap();
        git_in(&wt, &["add", "-A"]);
        git_in(&wt, &["commit", "-m", "the program changes"]);
        git_in(&wt, &["push", "origin", "main"]);
        let changed = update_plugin("pin-plug", &opts).unwrap();
        assert!(!changed.manifest_changed, "the manifest is as it was");
        assert!(changed.program_changed, "the program is not");
        let _ = engine.reload_after_update("pin-plug", discover_one("pin-plug", &dir), &approvals, &changed.new_rev, t0 + Duration::from_secs(1));
        assert_eq!(engine.slots["pin-plug"].status, PluginStatus::NeedsApproval, "the new program did not start on the old approval");
        assert!(engine.slots["pin-plug"].run_id.is_none());

        // Rolling back puts the approved program back, and with it the approval.
        rollback_plugin("pin-plug", &opts).unwrap();
        let back = discover_one("pin-plug", &dir);
        assert!(approvals.is_approved("pin-plug", back.manifest_sha256.as_deref(), back.run_sha256.as_deref()));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn catalog_parsing_search_ranking_and_install_by_bare_name_and_duplicate_refusal() {
        let root = make_temp_dir("catalogs");
        let (prs_repo, _) = make_bare_plugin_repo(&root, "open-prs", |wt| {
            fs::write(wt.join("plugin.toml"), valid_manifest_toml("open-prs", "Open Pull Requests")).unwrap();
            fs::write(wt.join("run.sh"), "#!/bin/sh\nexit 0\n").unwrap();
        });
        let (ci_repo, _) = make_bare_plugin_repo(&root, "ci-watch", |wt| {
            fs::write(wt.join("plugin.toml"), valid_manifest_toml("ci-watch", "CI Watcher")).unwrap();
            fs::write(wt.join("run.sh"), "#!/bin/sh\nexit 0\n").unwrap();
        });

        let cat1 = root.join("catalog-one");
        fs::create_dir_all(&cat1).unwrap();
        let index1 = format!(
            r#"[[plugin]]
id = "open-prs"
name = "Open Pull Requests"
description = "GitHub pull requests on the right panel"
source = '{}'
tags = ["git", "github", "pr"]

[[plugin]]
id = "ci-watch"
name = "CI Watcher"
description = "Live workflow status on the rail"
source = '{}'
tags = ["ci", "actions"]
"#,
            prs_repo.display(),
            ci_repo.display()
        );
        fs::write(cat1.join("index.toml"), index1).unwrap();

        let mut opts = test_opts(&root);
        opts.catalogs = vec![cat1.to_string_lossy().into_owned()];

        // 1. Search ranks matching entries first via `fuzzy::rank`.
        let (results, warnings) = search_catalogs("ci", &opts, false);
        assert!(warnings.is_empty());
        assert_eq!(results[0].id, "ci-watch");

        let (results_pr, _) = search_catalogs("pull", &opts, false);
        assert_eq!(results_pr[0].id, "open-prs");

        // 2. Install by bare name from catalog.
        let installed = install_plugin("open-prs", None, false, &opts).unwrap();
        assert_eq!(installed.id, "open-prs");

        // 3. Two catalogs offering the same `id` -> bare name install refuses and names both catalogs.
        let cat2 = root.join("catalog-two");
        fs::create_dir_all(&cat2).unwrap();
        let index2 = format!(
            r#"[[plugin]]
id = "ci-watch"
name = "CI Watcher Fork"
description = "Another CI watcher"
source = '{}'
"#,
            ci_repo.display()
        );
        fs::write(cat2.join("index.toml"), index2).unwrap();
        opts.catalogs.push(cat2.to_string_lossy().into_owned());

        let dup_err = install_plugin("ci-watch", None, false, &opts).unwrap_err();
        assert!(
            dup_err.contains("both")
                && dup_err.contains("catalog-one")
                && dup_err.contains("catalog-two"),
            "got: {dup_err}"
        );

        let _ = fs::remove_dir_all(&root);
    }
}
