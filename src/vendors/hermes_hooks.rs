//! Hermes Agent's hooks: what Cursio writes into its settings, what it allows, what a report of it comes to, and how a report finds its pane.
//!
//! What was SEEN (2026-11-21, a real Hermes 0.23.2 in a private home, `agents_here/hermes/FACTS_2.md` points 8 and 9): the hooks of `config.yaml` run
//! inside a background gateway that every screen and every protocol run of one home share, never in the screen's own process, so they get none of the
//! `CURSIO_*` variables a pane gave `hermes`, and what they are told is a SESSION (`session_id`, the full `local-<64 hex>`). The one link to a pane is the
//! banner of the screen, `Session: ` and the first eight hex characters of that id, in the pane's own text. So a report here finds its pane by the screen
//! (`hooks::tell_by_screen`), never by the environment, and a report that no screen claims says nothing (a Thread tells Cursio everything over its protocol).
//!
//! THE COMMAND (decided here, 2026-11-22). Hermes splits `command` into words (`shlex`) and runs them with no shell, so the `"$CURSIO_BIN" hook ...` line that
//! the other agents run cannot be used. What is written is `'<this Cursio's program>' hook hermes`: the ABSOLUTE path of the program that installed it
//! (`install::stable_program`: the `cursio` of an app, or the link `current` of a Computer that was updated), in single quotes when a character needs them.
//! A launcher file of Cursio's own was the other form; it would have to name the program too, so it moves exactly where the path does and adds a file.
//! WHEN THE PATH MOVES (the app is dragged elsewhere, a build that was a trial is deleted): the hook finds no program, Hermes counts it as a hook that failed and
//! goes on (it fails open), and Cursio hears nothing of that screen. `status` says so (`Hooked::Old`: the block is not what this Cursio would write), and
//! installing again brings the block, and the allowlist's pairs, up to the new path in place; uninstalling takes out every form that was ever written
//! (`is_ours_command` knows a Cursio program by its NAME, not by where it is).
//!
//! THE CONSENT. Hermes runs a hook only when the pair (event, command) is in `<home>/shell-hooks-allowlist.json`, or when an opt-in approves every hook
//! (`hooks_auto_accept`, `--accept-hooks`, `HERMES_ACCEPT_HOOKS`). Cursio NEVER turns one of those on: it adds its own pairs to the file, with the person's
//! install of Cursio as the person's say, and on uninstall takes out the entries whose command is Cursio's and nothing else.

use super::VendorHooks;
use super::yaml_block::{self, Block};
use crate::hooks::{ScreenMark, Told, Verdict, other_step, session_of, text};
use crate::install::{Done, Hooked, change_keeping_first, parse_json, read_for_status, shown};
use crate::wire::AgentState;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

/// Hermes's own settings, and the list of what a person allowed shell hooks to run, in its folder.
pub(crate) const CONFIG_FILE: &str = "config.yaml";
pub(crate) const ALLOWLIST_FILE: &str = "shell-hooks-allowlist.json";

/// The top-level `hooks:` of the settings, as Cursio's block.
pub(crate) const BLOCK: Block = Block::new("hooks", "hooks");

/// What the opening line of the block says takes it out.
const UNINSTALL: &str = "cursio hooks uninstall hermes";

/// The events that Cursio sets up, out of the ones that a real run showed (SEEN, 2026-11-21: `on_session_open`, `on_session_start`, `pre_llm_call`, `pre_tool_call`,
/// `post_tool_call`, `post_llm_call`, `on_session_end`, and on a screen's end `on_session_finalize`):
/// - `pre_llm_call` begins a turn (Working, with what was asked), `post_llm_call` ends it (Done, with the answer), `pre_tool_call` is a step (Working, with the tool);
/// - `on_session_end` fires after EVERY turn (its docs, and the run: it came right after the reply), and says whether the turn completed, failed or was interrupted;
/// - NOT set up: `post_tool_call` (maps to the same Working as `pre_tool_call`, earlier is better, and each event is one more program started on every tool), the
///   two that open a session (`on_session_open` fires BEFORE the banner is drawn, so a hook then cannot find its pane, and `pre_llm_call` carries what they would),
///   and `on_session_finalize` (a screen that closes is seen by its program ending).
/// - NOT seen: `subagent_stop` and `post_compaction` (they map to nothing), and the events about approvals, so a question on the screen is read off the screen.
pub const HERMES_EVENTS: [&str; 4] = ["pre_llm_call", "pre_tool_call", "post_llm_call", "on_session_end"];

