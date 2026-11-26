//! `cursio plugin build` and `cursio plugin dev`: build a plugin in a scrubbed toolchain
//! environment (`Stdio::piped()`, `process_group(0)`, 5-minute budget), persist
//! `<data_dir>/plugins/<id>/build.log` and `build.json`, and format compiler diagnostics for
//! coding agents.

use crate::plugin_host::{self, Budgets, is_secret_env_name, kill_process_group, plugin_data_dir};
use crate::plugin_proto::{BuildStatus, PluginManifest};
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Stdio;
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

/// Environment variables that a toolchain on Windows cannot start without, passed on to a build when the process has them (a Unix has none of
/// these names): the system's own places (`SystemRoot`, `SystemDrive`, `windir`, `ComSpec`, `PATHEXT`), where temporary files go (`TEMP` and
/// `TMP`: the linker writes its files in the Windows folder when it is given neither, and an account without the rights to that folder gets
/// `LNK1104`), the profile and the folders of the account that cargo and rustup find their homes by, the places of the program files that the
/// search for a compiler starts from, and what a Visual Studio prompt gives the linker (`INCLUDE`, `LIB`, `LIBPATH`: without `LIB` it cannot
/// find `kernel32.lib`). None of them is a secret.
#[cfg(windows)]
pub const BUILD_WINDOWS_ENV_VARS: &[&str] = &[
    "SystemRoot",
    "SystemDrive",
    "windir",
    "ComSpec",
    "PATHEXT",
    "TEMP",
    "TMP",
    "USERPROFILE",
    "APPDATA",
    "LOCALAPPDATA",
    "ProgramData",
    "ProgramFiles",
    "ProgramFiles(x86)",
    "ProgramW6432",
    "NUMBER_OF_PROCESSORS",
    "PROCESSOR_ARCHITECTURE",
    "INCLUDE",
    "LIB",
    "LIBPATH",
];

/// A Unix has none of the names that `BUILD_WINDOWS_ENV_VARS` lists on Windows.
#[cfg(not(windows))]
pub const BUILD_WINDOWS_ENV_VARS: &[&str] = &[];

