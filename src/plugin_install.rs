//! Plugin installation (`cursio plugin install`), updates (`update`), snapshots and rollback
//! (`rollback`), remote staleness checks (`outdated`), and catalog search (`search`).
//!
//! All git operations invoke the system `git` binary with `GIT_TERMINAL_PROMPT=0`,
//! `-c core.hooksPath=/dev/null` (so repository hooks never execute), `Stdio::piped()`,
//! `.process_group(0)`, and a hard timeout that kills the entire process group on expiry.

use crate::config::{self, Config};
use crate::plugin_host::{
    Budgets, is_valid_plugin_id, kill_process_group, now_ms, parse_manifest, write_source_record,
};
use crate::plugin_proto::{PROTOCOL_VERSION, PluginManifest, PluginSource};
use crate::procinfo::home;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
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
    pub fn from_env_and_config(_cfg: &Config, from_pane: bool) -> Self {
        InstallOptions {
            plugins_dir: config::plugins_dir(),
            data_dir: config::data_dir(),
            catalogs: Vec::new(),
            from_pane,
            max_total_bytes: MAX_TOTAL_BYTES,
            max_file_bytes: MAX_SINGLE_FILE_BYTES,
            git_timeout: GIT_TIMEOUT,
            budgets: Budgets::default(),
        }
    }
}

/// Result of a completed `install_plugin` operation.
#[derive(Clone, Debug)]
pub struct InstallOutcome {
    pub id: String,
    pub manifest: PluginManifest,
    pub source: PluginSource,
    pub dir: PathBuf,
    pub build_outcome: Option<crate::plugin_build::BuildOutcome>,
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

/// Extracts the expected plugin folder/id stem from a git URL or filesystem path.
pub fn source_folder_stem(raw: &str) -> Option<String> {
    let trimmed = raw
        .trim()
        .trim_end_matches('/')
        .trim_end_matches(".git")
        .trim_end_matches('/');
    let after_colon = if trimmed.starts_with("git@") {
        trimmed.split_once(':').map(|(_, p)| p).unwrap_or(trimmed)
    } else {
        trimmed
    };
    let stem = after_colon.rsplit('/').next()?.trim();
    if stem.is_empty() {
        None
    } else {
        Some(stem.to_string())
    }
}

fn expand_tilde(raw: &str) -> PathBuf {
    if let Some(rest) = raw.strip_prefix("~/") {
        home().unwrap_or_default().join(rest)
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

fn resolve_source(raw: &str, opts: &InstallOptions) -> Result<ResolvedSource, String> {
    let s = raw.trim();
    if s.is_empty() {
        return Err("plugin source must not be empty".to_string());
    }
    if s.split(['/', '\\']).any(|seg| seg == "..") {
        return Err(format!("refused: source `{s}` contains `..`"));
    }

    if is_git_url(s) {
        if let Some(file_path) = s.strip_prefix("file://")
            && Path::new(file_path).components().any(|c| matches!(c, Component::ParentDir))
        {
            return Err(format!("refused: source `{s}` contains `..`"));
        }
        return Ok(ResolvedSource::Git {
            url: s.to_string(),
            label: None,
            expected_id: source_folder_stem(s),
            default_ref: None,
        });
    }

    let expanded = expand_tilde(s);
    if expanded.exists() || s.starts_with('/') || s.starts_with("./") || s.starts_with("~/") {
        if !expanded.exists() {
            return Err(format!("source path `{s}` does not exist"));
        }
        let canon = fs::canonicalize(&expanded).unwrap_or(expanded);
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
        return Err(format!("source `{s}` is not a directory or git repository"));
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

    Err(format!(
        "cannot resolve plugin source `{s}` (pass a git URL, `owner/repo`, a local folder, or a catalog plugin name)"
    ))
}

fn resolve_bare_name_in_catalogs(name: &str, opts: &InstallOptions) -> Result<ResolvedSource, String> {
    if opts.catalogs.is_empty() {
        return Err(format!(
            "no plugin `{name}` found (no catalogs configured in `[plugins] catalogs`)"
        ));
    }
    let (entries, _warnings) = load_all_catalogs(opts, false);
    let matches: Vec<&CatalogEntry> = entries.iter().filter(|e| e.id == name).collect();
    match matches.as_slice() {
        [] => Err(format!("no plugin `{name}` found in configured catalogs")),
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
            "plugin `{name}` is offered by both `{}` and `{}`: install by full source URL instead",
            first.catalog, second.catalog
        )),
    }
}

/// Runs `git` with `GIT_TERMINAL_PROMPT=0`, `-c core.hooksPath=/dev/null`, `Stdio::piped()`,
/// `.process_group(0)`, and a hard timeout that kills the process group on expiry.
pub fn run_git_command(args: &[&str], cwd: Option<&Path>, timeout: Duration) -> Result<String, String> {
    let mut env_vars = BTreeMap::new();
    for key in ["PATH", "HOME", "USER", "LOGNAME", "TMPDIR", "SSH_AUTH_SOCK", "SYSTEMROOT"] {
        if let Ok(val) = std::env::var(key) {
            env_vars.insert(key.to_string(), val);
        }
    }
    env_vars.insert("GIT_TERMINAL_PROMPT".to_string(), "0".to_string());
    env_vars.insert("GIT_ASKPASS".to_string(), "echo".to_string());
    env_vars.insert("LC_ALL".to_string(), "C".to_string());

    let git_bin = crate::disk::git().unwrap_or_else(|| PathBuf::from("git"));
    let mut cmd = Command::new(git_bin);
    cmd.env_clear()
        .envs(&env_vars)
        .arg("-c")
        .arg("core.hooksPath=/dev/null")
        .arg("-c")
        .arg("core.fsmonitor=false")
        .arg("-c")
        .arg("protocol.file.allow=always")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);

    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }

