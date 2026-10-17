//! `cursio plugin build` and `cursio plugin dev`: build a plugin in a scrubbed toolchain
//! environment (`Stdio::piped()`, `process_group(0)`, 5-minute budget), persist
//! `<data_dir>/plugins/<id>/build.log` and `build.json`, and format compiler diagnostics for
//! coding agents.

use crate::plugin_host::{self, Budgets, is_secret_env_name, kill_process_group, plugin_data_dir};
use crate::plugin_proto::{BuildStatus, PluginManifest};
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Maximum size of `<data_dir>/plugins/<id>/build.log` on disk (1 MiB).
pub const MAX_BUILD_LOG_BYTES: usize = 1024 * 1024;

/// Maximum number of compiler error lines printed to stdout by `cursio plugin build`.
pub const MAX_STDOUT_ERROR_LINES: usize = 40;

/// Environment variables allowed in a plugin build process in addition to the base scrubbed
/// plugin environment (`HOME`, `USER`, `LOGNAME`, `LANG`, `PATH`, `TERM`, `NO_COLOR`, `CURSIO_PLUGIN`).
pub const BUILD_TOOLCHAIN_ENV_VARS: &[&str] = &[
    "CARGO_HOME",
    "RUSTUP_HOME",
    "RUSTUP_TOOLCHAIN",
    "TMPDIR",
    "SDKROOT",
    "DEVELOPER_DIR",
];

/// Builds the scrubbed environment for `cursio plugin build`.
///
/// Includes the base scrubbed plugin environment of slice 1 plus `CARGO_HOME`, `RUSTUP_HOME`,
/// `RUSTUP_TOOLCHAIN`, `TMPDIR`, `SDKROOT`, and `DEVELOPER_DIR` when set, prepends `~/.cargo/bin`
/// to `PATH`, and sets `CARGO_TARGET_DIR` to `<plugin_dir>/target`. Never includes `CURSIO_PANE`
/// or any secret credential (`*_API_KEY`, `*_TOKEN`, `*_SECRET`, `ANTHROPIC_*`, `OPENAI_*`,
/// `CURSOR_*`, `CLAUDE_*`).
pub fn build_env(
    plugin_id: &str,
    plugin_dir: &Path,
    lookup: impl Fn(&str) -> Option<String>,
) -> BTreeMap<String, String> {
    let mut env = plugin_host::build_plugin_env(plugin_id, Path::new(""), &[], &lookup);
    env.remove("CURSIO_SOCK");

    for &key in BUILD_TOOLCHAIN_ENV_VARS {
        if let Some(val) = lookup(key)
            && !val.is_empty()
        {
            env.insert(key.to_string(), val);
        }
    }

    // Ensure `~/.cargo/bin` (or `$CARGO_HOME/bin`) is on PATH so `cargo` and `rustc` resolve.
    let cargo_bin = env
        .get("CARGO_HOME")
        .map(|ch| PathBuf::from(ch).join("bin"))
        .or_else(|| env.get("HOME").map(|h| PathBuf::from(h).join(".cargo/bin")));
    if let Some(bin_dir) = cargo_bin {
        let bin_str = bin_dir.to_string_lossy().into_owned();
        let current_path = env.get("PATH").cloned().unwrap_or_default();
        let mut parts: Vec<String> = current_path
            .split(':')
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        if !parts.iter().any(|p| p == &bin_str) {
            parts.insert(0, bin_str);
        }
        env.insert("PATH".to_string(), parts.join(":"));
    }

    env.insert(
        "CARGO_TARGET_DIR".to_string(),
        plugin_dir.join("target").to_string_lossy().into_owned(),
    );

    // Defensive sweep: never allow `CURSIO_PANE` or any secret variable name.
    env.retain(|k, _| k != "CURSIO_PANE" && !is_secret_env_name(k));
    env
}

/// Builds the scrubbed plugin build environment from the current process's environment.
pub fn build_env_from_process(plugin_id: &str, plugin_dir: &Path) -> BTreeMap<String, String> {
    build_env(plugin_id, plugin_dir, |k| std::env::var(k).ok())
}

/// Path to `<data_dir>/plugins/<id>/build.log`.
pub fn build_log_path(data_dir: &Path, id: &str) -> PathBuf {
    plugin_data_dir(data_dir, id).join("build.log")
}

