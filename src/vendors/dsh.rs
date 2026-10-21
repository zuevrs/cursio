//! Vendor specification for DeepSeek CLI (`dsh`).

use super::{VendorAcpQuirks, VendorHooks, VendorId, VendorSpec};
use crate::hooks::{Told, Verdict, other_step, text};
use crate::install::{Hooked, backup_path, change, read_for_status, shown};
use crate::plugins;
use crate::wire::AgentState;
use serde_json::Value;
use std::path::{Path, PathBuf};

pub struct DshHooks;
pub static HOOKS: DshHooks = DshHooks;

pub struct DshQuirks;
pub static QUIRKS: DshQuirks = DshQuirks;

pub const SPEC: VendorSpec = VendorSpec {
    id: VendorId::Dsh,
    key: "dsh",
    display_name: "dsh",
    chip_label: "dsh",
    tui_binary: "dsh",
    binaries: &["dsh"],
    aliases: &[],
    default_acp_command: Some("dsh --profile acp"),
    starts_as_thread: false,
    requires_base_binary_on_path: false,
    initial_prompt_flag: None,
    config_env_var: None,
    config_env_vars: &[],
    default_home_rel: ".dsh",
    keeps_local_session_files: false,
    link_keeps_address: true,
    elicit_other_suffix: None,
    logo: "cursio/logo-deepseek.svg",
    mcp_config_rel: None,
    mcp_config_alt_rels: &[],
    mcp_config_in_home_root: false,
    mcp_shape: None,
    mcp_entry_has_type: false,
    mcp_remote_url_key: "url",
    mcp_cli_setup: None,
    mcp_project_discovery_rels: &[],
    mcp_home_discovery_rels: &[],
    mcp_has_embedded_projects_table: false,
    skills_subdir: None,
    no_skills_reason: Some("dsh has no skills folder that Cursio knows"),
    parent_dir_marks_presence: false,
    can_take_session_start_hint: true,
    prompt_folders: &[],
    hooks: Some(&HOOKS),
    sessions: None,
    acp_quirks: &QUIRKS,
    asked_sessions: Some(&ASKED),
};

pub struct DshAsked;

pub static ASKED: DshAsked = DshAsked;

impl super::VendorAskedStore for DshAsked {
    fn sessions(
        &self,
        roots: &[PathBuf],
        dir: &Path,
        reach: crate::sessions::Reach<'_>,
    ) -> Vec<crate::sessions::Past> {
        crate::asked::sessions_in(crate::sessions::Product::Dsh, dir, roots, reach)
    }

    fn has_content(&self, dir: &Path, who: &str, cwd: &Path, id: &str) -> bool {
        crate::asked::has_content(dir, who, cwd, id)
            || crate::acp::dsh_history::load(id, cwd).is_some_and(|h| !h.updates.is_empty())
    }
}

impl VendorAcpQuirks for DshQuirks {
    fn local_history(&self, session: &str, cwd: &Path) -> Option<Vec<Value>> {
        crate::acp::dsh_history::load(session, cwd).map(|h| h.updates)
    }
}

impl VendorHooks for DshHooks {
    fn parse_hook_stdin(&self, report: &Value) -> Verdict {
        dsh(report)
    }

    fn folder(&self) -> PathBuf {
        plugins::dsh::folder()
    }

    fn is_installed_in(&self, folder: &Path) -> (Hooked, String) {
        dsh_hooked_in(folder)
    }

    fn install_or_remove_in(&self, folder: &Path, verb: &str, dry: bool, _trust: bool) -> (Vec<String>, Option<String>) {
        dsh_command_in(folder, verb, dry)
    }

    fn session_start_reply(&self, _report: &Value, hint: &str) -> Option<String> {
        Some(hint.to_string())
    }
}