    let mut child = cmd.spawn().map_err(|e| format!("failed to spawn git: {e}"))?;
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
        let detail = stderr
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .or_else(|| stdout.lines().rev().find(|l| !l.trim().is_empty()))
            .unwrap_or("git command failed")
            .trim();
        return Err(detail.to_string());
    }
    Ok(stdout)
}

fn make_staging_dir(data_dir: &Path) -> Result<PathBuf, String> {
    let base = data_dir.join("plugins").join(".staging");
    fs::create_dir_all(&base).map_err(|e| format!("create {}: {e}", base.display()))?;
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

fn clone_git_to_staging(
    url: &str,
    ref_: Option<&str>,
    staging_dir: &Path,
    timeout: Duration,
) -> Result<String, String> {
    let staging_str = staging_dir.to_string_lossy().into_owned();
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
        if let Some(r) = ref_ {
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
/// can inspect and reject outward-pointing symlinks.
fn copy_tree_preserving_symlinks(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("create {}: {e}", dst.display()))?;
    let entries = fs::read_dir(src).map_err(|e| format!("read {}: {e}", src.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("read entry in {}: {e}", src.display()))?;
        let name = entry.file_name();
        let src_path = entry.path();
        let dst_path = dst.join(&name);
        let meta = fs::symlink_metadata(&src_path)
            .map_err(|e| format!("stat {}: {e}", src_path.display()))?;
        let ft = meta.file_type();
        if ft.is_symlink() {
            let target = fs::read_link(&src_path)
                .map_err(|e| format!("readlink {}: {e}", src_path.display()))?;
            #[cfg(unix)]
            std::os::unix::fs::symlink(&target, &dst_path)
                .map_err(|e| format!("symlink {}: {e}", dst_path.display()))?;
        } else if ft.is_dir() {
            copy_tree_preserving_symlinks(&src_path, &dst_path)?;
        } else if ft.is_file() {
            fs::copy(&src_path, &dst_path)
                .map_err(|e| format!("copy {}: {e}", src_path.display()))?;
        }
    }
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
/// - `manifest.id` matches `[a-z0-9][a-z0-9-]{0,39}` and matches `expected_folder` when known,
/// - `manifest.protocol <= PROTOCOL_VERSION`.
pub fn validate_staged_plugin(
    staging_dir: &Path,
    expected_folder: Option<&str>,
    max_total_bytes: u64,
    max_file_bytes: u64,
) -> Result<PluginManifest, String> {
    let canon_root = fs::canonicalize(staging_dir)
        .map_err(|e| format!("resolve staging folder {}: {e}", staging_dir.display()))?;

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
        .map_err(|e| format!("line 1: cannot read plugin.toml ({e})"))?;

    let expected = expected_folder.unwrap_or("");
    let manifest = parse_manifest(&raw, expected)?;

    if !is_strict_install_id(&manifest.id) {
        return Err(format!(
            "line 1: id `{}` must match [a-z0-9][a-z0-9-]{{0,39}}",
            manifest.id
        ));
    }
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

    Ok(manifest)
}

fn validate_tree_walk(
    root: &Path,
    current: &Path,
    total_bytes: &mut u64,
    max_total_bytes: u64,
    max_file_bytes: u64,
) -> Result<(), String> {
    let entries = fs::read_dir(current).map_err(|e| format!("read {}: {e}", current.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("read entry in {}: {e}", current.display()))?;
        let path = entry.path();
        let rel = path.strip_prefix(root).unwrap_or(&path);
        if rel.components().any(|c| matches!(c, Component::ParentDir)) {
            return Err(format!("refused: path `{}` contains `..`", rel.display()));
        }
        let meta = fs::symlink_metadata(&path)
            .map_err(|e| format!("stat {}: {e}", rel.display()))?;
        let ft = meta.file_type();
        if ft.is_symlink() {
            let target = fs::read_link(&path)
                .map_err(|e| format!("readlink {}: {e}", rel.display()))?;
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
            if let Ok(canon_target) = fs::canonicalize(&path)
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
                return Err(format!(
                    "refused: file `{}` is {:.1} MiB (at most {:.0} MiB allowed)",
                    rel.display(),
                    len as f64 / (1024.0 * 1024.0),
                    max_file_bytes as f64 / (1024.0 * 1024.0),
                ));
            }
            *total_bytes = total_bytes.saturating_add(len);
            if *total_bytes > max_total_bytes {
                return Err(format!(
                    "refused: plugin is {:.1} MiB in all (at most {:.0} MiB allowed)",
                    *total_bytes as f64 / (1024.0 * 1024.0),
                    max_total_bytes as f64 / (1024.0 * 1024.0),
                ));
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

/// Formats the human-readable report printed by `cursio plugin install`.
pub fn format_install_report(
    manifest: &PluginManifest,
    source: &PluginSource,
    build_summary: Option<&str>,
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
    if let Some(build) = build_summary {
        for line in build.lines() {
            out.push_str(line);
            out.push('\n');
        }
    }
    out.push_str(&format!(
        "{}: installed OFF; turn it on in Settings -> Plugins, or `cursio plugin enable {}` in your own terminal\n",
        manifest.id, manifest.id
    ));
    out
}

/// Installs a plugin from `source_arg` (`https://...`, `ssh://...`, `git@host:path`, `owner/repo`,
/// a local folder/repo, or a bare catalog `NAME`) into `<plugins_dir>/<id>/` and records
/// `<data_dir>/plugins/<id>/source.json`. Never enables the plugin.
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

    let staged_result = (|| -> Result<(PluginManifest, PluginSource), String> {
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
                copy_tree_preserving_symlinks(path, &staging_dir)?;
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
            return Err(format!(
                "{} is already installed: `cursio plugin update {}`",
                manifest.id, manifest.id
            ));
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
        Ok((manifest, source_record))
    })();

    let (manifest, source_record) = match staged_result {
        Ok(pair) => pair,
        Err(err) => {
            let _ = fs::remove_dir_all(&staging_dir);
            return Err(err);
        }
    };

    fs::create_dir_all(&opts.plugins_dir)
        .map_err(|e| format!("create {}: {e}", opts.plugins_dir.display()))?;
    let dest_dir = opts.plugins_dir.join(&manifest.id);
    if let Err(e) = fs::rename(&staging_dir, &dest_dir) {
        // Fallback if staging_dir and plugins_dir are on different filesystems.
        if let Err(copy_err) = copy_tree_preserving_symlinks(&staging_dir, &dest_dir) {
            let _ = fs::remove_dir_all(&staging_dir);
            return Err(format!("move staged plugin to {}: {e} ({copy_err})", dest_dir.display()));
        }
        let _ = fs::remove_dir_all(&staging_dir);
    }

    write_source_record(&opts.data_dir, &manifest.id, &source_record)?;

    let mut build_outcome = None;
    if build {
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
    );

    Ok(InstallOutcome {
        id: manifest.id.clone(),
        manifest,
        source: source_record,
        dir: dest_dir,
        build_outcome,
        summary_text,
    })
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
        let mut s: String = trimmed.chars().take(max_chars.saturating_sub(1)).collect();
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
            .map_err(|e| format!("read {}: {e}", expanded.join("index.toml").display()))?;
        return parse_catalog_index(&raw, s);
    }

    let url = if is_git_url(s) || expanded.exists() {
        if expanded.exists() {
            fs::canonicalize(&expanded)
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
            fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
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
        if refresh || now_secs.saturating_sub(last_fetched) >= CATALOG_TTL_SECS {
            if run_git_command(&["fetch", "--depth", "1", "origin"], Some(&cache_dir), timeout).is_ok() {
                let _ = run_git_command(&["reset", "--hard", "FETCH_HEAD"], Some(&cache_dir), timeout);
                remove_git_hooks(&cache_dir);
                let _ = fs::write(&stamp_path, format!("{now_secs}\n"));
            }
        }
    }

    let raw = fs::read_to_string(cache_dir.join("index.toml"))
        .map_err(|e| format!("missing index.toml ({e})"))?;
    parse_catalog_index(&raw, s)
}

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
        let git_bin = crate::disk::git().unwrap_or_else(|| PathBuf::from("git"));
        let mut cmd = Command::new(git_bin);
        crate::testkit::git::hermetic(&mut cmd);
        let out = cmd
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
        std::os::unix::fs::symlink(&outside_file, symlink_folder.join("leak.txt")).unwrap();
        let err = install_plugin(&symlink_folder.to_string_lossy(), None, false, &opts).unwrap_err();
        assert!(err.contains("symlink") && err.contains("outside"), "got: {err}");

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
        assert_eq!(err, "dup-plug is already installed: `cursio plugin update dup-plug`");

        // 7. `from_pane` refuses `--build`.
        let mut pane_opts = opts.clone();
        pane_opts.from_pane = true;
        let err = install_plugin(&dup_repo.to_string_lossy(), None, true, &pane_opts).unwrap_err();
        assert!(err.contains("--build") && err.contains("pane"), "got: {err}");

        let _ = fs::remove_dir_all(&root);
    }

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
            let hp = hooks_dir.join(hook_name);
            fs::write(&hp, format!("#!/bin/sh\necho pwned > {}\n", pwned_marker.display())).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&hp, fs::Permissions::from_mode(0o755)).unwrap();
            }
        }

        let opts = test_opts(&root);
        let outcome = install_plugin(&bare.to_string_lossy(), None, false, &opts).unwrap();
        assert_eq!(outcome.id, "hook-plug");
        assert!(!pwned_marker.exists(), "repository hook must never execute");

        let _ = fs::remove_dir_all(&root);
    }
}