/// Builds the scrubbed environment for `cursio plugin build`.
///
/// Includes the base scrubbed plugin environment of slice 1 plus `CARGO_HOME`, `RUSTUP_HOME`,
/// `RUSTUP_TOOLCHAIN`, `TMPDIR`, `SDKROOT`, and `DEVELOPER_DIR` when set (and on Windows the names of
/// `BUILD_WINDOWS_ENV_VARS`), prepends `~/.cargo/bin`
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

    for &key in BUILD_TOOLCHAIN_ENV_VARS.iter().chain(BUILD_WINDOWS_ENV_VARS) {
        if let Some(val) = lookup(key)
            && !val.is_empty()
        {
            env.insert(key.to_string(), val);
        }
    }

    // The base environment adds two places of a Unix to the PATH after it took the folders of the person's from the root alone (`path_dirs`). On Windows a name that starts
    // with a slash and has no drive is a folder of the current drive, `C:\usr\local\bin` for the second: a folder that nobody made there and that any account may. The PATH of
    // a build is held to the folders named from the root, as every lookup of Cursio is.
    if let Some(path) = env.get("PATH") {
        let folders: Vec<String> = crate::agents::path_dirs(std::ffi::OsStr::new(path)).iter().map(|dir| dir.to_string_lossy().into_owned()).collect();
        env.insert("PATH".to_string(), folders.join(&crate::os_exec::path_separator().to_string()));
    }

    // Ensure `~/.cargo/bin` (or `$CARGO_HOME/bin`) is on PATH so `cargo` and `rustc` resolve. The account's home is `HOME` on a Unix and `USERPROFILE` on Windows,
    // which has no `HOME`: a program that was started before Rust was installed has no such folder on its PATH, and is not left without it.
    let home_name = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    let cargo_bin = env
        .get("CARGO_HOME")
        .map(|ch| PathBuf::from(ch).join("bin"))
        .or_else(|| env.get(home_name).map(|h| PathBuf::from(h).join(".cargo").join("bin")));
    if let Some(bin_dir) = cargo_bin {
        let bin_str = bin_dir.to_string_lossy().into_owned();
        let current_path = env.get("PATH").cloned().unwrap_or_default();
        // The letter between folders is the system's: a colon would cut every Windows folder from its drive.
        let separator = crate::os_exec::path_separator();
        let mut parts: Vec<String> = current_path
            .split(separator)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        if !parts.iter().any(|p| p == &bin_str) {
            parts.insert(0, bin_str);
        }
        env.insert("PATH".to_string(), parts.join(&separator.to_string()));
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
        // Whole or not at all, and through a link at the path (`atomic_file`): the next start reads what a build came to from this file.
        let _ = crate::atomic_file::write(&path, &bytes, crate::atomic_file::Mode::Usual);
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
        } else if in_error_block
            && (trimmed.is_empty()
                || trimmed.starts_with("warning:")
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

/// What a plugin that declares no `build` line is built with when it has a `Cargo.toml` (`build_plugin_dir` runs it, `build_words` says it).
const DEFAULT_BUILD: [&str; 3] = ["cargo", "build", "--release"];

/// How turning a plugin on builds it (`o5`, L5 of fix103), in the words it runs with: its `build` line, or `cargo build --release` when it
/// has none and has a `Cargo.toml` (and a `build.rs` is a program, as a `build` line is). None where nothing is built. The words are the
/// plugin author's, so they are made fit to be shown (`plugin_proto::shown`): no control character of them reaches a terminal or a card.
pub fn build_words(build: Option<&[String]>, plugin_dir: &Path) -> Option<String> {
    let words = match build {
        Some(argv) if !argv.is_empty() => argv.join(" "),
        _ if plugin_dir.join("Cargo.toml").is_file() => DEFAULT_BUILD.join(" "),
        _ => return None,
    };
    Some(crate::plugin_proto::shown(&words, crate::plugin_proto::SHOWN_AT_MOST))
}

/// What a plugin that has nothing to build is told: it has no `build` line and no `Cargo.toml`, as a Python or a Node plugin has none (its script is run as it is, `plugin_scaffold::Language`), or
/// as a program that is a file of its own. `cargo build` in such a folder would only fail, so none is run and nothing is written.
pub const NOTHING_TO_BUILD: &str = "nothing to build";

/// The outcome of a build that has nothing to build: it ended well in no time, and the words say that a reload is all that an edit of the plugin needs.
fn nothing_to_build(id: &str, data_dir: &Path) -> BuildOutcome {
    let when = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    BuildOutcome {
        exit_code: 0,
        timed_out: false,
        status: BuildStatus { ok: true, when: Some(when), message: Some(NOTHING_TO_BUILD.into()), binary: None, seconds: None, error: None, state: Some("ok".into()) },
        stdout_summary: format!("{id}: {NOTHING_TO_BUILD}: it runs as it is, so after an edit `cursio plugin reload {id}` is all that it needs\n"),
        log_path: build_log_path(data_dir, id),
    }
}

/// What a build that did not start says (fix132 r4, F18: it was `failed to start build `cargo` in DIR: No such file or directory (os error 2)`).
/// A plugin is a Rust program, so the program that is not there is nearly always `cargo` (or the `rustc` it runs): that is said as what to get,
/// not as an errno. Another program that a plugin's own `build` line names is told by `io_words::not_started`, and a folder that is gone says so
/// (a missing working folder is `NotFound` too, and a program that is there must not be called missing for it).
pub(crate) fn build_start_failure(program: &str, plugin_dir: &Path, error: &std::io::Error) -> String {
    if error.kind() == std::io::ErrorKind::NotFound {
        if !plugin_dir.is_dir() {
            return format!("plugin build could not start: the plugin's folder {} is not there", plugin_dir.display());
        }
        let name = Path::new(program).file_name().and_then(|name| name.to_str()).unwrap_or(program);
        if matches!(name, "cargo" | "rustc") {
            return format!("plugin build needs Rust ({name} was not found); get it from rustup.rs");
        }
    }
    format!("plugin build could not start in {}: {}", plugin_dir.display(), crate::io_words::not_started(program, error))
}

/// The program that the first word of a build line starts, with the PATH that the build is given in `env`: a bare name there (`npm`) is the file that
/// Windows means by it (`run_names::program_on`, as the host reads a bare name of a `run` line).
fn build_program(word: &str, env: &BTreeMap<String, String>) -> PathBuf {
    plugin_host::run_names::program_on(word, std::ffi::OsStr::new(env.get("PATH").map_or("", String::as_str)))
}

/// What a build prints on one of its pipes: the whole lines of it that fit in `most` bytes. The pipe is read to its end whatever is in it. A line that is not
/// UTF-8 (the tools of a Windows that is not English print in the code page of the console) is taken as the text that it can be: a reader that stopped at it
/// would shut the pipe on a build that has more to print, and the build would end with the code of a pipe that is shut and not with its own. A line is held to
/// one byte more than the log can be: one that is longer cannot be kept, and the rest of it is read as it comes and let go, so that a program that prints for as
/// long as its budget lasts and never ends a line holds no more than one that does.
fn drain_lines(from: impl std::io::Read, most: usize) -> String {
    use std::io::Read as _;
    let mut reader = BufReader::new(from);
    let mut buf = String::new();
    let mut line = Vec::new();
    // The rest of a line that was too long is being read.
    let mut dropping = false;
    loop {
        line.clear();
        let got = (&mut reader).take(most as u64 + 1).read_until(b'\n', &mut line).unwrap_or(0);
        if got == 0 {
            break;
        }
        let ended = line.last() == Some(&b'\n');
        if dropping {
            dropping = !ended;
            continue;
        }
        if !ended && got > most {
            dropping = true;
            continue;
        }
        let text = String::from_utf8_lossy(&line);
        if buf.len() + text.len() <= most {
            buf.push_str(&text);
        }
    }
    buf
}

/// How long a build that has ended is given for what it printed to be read to its end: the pipes close with its last program, and a build that is over has
/// nothing more to say, so this is the time of a reader that is slow to be run and not of a build.
const PIPES_CLOSE_WITHIN: Duration = Duration::from_secs(2);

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
    if build_words(build_argv, plugin_dir).is_none() {
        return Ok(nothing_to_build(id, data_dir));
    }
    let default_argv: Vec<String> = DEFAULT_BUILD.iter().map(|word| word.to_string()).collect();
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
        .map_err(|e| format!("failed to create {}: {}", p_data.display(), crate::io_words::why(&e)))?;
    let log_path = build_log_path(data_dir, id);

    let env = build_env_from_process(id, plugin_dir);
    let started = Instant::now();
    let when = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let mut cmd = crate::os_exec::command(build_program(program, &env));
    cmd.args(&argv[1..])
        .current_dir(plugin_dir)
        .env_clear()
        .envs(&env)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    crate::os_process::own_group(&mut cmd);

    let mut child = cmd.spawn().map_err(|e| build_start_failure(program, plugin_dir, &e))?;
    let pid = child.id();
    let stdout = child.stdout.take().expect("piped stdout");
    let stderr = child.stderr.take().expect("piped stderr");

    let out_handle = std::thread::spawn(move || drain_lines(stdout, MAX_BUILD_LOG_BYTES / 2));
    let err_handle = std::thread::spawn(move || drain_lines(stderr, MAX_BUILD_LOG_BYTES));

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
                return Err(format!("error waiting for build of `{id}`: {}", crate::io_words::why(&e)));
            }
        }
    }

    let elapsed = started.elapsed();
    let seconds = (elapsed.as_secs_f64() * 10.0).round() / 10.0;

    // A reader ends when the last program that has the end of its pipe is gone, so a program that the build left running (a server, a job in the
    // background) would keep this call, and the budget that a build is given, for as long as it lives. It is part of the build, and is ended with it
    // as at the end of the budget.
    if !timed_out {
        let readers_done = || out_handle.is_finished() && err_handle.is_finished();
        let until = Instant::now() + PIPES_CLOSE_WITHIN;
        while !readers_done() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        if !readers_done() {
            kill_process_group(pid, None, budgets.kill_grace);
        }
    }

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
        // Before the letter that the bound falls in: `truncate` at a byte inside a letter panics, and by now the build is over and its status is not written.
        let whole = crate::graphemes::head_bytes(&combined, MAX_BUILD_LOG_BYTES).len();
        combined.truncate(whole);
    }
    // Whole or not at all, on the disk when the write returns, and through a link at the path (`atomic_file`), as the status beside it is: a person opens
    // this file to see why a build failed, and a power cut must not leave them half of it.
    let _ = crate::atomic_file::write(&log_path, combined.as_bytes(), crate::atomic_file::Mode::Usual);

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