/// What Cursio's plugin for dsh tells (`extensions/dsh.mjs`, which `cursio hooks install dsh` puts in dsh's home). dsh
/// has no hook that runs a command, so the plugin listens where its agent loop says what it does and runs
/// `cursio hook dsh` with one of these on standard input, in the order they happened. `event` says which:
///
/// - `session-start` (`source`): a session began or was taken up again.
/// - `running`: a turn began (dsh's `agent/status`); `prompt` (`prompt`): what the user asked it (`agent/pre-step`).
/// - `tool` (`tool_name`, `tool_input`): a step is done (`tools/result`).
/// - `waiting` (`kind`: `approval` or `question`, `tool_name`, `message`): it stopped for the user (`approval/request`,
///   `user-questions/request`); `resumed`: the user answered.
/// - `done` (`message`: what it answered): the turn is over. `error` (`message`): it is over because of an error
///   (`agent/error`).
///
/// And `session_id` with all that the agent itself does, which is what `dsh --resume` is given.
pub fn dsh(report: &Value) -> Verdict {
    let working = |task: Option<String>, activity: Option<String>| {
        Verdict::Say(Told { state: Some(AgentState::Working), task, activity, ..Told::default() })
    };
    let said = |key: &str| text(report, key).map(str::to_string);
    match text(report, "event") {
        Some("session-start") => match text(report, "source") {
            Some("startup" | "resume" | "clear") | None => Verdict::Clear,
            Some(_) => Verdict::Nothing,
        },
        Some("running" | "resumed") => working(None, None),
        Some("prompt") => working(said("prompt"), None),
        Some("tool") => {
            let input = report.get("tool_input").unwrap_or(&Value::Null);
            working(None, text(report, "tool_name").and_then(|tool| other_step(tool, input)))
        }
        Some("waiting") => Verdict::state(
            AgentState::Waiting,
            said("message").or_else(|| match (text(report, "kind"), text(report, "tool_name")) {
                (Some("question"), _) => Some("Has a question".to_string()),
                (_, Some(tool)) => Some(format!("Wants to use {tool}")),
                // Nothing is known of what it waits for: `Needs you` says it.
                _ => None,
            }),
        ),
        Some("done") => Verdict::state(AgentState::Done, said("message")),
        Some("error") => Verdict::state(AgentState::Error, said("message")),
        _ => Verdict::Nothing,
    }
}

/// How dsh stands with Cursio's plugin, and the file that names it: two things are in its home, the plugin and the
/// block in `cordis.patch.yml` that names it, and one of the two is `Partly`.
pub(crate) fn dsh_hooked_in(folder: &Path) -> (Hooked, String) {
    let (patch, plugin) = (folder.join(plugins::dsh::PATCH_FILE), folder.join(plugins::dsh::PLUGIN_FILE));
    let place = shown(&patch);
    if !folder.exists() {
        return (Hooked::NotHere, place);
    }
    let (patch_text, plugin_text) = match (read_for_status(&patch), read_for_status(&plugin)) {
        (Ok(patch_text), Ok(plugin_text)) => (patch_text, plugin_text),
        (Err(problem), _) | (_, Err(problem)) => return (Hooked::Unreadable(problem), place),
    };
    let named = match plugins::dsh::has(patch_text.as_deref()) {
        Ok(named) => named,
        Err(problem) => return (Hooked::Unreadable(format!("{place} {problem}")), place),
    };
    let state = match plugin_text.as_deref() {
        None if !named => Hooked::No,
        None => Hooked::Partly(1, 2),
        Some(text) if !plugins::dsh::plugin_is_ours(text) => {
            Hooked::Unreadable(format!("{} is somebody else's file, not Cursio's", shown(&plugin)))
        }
        Some(_) if !named => Hooked::Partly(1, 2),
        Some(text) if text == plugins::dsh::PLUGIN => Hooked::Yes,
        Some(_) => Hooked::Old,
    };
    (state, place)
}

/// What the verb comes to for dsh, whose home is `folder`.
pub(crate) fn dsh_command_in(folder: &Path, verb: &str, dry: bool) -> (Vec<String>, Option<String>) {
    let (patch, plugin) = (folder.join(plugins::dsh::PATCH_FILE), folder.join(plugins::dsh::PLUGIN_FILE));
    match verb {
        "status" => {
            let (state, place) = dsh_hooked_in(folder);
            let said = match state {
                Hooked::NotHere | Hooked::No => format!("no plugin in {place}"),
                Hooked::Yes => format!("installed in {place}, and the plugin is {}", shown(&plugin)),
                Hooked::Old => format!(
                    "{place} names an older Cursio's plugin ({}); `cursio hooks install dsh` brings it up to date",
                    shown(&plugin)
                ),
                Hooked::Partly(..) | Hooked::Untrusted(_) => format!(
                    "only half of it is there (the block in {place}, and the plugin file {}); `cursio hooks install dsh` puts the rest",
                    shown(&plugin)
                ),
                Hooked::Unreadable(problem) => return (Vec::new(), Some(problem)),
            };
            (vec![said], None)
        }
        "install" => dsh_install(&patch, &plugin, dry),
        _ => dsh_uninstall(&patch, &plugin, dry),
    }
}