/// How long Hermes lets one of Cursio's hooks run (its docs: seconds, 60 by default and 300 at the most). A hook of ours answers in milliseconds; a server that hangs
/// must not hold the agent's turn for a minute.
const TIMEOUT_SECONDS: u32 = 5;

/// Hermes's folder on this computer: `HERMES_HOME` when it is set, else `.hermes` in the home (SEEN: the hook's own environment named `HERMES_HOME`).
pub fn hermes_folder() -> PathBuf {
    crate::install::agent_folder("HERMES_HOME", ".hermes")
}

// ---- the command ---------------------------------------------------------------------------------

/// The program that a hook runs, as this Cursio is: the same for every verb. A test is never given the program it runs as (it would be run as a hook, with the names of
/// tests for its arguments).
fn program_here() -> Result<String, String> {
    #[cfg(test)]
    {
        Ok("/nonexistent/Cursio.app/Contents/MacOS/cursio".to_string())
    }
    #[cfg(not(test))]
    {
        let exe = std::env::current_exe().map_err(|error| format!("cannot tell where Cursio is: {}", crate::io_words::why(&error)))?;
        Ok(crate::install::stable_program(&exe).display().to_string())
    }
}

/// A word of a command as `shlex` reads it back as the same word: bare when it has nothing but safe characters, else in single quotes with each quote closed, escaped and opened again.
fn quoted_word(word: &str) -> String {
    let plain = !word.is_empty() && word.chars().all(|ch| ch.is_ascii_alphanumeric() || "/._-+@%:=,".contains(ch));
    if plain { word.to_string() } else { format!("'{}'", word.replace('\'', r"'\''")) }
}

/// What Hermes is set to run: the program of this Cursio and the two words that make it a hook.
pub(crate) fn command_for(program: &str) -> String {
    format!("{} hook hermes", quoted_word(program))
}