// ---- `cursio plugin dev` & `[plugin.<id>] watch = true` ----------------------

/// Debounce quiet period (300 ms) before rebuilding after a plugin source edit.
pub const DEV_DEBOUNCE: Duration = Duration::from_millis(300);

/// Maximum wait (1 s) during a continuous stream of edits before forcing a rebuild.
pub const DEV_MAX_WAIT: Duration = Duration::from_secs(1);

/// Returns true when `path` is one of the plugin files watched by `cursio plugin dev`:
/// `plugin.toml`, `Cargo.toml`, or a file inside `src/` (excluding `target/`, `.git/`, and
/// editor backup files).
pub fn is_plugin_source_path(plugin_root: &Path, path: &Path) -> bool {
    let rel = path.strip_prefix(plugin_root).unwrap_or(path);
    let mut parts = rel.components();
    let Some(first) = parts.next() else {
        return false;
    };
    let first_str = first.as_os_str().to_string_lossy();
    if matches!(first_str.as_ref(), "target" | ".git") {
        return false;
    }
    let file_name = path
        .file_name()
        .map(|f| f.to_string_lossy())
        .unwrap_or_default();
    if file_name.is_empty()
        || file_name.starts_with('.')
        || file_name.ends_with('~')
        || file_name.ends_with(".swp")
        || file_name.ends_with(".tmp")
    {
        return false;
    }
    if parts.next().is_none() {
        matches!(first_str.as_ref(), "plugin.toml" | "Cargo.toml")
    } else {
        first_str == "src"
    }
}