/// Path to `<data_dir>/plugins/<id>/build.json`.
pub fn build_status_path(data_dir: &Path, id: &str) -> PathBuf {
    plugin_data_dir(data_dir, id).join("build.json")
}

/// Persists `BuildStatus` to `<data_dir>/plugins/<id>/build.json`.
pub fn save_build_status(data_dir: &Path, id: &str, status: &BuildStatus) {
    let dir = plugin_data_dir(data_dir, id);
    let _ = fs::create_dir_all(&dir);
    let path = build_status_path(data_dir, id);
    if let Ok(bytes) = serde_json::to_vec_pretty(status) {
        let _ = fs::write(path, bytes);
    }
}

/// Loads `BuildStatus` from `<data_dir>/plugins/<id>/build.json`, or synthesizes a `"not built"`
/// status when the plugin declares a `build` command and its binary is not yet on disk.
pub fn load_build_status(
    data_dir: &Path,
    id: &str,
    plugin_dir: &Path,
    manifest: Option<&PluginManifest>,
) -> Option<BuildStatus> {
    let path = build_status_path(data_dir, id);
    if let Ok(raw) = fs::read_to_string(&path)
        && let Ok(status) = serde_json::from_str::<BuildStatus>(&raw)
    {
        return Some(status);
    }
    let m = manifest?;
    if m.build.is_none() && !plugin_dir.join("Cargo.toml").is_file() {
        return None;
    }
    let bin_rel = m.run.first().cloned();
    let bin_path = bin_rel.as_ref().map(|rel| plugin_dir.join(rel));
    if let Some(ref bp) = bin_path
        && bp.is_file()
    {
        return Some(BuildStatus {
            ok: true,
            when: None,
            message: Some("built".into()),
            binary: Some(bp.to_string_lossy().into_owned()),
            seconds: None,
            error: None,
            state: Some("ok".into()),
        });
    }
    Some(BuildStatus::not_built(
        bin_path.map(|p| p.to_string_lossy().into_owned()),
    ))
}

/// Extracts the first compiler error summary (with `file:line` when present) and at most
/// `MAX_STDOUT_ERROR_LINES` lines of error diagnostics from raw compiler output.
pub fn extract_compiler_errors(log_output: &str) -> (Option<String>, Vec<String>) {
    let lines: Vec<&str> = log_output.lines().collect();
    let mut first_summary: Option<String> = None;
    let mut collected: Vec<String> = Vec::new();
    let mut in_error_block = false;

    for (idx, &raw_line) in lines.iter().enumerate() {
        let trimmed = raw_line.trim();
        let is_error_header = trimmed.starts_with("error[")
            || trimmed.starts_with("error:")
            || trimmed.contains(": error:")
            || trimmed.contains(": error[");

        if is_error_header {
            // Skip Cargo's trailing summary line `error: could not compile ...` if we already have
            // a real compiler diagnostic.
            if (trimmed.starts_with("error: could not compile")
                || trimmed.starts_with("error: build failed"))
                && first_summary.is_some()
            {
                in_error_block = false;
                continue;
            }
            in_error_block = true;
            if first_summary.is_none() {
                // Look ahead up to 3 lines for `--> file:line:col` so the one-line summary carries
                // both the location and the error message.
                let mut location: Option<&str> = None;
                for &next in lines.iter().skip(idx + 1).take(3) {
                    let nt = next.trim_start();
                    if let Some(rest) = nt.strip_prefix("-->") {
                        let loc = rest.trim();
                        if !loc.is_empty() {
                            location = Some(loc);
                            break;
                        }
                    }
                }
                first_summary = Some(match location {
                    Some(loc) => format!("{loc}: {trimmed}"),
                    None => trimmed.to_string(),
                });
            }
        } else if in_error_block && trimmed.is_empty() {
            in_error_block = false;
            continue;
        } else if in_error_block
            && (trimmed.starts_with("warning:")
                || trimmed.starts_with("Compiling ")
                || trimmed.starts_with("Finished "))
        {
            in_error_block = false;
            continue;
        }

        if in_error_block && collected.len() < MAX_STDOUT_ERROR_LINES {
            collected.push(raw_line.to_string());
        }
    }

    if first_summary.is_none() {
        // Fallback: first non-empty line if the build command failed without `error:`.
        if let Some(line) = lines.iter().map(|l| l.trim()).find(|l| !l.is_empty()) {
            first_summary = Some(line.to_string());
        }
    }
    if collected.is_empty() {
        for &line in lines.iter().take(MAX_STDOUT_ERROR_LINES) {
            if !line.trim().is_empty() {
                collected.push(line.to_string());
            }
        }
    }

    (first_summary, collected)
}