/// The plugin goes in first, so that the patch file never names a file that is not there (dsh does not start with a
/// plugin it cannot load), and nothing is written at all when the patch file cannot be added to.
pub(crate) fn dsh_install(patch: &Path, plugin: &Path, dry: bool) -> (Vec<String>, Option<String>) {
    let fit = read_for_status(patch)
        .and_then(|text| plugins::dsh::add(text.as_deref()).map_err(|problem| format!("{} {problem}", patch.display())));
    if let Err(problem) = fit {
        return (Vec::new(), Some(problem));
    }
    let plugin_done = change(plugin, dry, |text| match text {
        Some(text) if !plugins::dsh::plugin_is_ours(text) => {
            Err("is somebody else's file, not Cursio's; it is left as it is (move it away, and Cursio puts its own)".into())
        }
        Some(text) if text == plugins::dsh::PLUGIN => Ok(None),
        _ => Ok(Some(plugins::dsh::PLUGIN.to_string())),
    });
    let plugin_done = match plugin_done {
        Ok(done) => done,
        Err(problem) => return (Vec::new(), Some(problem)),
    };
    let patch_done = match change(patch, dry, plugins::dsh::add) {
        Ok(done) => done,
        Err(problem) => return (Vec::new(), Some(problem)),
    };
    let mut lines = vec![
        plugin_done.says(plugin, "put Cursio's plugin in", "has Cursio's plugin already"),
        patch_done.says(patch, "added Cursio's plugin to", "already names Cursio's plugin"),
    ];
    let unchanged = plugin_done.nothing() && patch_done.nothing();
    if !dry && !unchanged {
        lines.push("(a dsh that is running reads its patches when it starts: it counts from its next start)".to_string());
    }
    (lines, None)
}

/// The block goes out of the patch file first, so that it never names a plugin that is gone. A plugin file that is
/// not Cursio's is left where it is.
pub(crate) fn dsh_uninstall(patch: &Path, plugin: &Path, dry: bool) -> (Vec<String>, Option<String>) {
    let unpatched = match dsh_unpatch(patch, dry) {
        Ok(said) => said,
        Err(problem) => return (Vec::new(), Some(problem)),
    };
    let unplugged = match read_for_status(plugin) {
        Err(problem) => return (vec![unpatched], Some(problem)),
        Ok(None) => format!("{} has none of Cursio's plugin: no file", shown(plugin)),
        Ok(Some(text)) if !plugins::dsh::plugin_is_ours(&text) => {
            format!("{} is somebody else's file, not Cursio's; it is left as it is", shown(plugin))
        }
        Ok(Some(_)) if dry => format!("would remove {} (nothing was removed)", shown(plugin)),
        Ok(Some(_)) => match std::fs::remove_file(plugin) {
            Ok(()) => format!("took Cursio's plugin out of {}: the file is gone", shown(plugin)),
            Err(error) => return (vec![unpatched], Some(format!("cannot remove {}: {error}", plugin.display()))),
        },
    };
    (vec![unpatched, unplugged], None)
}