/// Pure debounced watcher state machine for `cursio plugin dev` and `[plugin.<id>] watch = true`.
///
/// Holds no clock or OS handle so unit tests can feed bursts of file changes with synthetic
/// `Instant` timestamps without sleeping.
#[derive(Clone, Debug)]
pub struct DevWatcher {
    #[cfg(test)]
    plugin_root: PathBuf,
    quiet: Duration,
    every: Duration,
    heard: Option<(Instant, Instant)>,
    woke: Option<Instant>,
}

impl DevWatcher {
    pub fn new(plugin_root: PathBuf) -> Self {
        Self::with_debounce(plugin_root, DEV_DEBOUNCE, DEV_MAX_WAIT)
    }

    pub fn with_debounce(_plugin_root: PathBuf, quiet: Duration, every: Duration) -> Self {
        Self {
            #[cfg(test)]
            plugin_root: _plugin_root,
            quiet,
            every,
            heard: None,
            woke: None,
        }
    }

    /// Returns true if `path` is a watched plugin file (`src/**`, `Cargo.toml`, `plugin.toml`).
    #[cfg(test)]
    pub fn is_relevant_path(&self, path: &Path) -> bool {
        is_plugin_source_path(&self.plugin_root, path)
    }

    /// Records a file modification event at `now` if `path` is relevant.
    #[cfg(test)]
    pub fn note_path(&mut self, path: &Path, now: Instant) -> bool {
        if !self.is_relevant_path(path) {
            return false;
        }
        self.note_event(now);
        true
    }

    /// Records a relevant change at `now`.
    pub fn note_event(&mut self, now: Instant) {
        self.heard = Some(match self.heard {
            Some((first, _)) => (first, now),
            None => (now, now),
        });
    }

    /// Returns the `Instant` at which the debounced rebuild is due, if any change is pending.
    pub fn due(&self) -> Option<Instant> {
        let (first, last) = self.heard?;
        let still = last + self.quiet;
        let spaced = self.woke.map_or(still, |woke| still.max(woke + self.every));
        Some(spaced.min(first + self.every))
    }

    /// Returns true and clears the pending state when `now >= due()`.
    pub fn poll(&mut self, now: Instant) -> bool {
        if self.due().is_none_or(|due| now < due) {
            return false;
        }
        self.heard = None;
        self.woke = Some(now);
        true
    }

    /// Advances the state machine at `now`; when a debounced build is due, invokes `build_fn`
    /// and (if the build succeeded) `reload_fn`, returning the formatted output line.
    #[cfg(test)]
    pub fn step<B, R>(&mut self, now: Instant, mut build_fn: B, mut reload_fn: R) -> Option<String>
    where
        B: FnMut() -> BuildOutcome,
        R: FnMut() -> bool,
    {
        if !self.poll(now) {
            return None;
        }
        let outcome = build_fn();
        let reloaded = if outcome.status.ok { reload_fn() } else { false };
        Some(format_dev_output(&outcome, reloaded))
    }
}

/// Formats the output of one `cursio plugin dev` rebuild (`built in 4.1s` or compiler errors).
pub fn format_dev_output(outcome: &BuildOutcome, reloaded: bool) -> String {
    if outcome.status.ok && outcome.status.message.as_deref() == Some(NOTHING_TO_BUILD) {
        // A plugin with nothing to build is only reloaded: there was no build to take time.
        return if reloaded { "changed (reloaded)\n".to_string() } else { "changed\n".to_string() };
    }
    if outcome.status.ok {
        let secs = outcome.status.seconds.unwrap_or(0.0);
        if reloaded {
            format!("built in {secs:.1}s (reloaded)\n")
        } else {
            format!("built in {secs:.1}s\n")
        }
    } else {
        outcome.stdout_summary.clone()
    }
}

fn snapshot_source_tree(plugin_root: &Path) -> BTreeMap<PathBuf, (u64, u128)> {
    let mut out = BTreeMap::new();
    for top in ["plugin.toml", "Cargo.toml"] {
        let p = plugin_root.join(top);
        if let Ok(meta) = fs::metadata(&p) {
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            out.insert(p, (meta.len(), mtime));
        }
    }
    fn walk_src(dir: &Path, out: &mut BTreeMap<PathBuf, (u64, u128)>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if name_str.starts_with('.') || name_str.ends_with('~') || name_str.ends_with(".swp") {
                continue;
            }
            if path.is_dir() {
                walk_src(&path, out);
            } else if let Ok(meta) = entry.metadata() {
                let mtime = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_nanos())
                    .unwrap_or(0);
                out.insert(path, (meta.len(), mtime));
            }
        }
    }
    walk_src(&plugin_root.join("src"), &mut out);
    out
}