/// The words of a command as `shlex.split` (POSIX) makes them: spaces split, single quotes keep what is in them, double quotes too with a backslash that escapes `"` and
/// `\`, and a backslash outside quotes escapes the next character. None when a quote is never closed.
pub(crate) fn command_words(command: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut started = false;
    let mut chars = command.chars();
    while let Some(ch) = chars.next() {
        match ch {
            ' ' | '\t' | '\n' | '\r' => {
                if started {
                    words.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            '\'' => {
                started = true;
                loop {
                    match chars.next()? {
                        '\'' => break,
                        inside => word.push(inside),
                    }
                }
            }
            '"' => {
                started = true;
                loop {
                    match chars.next()? {
                        '"' => break,
                        '\\' => match chars.next()? {
                            escaped @ ('"' | '\\') => word.push(escaped),
                            other => {
                                word.push('\\');
                                word.push(other);
                            }
                        },
                        inside => word.push(inside),
                    }
                }
            }
            '\\' => {
                started = true;
                word.push(chars.next()?);
            }
            other => {
                started = true;
                word.push(other);
            }
        }
    }
    if started {
        words.push(word);
    }
    Some(words)
}

/// Whether `command` is a hook of Cursio's for Hermes, whatever program of Cursio's it names: three words, a program that is Cursio's by its name (`cursio`, the file
/// of a build, the link `current` of an update) and then `hook hermes`. A hook that Hermes was given by hand with some other program is not.
pub(crate) fn is_ours_command(command: &str) -> bool {
    match command_words(command).as_deref() {
        Some([program, hook, agent]) => hook == "hook" && agent == "hermes" && is_cursio_program(program),
        _ => false,
    }
}

fn is_cursio_program(program: &str) -> bool {
    let name = crate::os_paths::name_of(program);
    crate::remote_update::is_cursio_program(name) || crate::remote_update::is_cursio_path(program)
}

// ---- the block of config.yaml --------------------------------------------------------------------

/// The lines of the `hooks:` key for `command`: each event with one hook, which answers within `TIMEOUT_SECONDS`. No `matcher` is written (its docs: an omitted matcher matches
/// every tool, and only the tool events have one).
pub(crate) fn body_for(command: &str) -> Vec<String> {
    let mut lines = vec!["hooks:".to_string()];
    for event in HERMES_EVENTS {
        lines.push(format!("  {event}:"));
        lines.push(format!("    - command: {}", yaml_block::quoted(command)));
        lines.push(format!("      timeout: {TIMEOUT_SECONDS}"));
    }
    lines
}

/// The settings with Cursio's `hooks:` block for `command` in them; none when it is there as it should be. An error in words when the person has a `hooks:` of their own.
pub(crate) fn config_add(text: Option<&str>, command: &str) -> Result<Option<String>, String> {
    yaml_block::put(text, &BLOCK, &body_for(command), UNINSTALL)
}

/// The settings without Cursio's block; none when it was not there.
pub(crate) fn config_remove(text: Option<&str>) -> Result<Option<String>, String> {
    yaml_block::take(text, &BLOCK)
}

// ---- the allowlist -------------------------------------------------------------------------------

/// What Hermes writes for a pair that was allowed (`_record_approval`): its keys in sorted order, as it saves the file (`sort_keys`). The time the script was changed
/// (`script_mtime_at_approval`) is `null`: it is the modification time of the program in the command, which Cursio's updates change, and Hermes only keeps it to be told of drift.
fn approval(event: &str, command: &str, now: &str) -> Value {
    let mut entry = Map::new();
    entry.insert("approved_at".into(), Value::String(now.to_string()));
    entry.insert("command".into(), Value::String(command.to_string()));
    entry.insert("event".into(), Value::String(event.to_string()));
    entry.insert("script_mtime_at_approval".into(), Value::Null);
    Value::Object(entry)
}

fn is_pair(entry: &Value, event: &str, command: &str) -> bool {
    entry.get("event").and_then(Value::as_str) == Some(event) && entry.get("command").and_then(Value::as_str) == Some(command)
}

/// An entry whose command is a hook of Cursio's for Hermes, of whatever program.
fn is_ours_entry(entry: &Value) -> bool {
    entry.get("command").and_then(Value::as_str).is_some_and(is_ours_command)
}

/// The text of the allowlist as Hermes writes it (JSON, two spaces, sorted keys of what it wrote): the file's own last character decides whether a line end closes it.
fn allowlist_text(data: Map<String, Value>, before: Option<&str>) -> String {
    let mut text = serde_json::to_string_pretty(&Value::Object(data)).unwrap_or_default();
    if before.is_none_or(|before| before.is_empty() || before.ends_with('\n')) {
        text.push('\n');
    }
    text
}

/// The allowlist with Cursio's pairs for `command` in it, and what was Cursio's for another command (a program that has moved) taken out in the same change, so that no pair that
/// can never run is left to be taken for consent. Anyone's other entry stays where it is. None when every pair is there already.
pub(crate) fn allowlist_add(text: Option<&str>, command: &str, now: &str) -> Result<Option<String>, String> {
    let mut data = parse_json(text)?;
    let approvals = data
        .entry("approvals")
        .or_insert_with(|| Value::Array(Vec::new()))
        .as_array_mut()
        .ok_or("has an `approvals` that is not a list")?;
    let held = approvals.len();
    approvals.retain(|entry| !is_ours_entry(entry) || entry.get("command").and_then(Value::as_str) == Some(command));
    let mut changed = approvals.len() != held;
    for event in HERMES_EVENTS {
        if !approvals.iter().any(|entry| is_pair(entry, event, command)) {
            approvals.push(approval(event, command, now));
            changed = true;
        }
    }
    Ok(changed.then(|| allowlist_text(data, text)))
}

/// The allowlist without any entry of Cursio's; none when it had none. What is not Cursio's is not touched: the entries stay as they were, in their order, with their keys in
/// theirs.
pub(crate) fn allowlist_remove(text: Option<&str>) -> Result<Option<String>, String> {
    let mut data = parse_json(text)?;
    let Some(approvals) = data.get_mut("approvals") else { return Ok(None) };
    let approvals = approvals.as_array_mut().ok_or("has an `approvals` that is not a list")?;
    let held = approvals.len();
    approvals.retain(|entry| !is_ours_entry(entry));
    Ok((approvals.len() != held).then(|| allowlist_text(data, text)))
}

/// How many of Cursio's pairs for `command` the allowlist has.
pub(crate) fn allowlist_has(text: Option<&str>, command: &str) -> Result<usize, String> {
    let data = parse_json(text)?;
    let Some(approvals) = data.get("approvals") else { return Ok(0) };
    let approvals = approvals.as_array().ok_or("has an `approvals` that is not a list")?;
    Ok(HERMES_EVENTS.iter().filter(|event| approvals.iter().any(|entry| is_pair(entry, event, command))).count())
}

/// The time now as Hermes writes it in its allowlist (UTC, `Z`).
fn utc_now() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64);
    iso_utc(secs)
}