/// Takes Cursio's block out of the patch file. A file that has nothing else in it was Cursio's to make, and is removed
/// (as it was, it is kept beside); a link is not removed, but left a list of nothing, which dsh starts with and an
/// empty file it does not.
fn dsh_unpatch(patch: &Path, dry: bool) -> Result<String, String> {
    let is_link = std::fs::symlink_metadata(patch).is_ok_and(|metadata| metadata.file_type().is_symlink());
    let before = read_for_status(patch)?;
    let after = plugins::dsh::remove(before.as_deref()).map_err(|problem| format!("{} {problem}", patch.display()))?;
    if !is_link && after.as_deref().is_some_and(|after| after.trim().is_empty()) {
        if dry {
            return Ok(format!(
                "would take Cursio's plugin out of {}: nothing else is in it, so the file would go (nothing was removed)",
                shown(patch)
            ));
        }
        let backup = backup_path(patch);
        std::fs::copy(patch, &backup)
            .and_then(|_| std::fs::remove_file(patch))
            .map_err(|error| format!("cannot remove {}: {error}", patch.display()))?;
        return Ok(format!(
            "took Cursio's plugin out of {}: nothing else was in it, so the file is gone (as it was, it is kept in {})",
            shown(patch),
            shown(&backup)
        ));
    }
    let done = change(patch, dry, |text| {
        plugins::dsh::remove(text).map(|after| after.map(|after| if after.trim().is_empty() { "[]\n".to_string() } else { after }))
    })?;
    Ok(done.says(patch, "took Cursio's plugin out of", "has none of Cursio's plugin"))
}

// ---- what dsh keeps ----------------------------------------------------------------------------------

/// A string as one safe path segment, the way dsh writes one: letters, digits and `.`, `_`, `-` as they are, and every
/// other UTF-16 unit (the `~` too) as `~` and four capital hex digits. A segment that is `.` or `..` is written out.
pub(crate) fn dsh_segment(raw: &str) -> String {
    match raw {
        "." => return "~002E".to_string(),
        ".." => return "~002E~002E".to_string(),
        _ => {}
    }
    raw.encode_utf16()
        .map(|unit| match u8::try_from(unit) {
            Ok(byte) if byte != b'~' && (byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-')) => {
                char::from(byte).to_string()
            }
            _ => format!("~{unit:04X}"),
        })
        .collect()
}

/// The name of the folder dsh keeps a project's sessions in: the path with each run of `/`, `\` and `:` as one `-`, the
/// other characters as a segment has them, no `-` at the start, at most 251 characters, between two `--`.
pub(crate) fn dsh_project_key(cwd: &str) -> String {
    let mut readable = String::new();
    let mut separator = false;
    for unit in cwd.encode_utf16() {
        match u8::try_from(unit) {
            Ok(b'/' | b'\\' | b':') => {
                if !separator {
                    readable.push('-');
                }
                separator = true;
            }
            Ok(byte) if byte != b'~' && (byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-')) => {
                readable.push(char::from(byte));
                separator = false;
            }
            _ => {
                readable.push_str(&format!("~{unit:04X}"));
                separator = false;
            }
        }
    }
    let readable = readable.trim_start_matches('-');
    format!("--{}--", if readable.is_empty() { "root" } else { &readable[..readable.len().min(251)] })
}

/// Where dsh keeps its sessions: `sessions` in its home (`DSH_HOME`, or `~/.dsh`).
pub(crate) fn dsh_sessions() -> PathBuf {
    crate::plugins::dsh::folder().join("sessions")
}

/// The newest time of a file, or of a folder and of what is directly in it, in seconds since 1970. dsh appends to the log
/// that is in a session's folder, which does not change the time of the folder itself.
fn newest_time(path: &Path) -> Option<u64> {
    use std::time::UNIX_EPOCH;
    let secs = |metadata: &std::fs::Metadata| {
        metadata.modified().ok()?.duration_since(UNIX_EPOCH).ok().map(|since| since.as_secs())
    };
    let metadata = std::fs::metadata(path).ok()?;
    let mut newest = secs(&metadata)?;
    if metadata.is_dir() {
        for entry in std::fs::read_dir(path).ok()?.flatten().take(64) {
            newest = newest.max(entry.metadata().ok().as_ref().and_then(secs).unwrap_or(0));
        }
    }
    Some(newest)
}

/// When a session of dsh was last written to, as far as its folder says (`<sessions>/<project>/<id>`, or `session-<id>`;
/// the file system's time, and nothing of what is in the session is read), in seconds since 1970. dsh gives no time for a
/// session when it is asked to list them, and a row without a time cannot be put in its place or told from the next.
pub(crate) fn dsh_time(sessions: &Path, cwd: &str, id: &str) -> Option<u64> {
    if id.is_empty() {
        return None;
    }
    let project = sessions.join(if cwd.is_empty() { "_no-cwd".to_string() } else { dsh_project_key(cwd) });
    [id.to_string(), format!("session-{id}")]
        .iter()
        .filter_map(|name| newest_time(&project.join(dsh_segment(name))))
        .max()
}