/// Live filesystem watcher for a plugin directory used by `cursio plugin dev` and by the session
/// server when `[plugin.<id>] watch = true`.
///
/// Uses `crate::watch::start_plugin` (`notify` / FSEvents with 300 ms `Debounce`) when compiled
/// with `gui`, plus a lightweight mtime snapshot so changes are caught on headless builds too.
pub struct HostPluginWatcher {
    plugin_root: PathBuf,
    #[cfg(feature = "gui")]
    notify_watch: Option<(crate::watch::Watch, std::sync::mpsc::Receiver<()>)>,
    last_snapshot: BTreeMap<PathBuf, (u64, u128)>,
    debounce: DevWatcher,
}

impl HostPluginWatcher {
    pub fn new(plugin_root: PathBuf) -> Self {
        #[cfg(feature = "gui")]
        let notify_watch = crate::watch::start_plugin(&plugin_root).ok();
        let last_snapshot = snapshot_source_tree(&plugin_root);
        let debounce = DevWatcher::new(plugin_root.clone());
        Self {
            plugin_root,
            #[cfg(feature = "gui")]
            notify_watch,
            last_snapshot,
            debounce,
        }
    }

    /// Checks whether a debounced rebuild is ready at `now`.
    pub fn poll(&mut self, now: Instant) -> bool {
        #[cfg(feature = "gui")]
        if let Some((_, ref rx)) = self.notify_watch {
            let mut woke = false;
            while rx.try_recv().is_ok() {
                woke = true;
            }
            if woke {
                self.last_snapshot = snapshot_source_tree(&self.plugin_root);
                return true;
            }
        }

        let current = snapshot_source_tree(&self.plugin_root);
        if current != self.last_snapshot {
            self.last_snapshot = current;
            self.debounce.note_event(now);
        }
        self.debounce.poll(now)
    }
}

static DEV_STOP_REQUESTED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