/// Result of running a plugin build (`cursio plugin build ID`).
#[derive(Clone, Debug)]
pub struct BuildOutcome {
    pub exit_code: i32,
    pub timed_out: bool,
    pub status: BuildStatus,
    pub stdout_summary: String,
    pub log_path: PathBuf,
}

/// Runs the plugin's `build` command in `plugin_dir` using the scrubbed build environment,
/// enforces `budgets.build_timeout` (killing the process group on timeout), and writes
/// `<data_dir>/plugins/<id>/build.log` and `build.json`.
pub fn build_plugin_dir(
    id: &str,
    plugin_dir: &Path,
    data_dir: &Path,
    build_argv: Option<&[String]>,
    run_argv: Option<&[String]>,
    budgets: &Budgets,
) -> Result<BuildOutcome, String> {
    let default_argv = vec![
        "cargo".to_string(),
        "build".to_string(),
        "--release".to_string(),
    ];
    let argv: &[String] = match build_argv {
        Some(a) if !a.is_empty() => a,
        _ => &default_argv,
    };
    let program = &argv[0];
    if program.trim().is_empty() || program.contains("..") {
        return Err(format!("unsafe build program `{program}`"));
    }

    let p_data = plugin_data_dir(data_dir, id);
    fs::create_dir_all(&p_data)
        .map_err(|e| format!("failed to create {}: {e}", p_data.display()))?;
    let log_path = build_log_path(data_dir, id);

    let env = build_env_from_process(id, plugin_dir);
    let started = Instant::now();
    let when = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let mut cmd = Command::new(program);
    cmd.args(&argv[1..])
        .current_dir(plugin_dir)
        .env_clear()
        .envs(&env)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("failed to start build `{program}` in {}: {e}", plugin_dir.display()))?;
    let pid = child.id();
    let stdout = child.stdout.take().expect("piped stdout");
    let stderr = child.stderr.take().expect("piped stderr");

    let out_handle = std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        let mut buf = String::new();
        let mut line = String::new();
        while reader.read_line(&mut line).unwrap_or(0) > 0 {
            if buf.len() + line.len() <= MAX_BUILD_LOG_BYTES / 2 {
                buf.push_str(&line);
            }
            line.clear();
        }
        buf
    });
    let err_handle = std::thread::spawn(move || {
        let mut reader = BufReader::new(stderr);
        let mut buf = String::new();
        let mut line = String::new();
        while reader.read_line(&mut line).unwrap_or(0) > 0 {
            if buf.len() + line.len() <= MAX_BUILD_LOG_BYTES {
                buf.push_str(&line);
            }
            line.clear();
        }
        buf
    });

    let deadline = started + budgets.build_timeout;
    let mut timed_out = false;
    let mut exit_status = None;

    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                exit_status = Some(status);
                break;
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    timed_out = true;
                    kill_process_group(pid, Some(child), budgets.kill_grace);
                    break;
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            Err(e) => {
                kill_process_group(pid, Some(child), budgets.kill_grace);
                return Err(format!("error waiting for build of `{id}`: {e}"));
            }
        }
    }

    let elapsed = started.elapsed();
    let seconds = (elapsed.as_secs_f64() * 10.0).round() / 10.0;

    let out_text = out_handle.join().unwrap_or_default();
    let err_text = err_handle.join().unwrap_or_default();
    let mut combined = String::with_capacity(out_text.len() + err_text.len() + 64);
    if !err_text.is_empty() {
        combined.push_str(&err_text);
    }
    if !out_text.is_empty() {
        if !combined.is_empty() && !combined.ends_with('\n') {
            combined.push('\n');
        }
        combined.push_str(&out_text);
    }
    if combined.len() > MAX_BUILD_LOG_BYTES {
        combined.truncate(MAX_BUILD_LOG_BYTES);
    }
    let _ = fs::write(&log_path, &combined);

    let bin_path = run_argv
        .and_then(|r| r.first())
        .map(|rel| plugin_dir.join(rel).to_string_lossy().into_owned());

    if timed_out {
        let msg = format!("build timed out after {:.1}s", budgets.build_timeout.as_secs_f64());
        let status = BuildStatus {
            ok: false,
            when: Some(when),
            message: Some(msg.clone()),
            binary: bin_path,
            seconds: Some(seconds),
            error: Some(msg.clone()),
            state: Some("timeout".into()),
        };
        save_build_status(data_dir, id, &status);
        let stdout_summary = format!("error: {msg}\nbuild log: {}\n", log_path.display());
        return Ok(BuildOutcome {
            exit_code: 124,
            timed_out: true,
            status,
            stdout_summary,
            log_path,
        });
    }

    let ok = exit_status.map(|s| s.success()).unwrap_or(false);
    if ok {
        let msg = format!("built in {seconds:.1}s");
        let status = BuildStatus {
            ok: true,
            when: Some(when),
            message: Some(msg.clone()),
            binary: bin_path,
            seconds: Some(seconds),
            error: None,
            state: Some("ok".into()),
        };
        save_build_status(data_dir, id, &status);
        let stdout_summary = format!("{id}: {msg}\nbuild log: {}\n", log_path.display());
        Ok(BuildOutcome {
            exit_code: 0,
            timed_out: false,
            status,
            stdout_summary,
            log_path,
        })
    } else {
        let (first_err, err_lines) = extract_compiler_errors(&combined);
        let summary_line = first_err.unwrap_or_else(|| "build failed".to_string());
        let status = BuildStatus {
            ok: false,
            when: Some(when),
            message: Some(summary_line.clone()),
            binary: bin_path,
            seconds: Some(seconds),
            error: Some(summary_line),
            state: Some("failed".into()),
        };
        save_build_status(data_dir, id, &status);
        let mut body = err_lines.join("\n");
        if !body.is_empty() {
            body.push('\n');
        }
        body.push_str(&format!("build log: {}\n", log_path.display()));
        Ok(BuildOutcome {
            exit_code: 1,
            timed_out: false,
            status,
            stdout_summary: body,
            log_path,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "cursio-plugin-build-{tag}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn build_env_allows_rust_toolchain_and_strips_secrets_and_cursio_pane() {
        let plugin_dir = PathBuf::from("/tmp/plugins/demo");
        let fake_vars: BTreeMap<&str, &str> = BTreeMap::from([
            ("HOME", "/Users/alice"),
            ("USER", "alice"),
            ("PATH", "/usr/bin:/bin"),
            ("CARGO_HOME", "/Users/alice/.cargo"),
            ("RUSTUP_HOME", "/Users/alice/.rustup"),
            ("RUSTUP_TOOLCHAIN", "stable-aarch64-apple-darwin"),
            ("TMPDIR", "/var/folders/tmp"),
            ("SDKROOT", "/Library/Developer/CommandLineTools/SDKs/MacOSX.sdk"),
            ("DEVELOPER_DIR", "/Library/Developer/CommandLineTools"),
            ("CURSIO_PANE", "42"),
            ("ANTHROPIC_API_KEY", "sk-ant-secret"),
            ("OPENAI_API_KEY", "sk-openai-secret"),
            ("GITHUB_TOKEN", "ghp_secret"),
            ("MY_CUSTOM_SECRET", "top-secret"),
        ]);

        let env = build_env("demo", &plugin_dir, |k| fake_vars.get(k).map(|s| (*s).to_string()));
        assert_eq!(env.get("CARGO_HOME").map(String::as_str), Some("/Users/alice/.cargo"));
        assert_eq!(env.get("RUSTUP_HOME").map(String::as_str), Some("/Users/alice/.rustup"));
        assert_eq!(
            env.get("RUSTUP_TOOLCHAIN").map(String::as_str),
            Some("stable-aarch64-apple-darwin")
        );
        assert_eq!(env.get("TMPDIR").map(String::as_str), Some("/var/folders/tmp"));
        assert!(env.contains_key("SDKROOT"));
        assert!(env.contains_key("DEVELOPER_DIR"));
        assert_eq!(
            env.get("CARGO_TARGET_DIR").map(String::as_str),
            Some("/tmp/plugins/demo/target")
        );
        assert!(
            env.get("PATH")
                .unwrap()
                .starts_with("/Users/alice/.cargo/bin:"),
            "expected ~/.cargo/bin prepended to PATH, got: {:?}",
            env.get("PATH")
        );

        assert!(!env.contains_key("CURSIO_PANE"));
        assert!(!env.contains_key("ANTHROPIC_API_KEY"));
        assert!(!env.contains_key("OPENAI_API_KEY"));
        assert!(!env.contains_key("GITHUB_TOKEN"));
        assert!(!env.contains_key("MY_CUSTOM_SECRET"));
    }

    #[test]
    fn stand_in_build_records_ok_error_with_file_line_and_timeout() {
        let root = temp_dir("standin");
        let plugin_dir = root.join("plugins/demo");
        let data_dir = root.join("data");
        fs::create_dir_all(plugin_dir.join("target/release")).unwrap();

        // 1. Successful stand-in build.
        let ok_argv = vec![
            "sh".to_string(),
            "-c".to_string(),
            "printf '#!/bin/sh\\nexit 0\\n' > target/release/demo && chmod +x target/release/demo".to_string(),
        ];
        let run_argv = vec!["target/release/demo".to_string()];
        let out_ok = build_plugin_dir(
            "demo",
            &plugin_dir,
            &data_dir,
            Some(&ok_argv),
            Some(&run_argv),
            &Budgets::default(),
        )
        .expect("stand-in build should run");
        assert_eq!(out_ok.exit_code, 0);
        assert!(!out_ok.timed_out);
        assert!(out_ok.status.ok);
        assert_eq!(out_ok.status.state.as_deref(), Some("ok"));
        assert!(out_ok.status.when.is_some());
        assert!(out_ok.status.seconds.is_some());
        assert!(out_ok.stdout_summary.contains("demo: built in"));
        assert!(out_ok.stdout_summary.contains("build log:"));

        // Loaded status matches saved status.
        let loaded = load_build_status(&data_dir, "demo", &plugin_dir, None).expect("saved build.json");
        assert!(loaded.ok);
        assert_eq!(loaded.state.as_deref(), Some("ok"));

        // 2. Failing stand-in build with compiler errors and >40 lines of noise.
        let err_argv = vec![
            "sh".to_string(),
            "-c".to_string(),
            concat!(
                "echo '   Compiling demo v0.1.0 (/tmp/demo)' >&2; ",
                "echo 'error[E0425]: cannot find value `missing_var` in this scope' >&2; ",
                "echo '  --> src/main.rs:14:9' >&2; ",
                "echo '   |' >&2; ",
                "echo '14 |         missing_var + 1' >&2; ",
                "echo '   |         ^^^^^^^^^^^ not found in this scope' >&2; ",
                "echo '' >&2; ",
                "echo 'error: could not compile `demo` (bin \"demo\") due to 1 previous error' >&2; ",
                "exit 101"
            )
            .to_string(),
        ];
        let out_err = build_plugin_dir(
            "demo",
            &plugin_dir,
            &data_dir,
            Some(&err_argv),
            Some(&run_argv),
            &Budgets::default(),
        )
        .expect("failing stand-in build should return BuildOutcome");
        assert_eq!(out_err.exit_code, 1);
        assert!(!out_err.status.ok);
        assert_eq!(out_err.status.state.as_deref(), Some("failed"));
        let msg = out_err.status.message.as_deref().unwrap_or("");
        assert!(
            msg.contains("src/main.rs:14:9") && msg.contains("error[E0425]"),
            "expected file:line and error code in message, got: {msg}"
        );
        assert!(out_err.stdout_summary.contains("error[E0425]"));
        assert!(out_err.stdout_summary.contains("src/main.rs:14:9"));
        assert!(
            out_err.stdout_summary.lines().last().unwrap().starts_with("build log: "),
            "last line must be build log path, got: {}",
            out_err.stdout_summary
        );

        // 3. Timed-out stand-in build with shortened `Budgets.build_timeout`.
        let slow_argv = vec![
            "sh".to_string(),
            "-c".to_string(),
            "sleep 5".to_string(),
        ];
        let fast_budgets = Budgets {
            build_timeout: Duration::from_millis(80),
            kill_grace: Duration::from_millis(30),
            ..Budgets::default()
        };
        let out_timeout = build_plugin_dir(
            "demo",
            &plugin_dir,
            &data_dir,
            Some(&slow_argv),
            Some(&run_argv),
            &fast_budgets,
        )
        .expect("timed-out stand-in build should return BuildOutcome");
        assert_eq!(out_timeout.exit_code, 124);
        assert!(out_timeout.timed_out);
        assert!(!out_timeout.status.ok);
        assert_eq!(out_timeout.status.state.as_deref(), Some("timeout"));

        let _ = fs::remove_dir_all(&root);
    }
}