/// A time as ISO 8601 in UTC (`2025-10-29T14:22:15Z`), the way `session/list` says one, which `acp::seconds_of` reads.
pub(crate) fn iso_of(secs: u64) -> String {
    let (days, rest) = (i64::try_from(secs / 86_400).unwrap_or(0), secs % 86_400);
    // The day of the calendar that is that many days after 1970-01-01, the Gregorian one: the inverse of what
    // `acp::seconds_of` counts days by, with the year starting in March.
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let march_based = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * march_based + 2) / 5 + 1;
    let month = if march_based < 10 { march_based + 3 } else { march_based - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", rest / 3600, rest % 3600 / 60, rest % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hooks::{hook_command, with_session};
    use serde_json::json;

    fn state(state: AgentState, message: Option<&str>) -> Verdict {
        Verdict::state(state, message.map(str::to_string))
    }

    fn working_at(activity: &str) -> Verdict {
        Verdict::Say(Told { state: Some(AgentState::Working), activity: Some(activity.into()), ..Told::default() })
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-dsh-install-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn dsh_works_asks_is_done_or_failed_in_the_words_of_the_others() {
        let said = |report: Value| dsh(&report);
        assert_eq!(said(json!({"event": "running", "session_id": "s1"})), state(AgentState::Working, None));
        assert_eq!(said(json!({"event": "resumed"})), state(AgentState::Working, None));
        // What it was asked starts a turn, as it does for the others.
        assert_eq!(
            said(json!({"event": "prompt", "prompt": "fix the build"})),
            Verdict::Say(Told { state: Some(AgentState::Working), task: Some("fix the build".into()), ..Told::default() })
        );
        assert_eq!(said(json!({"event": "prompt", "prompt": "  "})), state(AgentState::Working, None));
        // It stops for the user: for a permission, in its own words when it has them, and for a question.
        assert_eq!(
            said(json!({"event": "waiting", "kind": "approval", "tool_name": "bash", "message": "run cargo publish"})),
            state(AgentState::Waiting, Some("run cargo publish"))
        );
        assert_eq!(
            said(json!({"event": "waiting", "kind": "approval", "tool_name": "bash"})),
            state(AgentState::Waiting, Some("Wants to use bash"))
        );
        assert_eq!(said(json!({"event": "waiting", "kind": "approval"})), state(AgentState::Waiting, None));
        assert_eq!(
            said(json!({"event": "waiting", "kind": "question", "message": "Which branch?"})),
            state(AgentState::Waiting, Some("Which branch?"))
        );
        assert_eq!(said(json!({"event": "waiting", "kind": "question"})), state(AgentState::Waiting, Some("Has a question")));
        // The turn is over: with what it answered, or with what went wrong.
        assert_eq!(said(json!({"event": "done", "message": "Fixed it."})), state(AgentState::Done, Some("Fixed it.")));
        assert_eq!(said(json!({"event": "done"})), state(AgentState::Done, None));
        assert_eq!(said(json!({"event": "error", "message": "rate limited"})), state(AgentState::Error, Some("rate limited")));
        assert_eq!(said(json!({"event": "error"})), state(AgentState::Error, None));
    }

    #[test]
    fn dsh_steps_are_said_as_the_others_say_them() {
        let said = |tool: &str, input: Value| dsh(&json!({"event": "tool", "tool_name": tool, "tool_input": input}));
        assert_eq!(said("bash", json!({"command": "cargo test --release"})), working_at("Ran cargo test --release"));
        assert_eq!(said("pwsh", json!({"command": "dir"})), working_at("Ran dir"));
        assert_eq!(said("read", json!({"path": "/w/src/main.rs"})), working_at("Read main.rs"));
        assert_eq!(said("write", json!({"file_path": "/w/notes.md"})), working_at("Wrote notes.md"));
        assert_eq!(said("edit", json!({"path": "/w/src/lib.rs"})), working_at("Edited lib.rs"));
        assert_eq!(said("grep", json!({"pattern": "TODO"})), working_at("Searched for TODO"));
        assert_eq!(said("glob", json!({"pattern": "**/*.rs"})), working_at("Searched for **/*.rs"));
        assert_eq!(said("web_fetch", json!({"url": "https://example.com/a/b"})), working_at("Fetched example.com"));
        assert_eq!(said("web_search", json!({})), working_at("Searched the web"));
        assert_eq!(said("todo_write", json!({})), working_at("Updated the plan"));
        // One tool for looking at, making and changing a file: what it does is the `command`.
        assert_eq!(said("str_replace_editor", json!({"command": "view", "path": "/w/a.py"})), working_at("Read a.py"));
        assert_eq!(said("str_replace_editor", json!({"command": "create", "path": "/w/a.py"})), working_at("Wrote a.py"));
        assert_eq!(said("str_replace_editor", json!({"command": "str_replace", "path": "/w/a.py"})), working_at("Edited a.py"));
        assert_eq!(said("skill", json!({})), working_at("Used skill"));
        // No tool named is no step to say, but still at work.
        assert_eq!(dsh(&json!({"event": "tool"})), state(AgentState::Working, None));
    }

    #[test]
    fn dsh_clears_the_pane_when_a_session_begins_and_says_nothing_of_what_it_does_not_know() {
        let said = |report: Value| dsh(&report);
        for source in ["startup", "resume", "clear"] {
            assert_eq!(said(json!({"event": "session-start", "source": source})), Verdict::Clear, "{source}");
        }
        assert_eq!(said(json!({"event": "session-start"})), Verdict::Clear);
        assert_eq!(said(json!({"event": "session-start", "source": "compact"})), Verdict::Nothing);
        for odd in [json!({}), json!({"event": "mystery"}), json!({"event": 3}), json!("running"), json!(null)] {
            assert_eq!(said(odd.clone()), Verdict::Nothing, "{odd}");
        }
    }

    #[test]
    fn dsh_says_which_session_it_is_in_and_its_own_command_is_known() {
        // The session is added to what it says, the way it is for every agent.
        let report = json!({"event": "running", "session_id": "1f2e3d4c-aaaa-bbbb-cccc-0123456789ab", "cwd": "/w"});
        let Verdict::Say(told) = with_session(dsh(&report), &report) else { panic!("said something") };
        assert_eq!(told.session.as_deref(), Some("1f2e3d4c-aaaa-bbbb-cccc-0123456789ab"));
        // What is not a plain id is not taken.
        let odd = json!({"event": "running", "session_id": "a b; rm -rf /"});
        let Verdict::Say(told) = with_session(dsh(&odd), &odd) else { panic!("said something") };
        assert_eq!(told.session, None);
        // `cursio hook dsh` is a hook that is there (it is not "no hook for dsh"). What is told is not said to a pane here:
        // a report that is nothing is all that is tried.
        assert_eq!(hook_command(&["dsh".to_string(), "{\"event\":\"mystery\"}".to_string()]), 0);
        assert_eq!(hook_command(&["nonesuch".to_string()]), 2);
    }

    const DSH_THEIRS: &str = "# my patches\n- insert:\n    - id: mine\n      name: ./mine.mjs\n\n# and this\n- remove: [other]\n";

    #[test]
    fn dsh_gets_a_plugin_and_a_block_in_its_patch_file_and_loses_both_again() {
        let dir = folder("dsh-cycle");
        let (patch, plugin) = (dir.join("cordis.patch.yml"), dir.join("cursio-status.mjs"));
        std::fs::write(&patch, DSH_THEIRS).unwrap();
        let (lines, problem) = dsh_command_in(&dir, "status", false);
        assert!(problem.is_none() && lines[0].starts_with("no plugin in "), "{lines:?}");
        assert_eq!(dsh_hooked_in(&dir).0, Hooked::No);

        // A dry run says what would be done to each of the two, and does nothing.
        let (lines, problem) = dsh_command_in(&dir, "install", true);
        assert!(problem.is_none(), "{problem:?}");
        assert!(lines[0].starts_with("would change ") && lines[0].contains("cursio-status.mjs"), "{lines:?}");
        assert!(lines[1].starts_with("would change ") && lines[1].contains("cordis.patch.yml: 7 lines become 13"), "{lines:?}");
        assert_eq!(lines.len(), 2, "nothing to count from next start: nothing was written");
        assert_eq!(read(&patch), DSH_THEIRS);
        assert!(!plugin.exists());

        // It goes in: the plugin whole, and the patch file as it was with a block after it; his file is kept beside.
        let (lines, problem) = dsh_command_in(&dir, "install", false);
        assert!(problem.is_none(), "{problem:?}");
        assert!(lines[0].starts_with("put Cursio's plugin in ") && lines[0].ends_with("(a new file)"), "{lines:?}");
        assert!(lines[1].starts_with("added Cursio's plugin to ") && lines[1].contains("it is kept in"), "{lines:?}");
        assert!(lines[2].contains("next start"), "{lines:?}");
        assert_eq!(read(&plugin), plugins::dsh::PLUGIN);
        let patched = read(&patch);
        assert!(patched.starts_with(DSH_THEIRS), "what he wrote is kept to the byte: {patched}");
        assert!(patched.contains("- id: cursio-status") && patched.contains("name: ./cursio-status.mjs"), "{patched}");
        assert_eq!(read(&backup_path(&patch)), DSH_THEIRS);
        assert_eq!(dsh_hooked_in(&dir).0, Hooked::Yes);
        assert!(dsh_command_in(&dir, "status", false).0[0].starts_with("installed in "));

        // Again: nothing is changed.
        let (lines, _) = dsh_command_in(&dir, "install", false);
        assert!(lines[0].ends_with("has Cursio's plugin already") && lines[1].ends_with("already names Cursio's plugin"), "{lines:?}");
        assert_eq!(lines.len(), 2);
        assert_eq!(read(&patch), patched);

        // A dry uninstall leaves both; the real one gives him his file back as it was.
        let (lines, _) = dsh_command_in(&dir, "uninstall", true);
        assert!(lines[0].starts_with("would change ") && lines[1].starts_with("would remove "), "{lines:?}");
        assert!(plugin.exists() && read(&patch) == patched);
        let (lines, problem) = dsh_command_in(&dir, "uninstall", false);
        assert!(problem.is_none(), "{problem:?}");
        assert!(lines[0].starts_with("took Cursio's plugin out of ") && lines[1].contains("the file is gone"), "{lines:?}");
        assert_eq!(read(&patch), DSH_THEIRS, "the file is as he had it");
        assert!(!plugin.exists());
        let (lines, _) = dsh_command_in(&dir, "uninstall", false);
        assert!(lines[0].ends_with("has none of Cursio's plugin") && lines[1].contains("no file"), "{lines:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dsh_with_no_patch_file_is_given_one_and_it_goes_again_when_nothing_else_is_in_it() {
        let dir = folder("dsh-fresh");
        let patch = dir.join("cordis.patch.yml");
        let (lines, problem) = dsh_command_in(&dir, "install", false);
        assert!(problem.is_none(), "{problem:?}");
        assert!(lines[1].starts_with("added Cursio's plugin to ") && lines[1].ends_with("(a new file)"), "{lines:?}");
        assert_eq!(read(&patch), plugins::dsh::block());
        // Taking it out leaves no file dsh could not start with (an empty one is not a list): the file is gone, and kept.
        let (lines, _) = dsh_command_in(&dir, "uninstall", false);
        assert!(lines[0].contains("nothing else was in it, so the file is gone"), "{lines:?}");
        assert!(!patch.exists());
        assert_eq!(read(&backup_path(&patch)), plugins::dsh::block());
        // A dry one says so too.
        dsh_command_in(&dir, "install", false);
        let (lines, _) = dsh_command_in(&dir, "uninstall", true);
        assert!(lines[0].contains("so the file would go"), "{lines:?}");
        assert!(patch.exists());
        // A link is not removed: it is left a list of nothing.
        std::fs::remove_file(&patch).unwrap();
        let real = dir.join("dotfiles/dsh.yml");
        std::fs::create_dir_all(real.parent().unwrap()).unwrap();
        std::fs::write(&real, plugins::dsh::block()).unwrap();
        std::os::unix::fs::symlink(&real, &patch).unwrap();
        let (_, problem) = dsh_command_in(&dir, "uninstall", false);
        assert!(problem.is_none(), "{problem:?}");
        assert!(std::fs::symlink_metadata(&patch).unwrap().file_type().is_symlink());
        assert_eq!(read(&real), "[]\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dsh_leaves_a_patch_file_it_cannot_add_to_and_a_plugin_that_is_not_cursios_alone() {
        let dir = folder("dsh-odd");
        let (patch, plugin) = (dir.join("cordis.patch.yml"), dir.join("cursio-status.mjs"));
        // Not a list: nothing is written, not even the plugin, and what to do is said.
        std::fs::write(&patch, "insert: []\n").unwrap();
        let (lines, problem) = dsh_command_in(&dir, "install", false);
        assert!(lines.is_empty() && problem.as_deref().is_some_and(|problem| problem.contains("cordis.patch.yml") && problem.contains("cursio hooks dsh")), "{problem:?}");
        assert!(!plugin.exists());
        assert_eq!(read(&patch), "insert: []\n");
        assert!(matches!(dsh_hooked_in(&dir).0, Hooked::No), "no block, no plugin: not yet");
        // Somebody else's plugin of that name: neither file is touched.
        std::fs::write(&patch, DSH_THEIRS).unwrap();
        std::fs::write(&plugin, "export const name = 'mine'\n").unwrap();
        let (lines, problem) = dsh_command_in(&dir, "install", false);
        assert!(lines.is_empty() && problem.is_some_and(|problem| problem.contains("somebody else's")));
        assert_eq!(read(&patch), DSH_THEIRS);
        assert!(matches!(dsh_hooked_in(&dir).0, Hooked::Unreadable(why) if why.contains("somebody else's")));
        assert!(dsh_command_in(&dir, "status", false).1.is_some());
        // Uninstalling leaves it where it is, and says so, though the block (there is none here) goes.
        let (lines, problem) = dsh_command_in(&dir, "uninstall", false);
        assert!(problem.is_none() && lines[1].contains("somebody else's file"), "{lines:?}");
        assert_eq!(read(&plugin), "export const name = 'mine'\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dsh_that_is_half_set_up_is_said_and_finished() {
        let dir = folder("dsh-half");
        let (patch, plugin) = (dir.join("cordis.patch.yml"), dir.join("cursio-status.mjs"));
        // The block with no plugin (somebody removed the file): dsh would not start, which is what to fix.
        std::fs::write(&patch, plugins::dsh::add(Some(DSH_THEIRS)).unwrap().unwrap()).unwrap();
        assert_eq!(dsh_hooked_in(&dir).0, Hooked::Partly(1, 2));
        assert!(dsh_command_in(&dir, "status", false).0[0].starts_with("only half of it is there"));
        let (lines, problem) = dsh_command_in(&dir, "install", false);
        assert!(problem.is_none() && lines[0].starts_with("put Cursio's plugin in ") && lines[1].ends_with("already names Cursio's plugin"), "{lines:?}");
        assert_eq!(dsh_hooked_in(&dir).0, Hooked::Yes);
        // An older Cursio's plugin is brought up to date.
        std::fs::write(&plugin, "// cursio-extension: dsh 0\nold\n").unwrap();
        assert_eq!(dsh_hooked_in(&dir).0, Hooked::Old);
        let (lines, _) = dsh_command_in(&dir, "install", false);
        assert!(lines[0].starts_with("put Cursio's plugin in "), "{lines:?}");
        assert_eq!(read(&plugin), plugins::dsh::PLUGIN);
        // The plugin with no block.
        std::fs::write(&patch, DSH_THEIRS).unwrap();
        assert_eq!(dsh_hooked_in(&dir).0, Hooked::Partly(1, 2));
        // No home at all is not given one by looking.
        let nowhere = dir.join("none");
        assert_eq!(dsh_hooked_in(&nowhere).0, Hooked::NotHere);
        assert!(!nowhere.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dsh_quirks_returns_none_when_no_local_history_exists() {
        let dir = folder("dsh-no-hist");
        assert!(QUIRKS.local_history("nonexistent-session-id", &dir).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