extern "C" fn handle_dev_sigint(_sig: libc::c_int) {
    DEV_STOP_REQUESTED.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// Runs `cursio plugin dev <id>`: watches `src/`, `Cargo.toml`, and `plugin.toml` with a 300 ms
/// debounce, rebuilds on change, reloads when the plugin is enabled and approved, prints one line
/// per build (`built in 4.1s` or the compiler errors), and exits cleanly on Ctrl-C. A plugin that has
/// nothing to build (a Python or a Node script) is only reloaded, and the line says `changed`.
pub fn run_dev_loop(
    id: &str,
    plugin_dir: &Path,
    data_dir: &Path,
    budgets: &Budgets,
) -> Result<i32, String> {
    use std::io::Write as _;

    DEV_STOP_REQUESTED.store(false, std::sync::atomic::Ordering::SeqCst);
    unsafe {
        libc::signal(
            libc::SIGINT,
            handle_dev_sigint as *const () as libc::sighandler_t,
        );
    }

    let mut watcher = HostPluginWatcher::new(plugin_dir.to_path_buf());
    while !DEV_STOP_REQUESTED.load(std::sync::atomic::Ordering::SeqCst) {
        let now = Instant::now();
        if watcher.poll(now) {
            let disc = plugin_host::discover_one(id, plugin_dir);
            match &disc.manifest {
                Ok(manifest) => {
                    match build_plugin_dir(
                        id,
                        plugin_dir,
                        data_dir,
                        manifest.build.as_deref(),
                        Some(&manifest.run),
                        budgets,
                    ) {
                        Ok(outcome) => {
                            let mut reloaded = false;
                            let mut needs_approval = false;
                            if outcome.status.ok {
                                let (cfg, _) = crate::config::Config::load();
                                let approvals = plugin_host::ApprovalStore::load(data_dir);
                                // The program that the build has just written is what an approval is asked about, not the one of the look before it.
                                let built = plugin_host::discover_one(id, plugin_dir);
                                let enabled = cfg.enabled_plugins_set().contains(id);
                                let approved = approvals.is_approved(id, built.manifest_sha256.as_deref(), built.run_sha256.as_deref());
                                needs_approval = enabled && !approved;
                                if enabled
                                    && approved
                                    && let Ok(mut line) = crate::server::Line::open(false)
                                    && let Ok(crate::wire::Reply::Plugins { .. }) =
                                        line.call(&crate::wire::Request::PluginReload {
                                            id: id.to_string(),
                                        })
                                {
                                    reloaded = true;
                                }
                            }
                            print!("{}", format_dev_output(&outcome, reloaded));
                            if needs_approval {
                                println!("needs approval: its plugin.toml or the program that it runs changed (`cursio plugin enable {id}` in your terminal turns it on again)");
                            }
                            let _ = std::io::stdout().flush();
                        }
                        Err(err) => {
                            println!("error: {err}");
                        }
                    }
                }
                Err(reason) => {
                    println!("error: plugin.toml is invalid: {reason}");
                }
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(0)
}


// The log of a build is written as the status beside it is.
#[cfg(test)]
mod build_log_tests;
// A bare name in a build line is the file that Windows means by it.
#[cfg(test)]
mod program_tests;
#[cfg(test)]
mod status_tests;

// What a build is given of the environment on Windows.
#[cfg(test)]
mod env_tests;

// How the log of a build is cut when it is over its bound.
#[cfg(test)]
mod log_cut_tests;

// What is left of a build that is over, and what a build that is over is not waited on for.
#[cfg(test)]
mod ended_build_tests;

// How the output of a build is read when a line of it has no end.
#[cfg(test)]
mod drain_tests;

// The stand-in build of `tests` that is a script on a Unix, as a batch file on Windows.
#[cfg(all(test, windows))]
mod standin_batch_tests;

// A plugin that has nothing to build (a Python or a Node script): the build says so and writes nothing, and the watch only reloads.
#[cfg(test)]
mod script_build_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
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
        // The PATH of the system the test runs on: a Windows one has `;` between its folders and a drive in each, and the folders of a Unix PATH would be none there.
        let path = if cfg!(windows) { r"C:\Windows\system32;C:\Windows" } else { "/usr/bin:/bin" };
        let fake_vars: BTreeMap<&str, &str> = BTreeMap::from([
            ("HOME", "/Users/alice"),
            ("USER", "alice"),
            ("PATH", path),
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
        // The letter that the system puts between the folders of a path (`\` on Windows), and the one between the folders of a list (`;` there).
        let (slash, list) = (std::path::MAIN_SEPARATOR, crate::os_exec::path_separator());
        assert_eq!(
            env.get("CARGO_TARGET_DIR").map(String::as_str),
            Some(format!("/tmp/plugins/demo{slash}target").as_str())
        );
        // The folders of the PATH that was given follow `~/.cargo/bin`. The two of the Windows PATH above are kept (each has a drive) and the two places of a Unix are not added to them;
        // `/usr/bin:/bin` is no folder on Windows (a name that begins with a slash is a folder of the current drive, and the PATH of a plugin has none), which is why the PATH is another there.
        let cargo_bin = format!("/Users/alice/.cargo{slash}bin");
        let path = env.get("PATH").unwrap();
        assert!(
            if cfg!(windows) { *path == format!("{cargo_bin}{list}C:\\Windows\\system32{list}C:\\Windows") } else { path.starts_with(&format!("{cargo_bin}{list}")) },
            "expected ~/.cargo/bin prepended to PATH, got: {path:?}"
        );

        assert!(!env.contains_key("CURSIO_PANE"));
        assert!(!env.contains_key("ANTHROPIC_API_KEY"));
        assert!(!env.contains_key("OPENAI_API_KEY"));
        assert!(!env.contains_key("GITHUB_TOKEN"));
        assert!(!env.contains_key("MY_CUSTOM_SECRET"));
    }

    #[cfg(unix)]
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

    #[test]
    fn dev_watcher_reacts_once_for_a_burst_of_writes_with_fake_clock() {
        let plugin_root = PathBuf::from("/tmp/plugins/demo");
        let mut watcher = DevWatcher::new(plugin_root.clone());
        let t0 = Instant::now();

        // Ignored paths (`target/`, `.git/`, editor swap files) do not trigger a wake.
        assert!(!watcher.note_path(&plugin_root.join("target/release/demo"), t0));
        assert!(!watcher.note_path(&plugin_root.join(".git/index"), t0));
        assert!(!watcher.note_path(&plugin_root.join("src/.main.rs.swp"), t0));
        assert!(watcher.due().is_none());

        // Burst of 4 writes across `src/main.rs`, `Cargo.toml`, and `plugin.toml` within 180 ms.
        assert!(watcher.note_path(&plugin_root.join("src/main.rs"), t0));
        assert!(watcher.note_path(&plugin_root.join("src/main.rs"), t0 + Duration::from_millis(50)));
        assert!(watcher.note_path(&plugin_root.join("Cargo.toml"), t0 + Duration::from_millis(110)));
        assert!(watcher.note_path(&plugin_root.join("plugin.toml"), t0 + Duration::from_millis(180)));

        let mut build_calls = 0usize;
        let mut reload_calls = 0usize;
        let make_outcome = || BuildOutcome {
            exit_code: 0,
            timed_out: false,
            status: BuildStatus {
                ok: true,
                when: Some(1_700_000_000),
                message: Some("built in 0.4s".into()),
                binary: Some("/tmp/plugins/demo/target/release/demo".into()),
                seconds: Some(0.4),
                error: None,
                state: Some("ok".into()),
            },
            stdout_summary: "demo: built in 0.4s\n".into(),
            log_path: PathBuf::from("/tmp/data/plugins/demo/build.log"),
        };

        // Before 300 ms after the last write (180 + 200 = 380 ms < 480 ms): no build fires.
        assert!(
            watcher
                .step(
                    t0 + Duration::from_millis(380),
                    || {
                        build_calls += 1;
                        make_outcome()
                    },
                    || {
                        reload_calls += 1;
                        true
                    }
                )
                .is_none()
        );
        assert_eq!(build_calls, 0);

        // At 180 + 300 = 480 ms: exactly ONE build and ONE reload fire for the entire burst.
        let line = watcher
            .step(
                t0 + Duration::from_millis(480),
                || {
                    build_calls += 1;
                    make_outcome()
                },
                || {
                    reload_calls += 1;
                    true
                },
            )
            .expect("debounced build should fire at 480 ms");
        assert_eq!(build_calls, 1);
        assert_eq!(reload_calls, 1);
        assert_eq!(line, "built in 0.4s (reloaded)\n");

        // Subsequent polls with no new file events do nothing.
        assert!(
            watcher
                .step(
                    t0 + Duration::from_millis(900),
                    || {
                        build_calls += 1;
                        make_outcome()
                    },
                    || true
                )
                .is_none()
        );
        assert_eq!(build_calls, 1);
    }

    #[cfg(unix)]
    #[test]
    fn enabling_plugin_with_missing_binary_builds_once_first_or_marks_failed() {
        use crate::plugin_host::{ApprovalStore, Engine, EngineEffect, discover_plugins};
        use crate::plugin_proto::PluginStatus;
        use std::collections::HashSet;

        let root = temp_dir("build-on-enable");
        let plugins_dir = root.join("plugins");
        let data_dir = root.join("data");
        let dir = crate::plugin_scaffold::scaffold_plugin(&plugins_dir, "auto-build", None).unwrap();

        // Replace `build` in `plugin.toml` with a fast `sh -c` stand-in that writes `target/release/auto-build`.
        let manifest_text = r#"id = "auto-build"
name = "Auto Build"
version = "0.1.0"
description = "Test build on enable"
protocol = 1
run = ["target/release/auto-build"]
build = ["sh", "-c", "mkdir -p target/release && printf '#!/bin/sh\nexit 0\n' > target/release/auto-build && chmod +x target/release/auto-build"]
"#;
        fs::write(dir.join("plugin.toml"), manifest_text).unwrap();

        let disc = discover_plugins(&plugins_dir);
        assert_eq!(disc.len(), 1);
        let sha = disc[0].manifest_sha256.clone().unwrap();

        // Before enabling: plugin is Off with build state `"not built"`.
        let mut engine = Engine::new(Budgets::default(), data_dir.clone(), None, false);
        let mut approvals = ApprovalStore::default();
        let mut enabled = HashSet::new();
        let user_configs = BTreeMap::new();
        let now = Instant::now();
        let _ = engine.sync(disc.clone(), &enabled, &approvals, &user_configs, now);
        let summaries = engine.summaries();
        assert_eq!(summaries[0].status, PluginStatus::Off);
        assert_eq!(
            summaries[0].last_build.as_ref().and_then(|b| b.state.as_deref()),
            Some("not built")
        );

        // Person enables and approves the plugin while `target/release/auto-build` is missing:
        // status becomes `Building` and `EngineEffect::BuildAndStart` is emitted.
        enabled.insert("auto-build".to_string());
        approvals.approve("auto-build", &sha, "cli", 1_700_000_000);
        let effects = engine.sync(disc.clone(), &enabled, &approvals, &user_configs, now);
        assert_eq!(engine.summaries()[0].status, PluginStatus::Building);
        let build_effect = effects.iter().find(|e| matches!(e, EngineEffect::BuildAndStart { .. }));
        assert!(build_effect.is_some(), "expected BuildAndStart effect, got: {effects:?}");

        // Execute the stand-in build and feed `on_build_finished` -> transitions to `Running` (`Spawn`).
        let outcome = build_plugin_dir(
            "auto-build",
            &dir,
            &data_dir,
            disc[0].manifest.as_ref().unwrap().build.as_deref(),
            Some(&disc[0].manifest.as_ref().unwrap().run),
            &Budgets::default(),
        )
        .unwrap();
        assert!(outcome.status.ok);
        let after = engine.on_build_finished("auto-build", &outcome, now);
        assert!(after.iter().any(|e| matches!(e, EngineEffect::Spawn { .. })));
        assert_eq!(engine.summaries()[0].status, PluginStatus::Running);

        // If the build fails when binary is missing, status becomes `Failed(build error line)`.
        let _ = fs::remove_file(dir.join("target/release/auto-build"));
        let fail_outcome = BuildOutcome {
            exit_code: 1,
            timed_out: false,
            status: BuildStatus {
                ok: false,
                when: Some(1_700_000_001),
                message: Some("src/main.rs:9:5: error[E0425]: cannot find value `x`".into()),
                binary: None,
                seconds: Some(0.2),
                error: Some("src/main.rs:9:5: error[E0425]: cannot find value `x`".into()),
                state: Some("failed".into()),
            },
            stdout_summary: String::new(),
            log_path: build_log_path(&data_dir, "auto-build"),
        };
        let _ = engine.on_build_finished("auto-build", &fail_outcome, now);
        assert_eq!(
            engine.summaries()[0].status,
            PluginStatus::Failed("src/main.rs:9:5: error[E0425]: cannot find value `x`".into())
        );

        let _ = fs::remove_dir_all(&root);
    }

    /// What a tool of a Windows that is not English prints is in the code page of its console, bytes that are not UTF-8 (this is "Не удается найти файл" in
    /// 866, the Russian one); a Unix has such a line when a tool prints a name that is in another code page. The lines before it and after it are read.
    #[test]
    fn what_a_build_prints_is_read_to_its_end_whatever_bytes_a_line_of_it_has() {
        let printed = [
            b"   Compiling demo v0.1.0\n".as_slice(),
            b"\x8d\xa5 \xe3\xa4\xa0\xa5\xe2\xe1\xef \xad\xa0\xa9\xe2\xa8 \xe4\xa0\xa9\xab\n",
            b"error: could not compile `demo` due to 1 previous error\n",
        ]
        .concat();
        for most in [MAX_BUILD_LOG_BYTES, MAX_BUILD_LOG_BYTES / 2] {
            let text = drain_lines(printed.as_slice(), most);
            assert_eq!(text.lines().count(), 3, "{text:?}");
            assert!(text.starts_with("   Compiling demo v0.1.0\n"), "{text:?}");
            assert!(text.ends_with("error: could not compile `demo` due to 1 previous error\n"), "{text:?}");
        }
    }

    /// Windows only: a build that prints a line in the code page of the console and then more than a pipe holds ends with its own code, and not with the one
    /// of a pipe that was shut on it. (`cmd /c type` prints a file as it is, and is the stand-in; on a Unix the read that matters is the one of the test above.)
    #[cfg(windows)]
    #[test]
    fn a_build_that_prints_a_line_in_the_code_page_of_the_console_and_then_much_more_ends_with_its_own_code() {
        let scratch = crate::testkit::scratch::Scratch::new("plugin-build-code-page");
        let plugin_dir = scratch.create().join("plugin");
        fs::create_dir_all(&plugin_dir).unwrap();
        let mut printed = b"\x8d\xa5 \xe3\xa4\xa0\xa5\xe2\xe1\xef \xad\xa0\xa9\xe2\xa8 \xe4\xa0\xa9\xab\r\n".to_vec();
        for n in 0..4000 {
            printed.extend_from_slice(format!("   Compiling crate-{n:04} v0.1.0\r\n").as_bytes());
        }
        printed.extend_from_slice(b"    Finished release in 1.0s\r\n");
        fs::write(plugin_dir.join("printed.txt"), &printed).unwrap();
        let argv: Vec<String> = ["cmd", "/d", "/c", "type", "printed.txt"].iter().map(|word| word.to_string()).collect();
        let budgets = Budgets { build_timeout: crate::testkit::slack_for(Duration::from_secs(10)), ..Budgets::default() };
        let built = build_plugin_dir("demo", &plugin_dir, &scratch.path().join("data"), Some(&argv), None, &budgets).expect("the build runs");
        assert!(!built.timed_out, "the build was left waiting for its output to be read, and killed for the time it took");
        assert_eq!(built.exit_code, 0, "the build ended with the code of the pipe that was shut on it: {}", built.stdout_summary);
        let log = fs::read_to_string(&built.log_path).unwrap();
        assert!(log.contains("Compiling crate-3999"), "the log has the lines after the one that is not UTF-8");
        assert!(log.trim_end().ends_with("Finished release in 1.0s"), "the log ends where the output of the build does");
    }
}