pub(crate) fn iso_utc(secs: i64) -> String {
    let (year, month, day) = crate::zone::civil_from_days(secs.div_euclid(86_400));
    let rest = secs.rem_euclid(86_400);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", rest / 3600, rest % 3600 / 60, rest % 60)
}

/// Runs `work` while Cursio holds the lock that Hermes holds when it changes the allowlist itself (a `flock` on `<file>.lock` beside it, when that file is there), so that an approval that
/// Hermes saves at the moment Cursio saves its own is not lost by either. A lock that is not got in three seconds, or a place that has none, is gone on without, as `install::hold` does.
fn with_hermes_lock<T>(allowlist: &Path, dry: bool, work: impl FnOnce() -> T) -> T {
    use crate::os_socket::{Lock, try_lock, unlock};
    let held = (!dry && cfg!(unix))
        .then(|| {
            let mut name = allowlist.file_name().unwrap_or_default().to_os_string();
            name.push(".lock");
            // Only a lock file that is there: Hermes makes it when it first allows something, and a file that Cursio made in its folder for the lock would be left behind by an uninstall.
            let file = std::fs::OpenOptions::new().append(true).open(allowlist.with_file_name(name)).ok()?;
            let started = std::time::Instant::now();
            loop {
                match try_lock(&file) {
                    Lock::Taken => return Some(file),
                    Lock::Unknown => return None,
                    Lock::Busy => {}
                }
                if started.elapsed() >= std::time::Duration::from_secs(3) {
                    return None;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        })
        .flatten();
    let done = work();
    if let Some(file) = &held {
        unlock(file);
    }
    done
}

// ---- install, uninstall, status ------------------------------------------------------------------

const ADDED_HOOKS: (&str, &str) = (crate::install::ADDED, crate::install::HAS);
const ADDED_CONSENT: (&str, &str) = ("allowed Cursio's hooks in", "already allows Cursio's hooks");
const TOOK_CONSENT: (&str, &str) = ("took Cursio's hooks out of", "has none of Cursio's hooks");

/// What a person is told of Hermes's hooks where Cursio does not set them up: the refusal of every verb says it, and so does what a page, the head of a pane and the first run's list say of Hermes
/// in place of an offer.
const NOT_OFFERED_WORDS: &str = "Hermes was never run on Windows to see how it reads its hooks, so Cursio writes nothing there";

/// Whether Cursio offers to set Hermes's hooks up on a system (`windows`: it is a Windows). This ONE answer is read by the offer (`standing_on`, which the head of a pane, a page and the first
/// run's list stand on) and by the refusal (`command_at_on`), so that Cursio never shows a `Set up` that it then refuses.
pub(crate) fn offered_on(windows: bool) -> bool {
    !windows
}

/// The words that say why Hermes's hooks are not set up on a system, or none where they are offered.
pub(crate) fn refusal_on(windows: bool) -> Option<&'static str> {
    (!offered_on(windows)).then_some(NOT_OFFERED_WORDS)
}

/// What `install`, `uninstall` and `status` come to in Hermes's folder: the lines to say and what went wrong. Hermes makes `config.yaml` itself when it first runs, so a folder
/// that has none is told to be started once (Cursio does not make a file that Hermes then reads as its whole settings).
pub(crate) fn command_at(folder: &Path, verb: &str, dry: bool) -> (Vec<String>, Option<String>) {
    command_at_on(cfg!(windows), folder, verb, dry)
}

/// `command_at` on the system that is given: where the hooks are not offered, every verb says why and writes nothing.
pub(crate) fn command_at_on(windows: bool, folder: &Path, verb: &str, dry: bool) -> (Vec<String>, Option<String>) {
    if let Some(why) = refusal_on(windows) {
        return (Vec::new(), Some(why.to_string()));
    }
    let (config, allowlist) = (folder.join(CONFIG_FILE), folder.join(ALLOWLIST_FILE));
    match verb {
        "status" => status_lines(&config, &allowlist),
        "install" => install(&config, &allowlist, dry),
        _ => uninstall(&config, &allowlist, dry),
    }
}

/// The copy that stays beside each of the two files is the file as the person had it before Cursio first changed it (`change_keeping_first`), through the uninstall and the install after it:
/// a copy made again at each change was the file with Cursio's own block in it by the second.
fn install(config: &Path, allowlist: &Path, dry: bool) -> (Vec<String>, Option<String>) {
    let command = match program_here() {
        Ok(program) => command_for(&program),
        Err(problem) => return (Vec::new(), Some(problem)),
    };
    if !config.exists() {
        return (Vec::new(), Some(format!("{} is not there yet: Hermes makes it when it first runs, so start it once and set it up again", shown(config))));
    }
    // The settings are looked at first and nothing is written: a `hooks:` of the person's refuses the install before the allowlist has been touched.
    if let Err(problem) = change_keeping_first(config, true, |text| config_add(text, &command)) {
        return (Vec::new(), Some(problem));
    }
    let now = utc_now();
    let allowed = with_hermes_lock(allowlist, dry, || change_keeping_first(allowlist, dry, |text| allowlist_add(text, &command, &now)));
    let allowed = match allowed {
        Ok(allowed) => allowed,
        Err(problem) => return (Vec::new(), Some(problem)),
    };
    if matches!(&allowed, Done::Wrote(crate::install::Wrote::Changed { backup: None })) {
        // Hermes saves the file for the person alone; a file that Cursio makes is the same.
        let _ = crate::os_fs::set_mode(allowlist, 0o600);
    }
    let hooked = match change_keeping_first(config, dry, |text| config_add(text, &command)) {
        Ok(hooked) => hooked,
        Err(problem) => return (vec![allowed.says(allowlist, ADDED_CONSENT.0, ADDED_CONSENT.1)], Some(problem)),
    };
    (vec![allowed.says(allowlist, ADDED_CONSENT.0, ADDED_CONSENT.1), hooked.says(config, ADDED_HOOKS.0, ADDED_HOOKS.1)], None)
}

fn uninstall(config: &Path, allowlist: &Path, dry: bool) -> (Vec<String>, Option<String>) {
    // The hooks first, then the consent for them: a pair left without its hook does nothing, and a hook without its pair asks the person at the next start.
    let hooks = match change_keeping_first(config, dry, config_remove) {
        Ok(hooks) => hooks,
        Err(problem) => return (Vec::new(), Some(problem)),
    };
    let consent = with_hermes_lock(allowlist, dry, || change_keeping_first(allowlist, dry, allowlist_remove));
    match consent {
        Ok(consent) => (vec![hooks.says(config, crate::install::TOOK, crate::install::HAS_NONE), consent.says(allowlist, TOOK_CONSENT.0, TOOK_CONSENT.1)], None),
        Err(problem) => (vec![hooks.says(config, crate::install::TOOK, crate::install::HAS_NONE)], Some(problem)),
    }
}

/// How the folder stands: the settings and the allowlist read, nothing changed.
fn standing(folder: &Path) -> (Hooked, String) {
    standing_on(cfg!(windows), folder)
}

/// How the folder stands on the system that is given. Where the hooks are not offered, what comes back is the words that say why, in the one answer that no head, page or list offers a setup for
/// (`Hooked::Unreadable`), and that for a folder that is not there as well: Hermes may be here and keep its home elsewhere.
pub(crate) fn standing_on(windows: bool, folder: &Path) -> (Hooked, String) {
    let (config, allowlist) = (folder.join(CONFIG_FILE), folder.join(ALLOWLIST_FILE));
    let place = shown(&config);
    if let Some(why) = refusal_on(windows) {
        return (Hooked::Unreadable(why.to_string()), place);
    }
    if !folder.exists() {
        return (Hooked::NotHere, place);
    }
    let unreadable = |problem: String| (Hooked::Unreadable(problem), shown(&config));
    let text = match read_for_status(&config) {
        Ok(text) => text,
        Err(problem) => return unreadable(problem),
    };
    let seen = match yaml_block::seen(text.as_deref(), &BLOCK) {
        Ok(seen) => seen,
        Err(problem) => return unreadable(format!("{place} {problem}")),
    };
    let Some(body) = seen.body else {
        return (Hooked::No, place);
    };
    if let Some(line) = seen.own_line {
        return unreadable(format!("{place} has a `hooks:` of its own (line {line}) beside Cursio's block, and Hermes reads only one of the two; take one of them out"));
    }
    let command = match program_here() {
        Ok(program) => command_for(&program),
        Err(problem) => return unreadable(problem),
    };
    // What is there is not what this Cursio writes: another program (the app moved, a build that is gone), or events of another list.
    if body != body_for(&command) {
        return (Hooked::Old, place);
    }
    let allowed = match read_for_status(&allowlist).and_then(|text| allowlist_has(text.as_deref(), &command).map_err(|problem| format!("{} {problem}", allowlist.display()))) {
        Ok(allowed) => allowed,
        Err(problem) => return unreadable(problem),
    };
    match allowed {
        all if all == HERMES_EVENTS.len() => (Hooked::Yes, place),
        some => (Hooked::Untrusted(HERMES_EVENTS.len() - some), place),
    }
}

fn status_lines(config: &Path, allowlist: &Path) -> (Vec<String>, Option<String>) {
    let folder = config.parent().unwrap_or(Path::new(""));
    let line = match standing(folder) {
        (Hooked::Yes, _) => format!("installed in {}, and allowed in {}", shown(config), shown(allowlist)),
        (Hooked::No | Hooked::NotHere, _) => format!("no hooks in {}", shown(config)),
        (Hooked::Untrusted(count), _) => format!(
            "in {}, but Hermes skips {count} of them until they are allowed in {}; `cursio hooks install hermes` allows them",
            shown(config),
            shown(allowlist)
        ),
        (Hooked::Old | Hooked::Partly(..), _) => format!(
            "the hooks in {} are not what this Cursio would write (it may have moved, or be an older one): Hermes cannot reach Cursio by them; `cursio hooks install hermes` brings them up to date",
            shown(config)
        ),
        (Hooked::Unreadable(problem), _) => return (Vec::new(), Some(problem)),
    };
    (vec![line], None)
}

// ---- what a report comes to ----------------------------------------------------------------------

/// A tool of Hermes (SEEN: `read_file`; its docs: `terminal`, `web_search`, `write_file`, `patch`) under the name that `hooks::normal` knows it by, so that a command is told as
/// `Ran cargo test`. A name that is not one of those goes through as it came.
fn known_tool(tool: &str) -> &str {
    match tool {
        "terminal" => "bash",
        "patch" => "edit",
        other => other,
    }
}

/// What a hook of Hermes is told, on standard input (SEEN, 2026-11-21, nine events of a protocol run; `hermes_hooks_tests` keeps them as they were dumped): `hook_event_name`,
/// `tool_name` and `tool_input` (both `null` for an event that is not a tool's), `session_id`, `cwd` (Hermes's OWN install folder, never the session's), `profile`, and under
/// `extra` the rest: `user_message` (`pre_llm_call`, `post_llm_call`), `assistant_response` (`post_llm_call`), `completed`, `failed`, `interrupted` and `turn_exit_reason`
/// (`on_session_end`), `status` and `result` (`post_tool_call`), `platform` (`cli` for a screen, `acp` for a Thread; the tool events carry none).
///
/// The states: a turn that begins and a tool that is about to run are Working; the end of the answer is Done with the answer; the end of a turn (`on_session_end`, after EVERY
/// turn) is Done when it completed or was interrupted and Error when it failed (a Done after a Done is the same end told twice, and the server keeps the first, which has the
/// answer's words); a session that opens, starts or closes, and an event that was not seen, tell nothing.
pub fn hermes(report: &Value) -> Verdict {
    let Some(event) = text(report, "hook_event_name") else { return Verdict::Nothing };
    let extra = report.get("extra").unwrap_or(&Value::Null);
    match event {
        "pre_llm_call" => Verdict::Say(Told { state: Some(AgentState::Working), task: text(extra, "user_message").map(str::to_string), ..Told::default() }),
        "pre_tool_call" | "post_tool_call" => {
            let input = report.get("tool_input").unwrap_or(&Value::Null);
            let step = text(report, "tool_name").and_then(|tool| other_step(known_tool(tool), input));
            Verdict::Say(Told { state: Some(AgentState::Working), activity: step, ..Told::default() })
        }
        "post_llm_call" => Verdict::state(AgentState::Done, text(extra, "assistant_response").map(str::to_string)),
        "on_session_end" => {
            let flag = |name: &str| extra.get(name).and_then(Value::as_bool);
            match (flag("failed"), flag("interrupted"), flag("completed")) {
                (Some(true), _, _) => Verdict::state(AgentState::Error, text(extra, "turn_exit_reason").map(str::to_string)),
                (_, Some(true), _) | (_, _, Some(true)) => Verdict::state(AgentState::Done, None),
                // The reduced shapes of a CLI that exits (`reason` and no flags) end no turn.
                _ => Verdict::Nothing,
            }
        }
        _ => Verdict::Nothing,
    }
}

/// The eight characters that the banner of a screen shows of a session: the first eight, hexadecimal, after `local-` (SEEN: `Session: 09d64e5e` for `local-09d64e5e...`). None for an id
/// that does not look so (a form that was not seen is not guessed at).
pub(crate) fn banner_eight(session: &str) -> Option<&str> {
    let rest = session.strip_prefix("local-")?;
    let eight = rest.get(..8)?;
    eight.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')).then_some(eight)
}

/// The mark that the pane's screen shows of a session.
pub(crate) fn banner_for(session: &str) -> Option<String> {
    banner_eight(session).map(|eight| format!("Session: {eight}"))
}

/// What finds the pane of a report. A report from a Thread (`platform` `acp`, which every event of it but the tool's has), from the TUI or from a chat gateway is told to no pane: the Thread tells
/// Cursio everything over its protocol, and the screen of the TUI shows no banner that was seen. A report of a screen that says `cli` is the one that may be new to the server, so
/// it is looked for on the screens; a report that says no platform (the tool events, and the end of a turn) is found only by the session that an earlier word of its screen gave the pane.
fn screen_mark(report: &Value) -> Option<ScreenMark> {
    let session = session_of(report)?;
    let platform = report.get("extra").and_then(|extra| text(extra, "platform"));
    match platform {
        Some("cli") => Some(ScreenMark { mark: banner_for(&session), session }),
        None => Some(ScreenMark { mark: None, session }),
        Some(_) => None,
    }
}

/// How Cursio is told what Hermes does on its own screen.
pub struct HermesHooks;

pub static HOOKS: HermesHooks = HermesHooks;

impl VendorHooks for HermesHooks {
    fn parse_hook_stdin(&self, report: &Value) -> Verdict {
        hermes(report)
    }

    fn folder(&self) -> PathBuf {
        hermes_folder()
    }

    fn is_installed_in(&self, folder: &Path) -> (Hooked, String) {
        standing(folder)
    }

    fn install_or_remove_in(&self, folder: &Path, verb: &str, dry: bool, _trust: bool) -> (Vec<String>, Option<String>) {
        command_at(folder, verb, dry)
    }

    fn refusal_here(&self) -> Option<&'static str> {
        refusal_on(cfg!(windows))
    }

    fn runs_apart(&self) -> bool {
        true
    }

    fn screen_mark(&self, report: &Value) -> Option<ScreenMark> {
        screen_mark(report)
    }

    // READ in the source of its gateway on 2026-12-06 (`tui_gateway/server.py` `_set_session_context`, `terminal_backends/local.py` `_inject_session_context_env`), not run: the tool of a screen
    // runs its commands in the gateway that every screen shares ("one long-lived backend serves many sessions"), and gives each command's environment the session's own `HERMES_SESSION_ID`, the
    // agent's durable id `local-<64 hex>`. The `CURSIO_*` that such a command carries are the gateway's, which it took from whoever started it first. A real run of a screen is still owed: a
    // command in it that prints this variable and says what `cursio whoami` finds.
    fn session_variable(&self) -> Option<&'static str> {
        Some("HERMES_SESSION_ID")
    }

    fn mark_of_session(&self, session: &str) -> Option<ScreenMark> {
        Some(ScreenMark { mark: banner_for(session), session: session.to_string() })
    }
}
