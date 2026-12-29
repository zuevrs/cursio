//! Claude Code's one-time dialog "Make auto mode your default permission mode?" and the flag that keeps what Cursio types from answering it
//! (`fix305_claude_auto_nudge_guard`).
//!
//! From 2.1.287 on, Claude Code asks that question about 12 seconds into a session, once, when three things hold: its global config (`.claude.json`) has
//! done its onboarding and never said that the person saw the dialog (`hasSeenAutoDefaultNudge`), the person's `settings.json` sets a
//! `permissions.defaultMode` other than `auto`, and no other settings (the project's, the local ones, a flag, a policy) set one. The first answer is
//! `Yes`, so a prompt that Cursio types into the pane, with its Enter, picks it: the person's `settings.json` is rewritten to `auto` and the prompt never
//! reaches the model. A person who typed the same keys would have read the question first.
//!
//! A flag on the start line takes the question away and nothing else: `--settings '{"permissions":{"defaultMode":"<mode>"}}'`, with the mode that the
//! person already has (a flag's settings count as something that sets one). Cursio writes nothing into the person's files. On Windows the quotes of that
//! text are read another way by each shell (Windows PowerShell 5.1 takes the double quotes out of what it hands to a program, 7.3 and after do not, and
//! cmd has no single quotes), so the flag names a settings file of Cursio's own that holds the same text (`settings_file`, in the data folder) as ONE word that
//! every shell reads as it stands (`shell_safe_word`); a path that would need another quoting gives no flag. The flag is added only where
//! every one of these holds, and a file that cannot be read, or does not say what it should, gives none:
//! - the line is plainly one session of Claude Code: one simple command whose program is `claude`, with no command of Claude's own (`mcp`, `update`)
//!   and no `--print`;
//! - the line has no `--settings` and no mode of its own (`--permission-mode`, `--dangerously-skip-permissions`) and does not say which files count;
//! - the person's `settings.json` has a mode that is a plain word and not `auto`;
//! - the global config does not say that the dialog was seen;
//! - the folder of the pane has no settings of its own that set a mode (a flag outranks them, so the flag would change that folder's mode).
//!
//! The files are in the folder that `CLAUDE_CONFIG_DIR` names when the server's environment has it, else in the person's home.
//!
//! It is done where the line is typed (`Server::start_carrying`), because no one place builds a start line: a Terminal, a resume, a carry-on, `agent
//! start` and the first-run page each make their own, and every one of them ends at that typing. A Thread does not start this program (an adapter speaks
//! to it) and meets no such question.

use super::forced_effort::{environment, json_of};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The key of the global config that says the dialog was shown once.
const SEEN: &str = "hasSeenAutoDefaultNudge";

/// The words after the program that leave a line as it is: the person's own say on the settings or the mode (the flag would be a second one), a flag that
/// chooses which settings files count, a line that is no session at a prompt, and Claude's own commands.
const LEAVE_ALONE: &[&str] = &[
    "--settings", "--permission-mode", "--dangerously-skip-permissions", "--allow-dangerously-skip-permissions", "--setting-sources",
    "--restricted", "--safe-mode", "--bare",
    "-p", "--print", "--bg", "--background", "--cloud", "--desktop", "-v", "--version", "-h", "--help",
    "agents", "attach", "auth", "auto-mode", "doctor", "gateway", "import", "install", "logs", "mcp", "plugin", "plugins", "purge", "respawn", "rm",
    "setup-token", "stop", "kill", "ultrareview", "update", "upgrade",
];

/// `line`, the text that is typed to start a pane's program, as it goes out: with the person's own mode in a flag after the program when this is a
/// session of Claude Code that the dialog could come to, else as it is. `folder` is where the pane starts (none: the server's own, which has no
/// settings that are looked at).
pub fn guarded(line: String, folder: Option<&str>) -> String {
    let body = line.trim_end_matches(['\r', '\n']);
    let tail = &line[body.len()..];
    let Some(after_program) = a_session_of_claude(body) else {
        return line;
    };
    let Some(mode) = mode_to_hold(folder) else {
        return line;
    };
    let Some(flag) = settings_flag(&mode) else {
        return line;
    };
    format!("{} {flag}{}{tail}", &body[..after_program], &body[after_program..])
}

/// The `--settings` flag that holds `mode`, as it stands on a line. A POSIX shell takes the text itself in single quotes. A Windows shell does not take those quotes the same way
/// (see the top of this file), so there it is the path of a settings file of Cursio's own as one word that all of them read alike; none where there is no such file or word.
fn settings_flag(mode: &str) -> Option<String> {
    if cfg!(windows) {
        let word = shell_safe_word(&settings_file(mode)?)?;
        Some(format!("--settings {word}"))
    } else {
        Some(format!(r#"--settings '{{"permissions":{{"defaultMode":"{mode}"}}}}'"#))
    }
}

/// The file of Cursio's own that holds `mode` as a settings file (`claude-settings/claude-default-mode-<mode>.json` in the data folder), made when it is wanted and left as it is
/// while it holds the same text. Nothing of the person's is written. None where it cannot be made.
pub(super) fn settings_file(mode: &str) -> Option<PathBuf> {
    let path = crate::config::data_dir().join("claude-settings").join(format!("claude-default-mode-{mode}.json"));
    let text = format!("{{\"permissions\":{{\"defaultMode\":\"{mode}\"}}}}\n");
    let holds_it = || std::fs::read(&path).ok().as_deref() == Some(text.as_bytes());
    if !holds_it() {
        std::fs::create_dir_all(path.parent()?).ok()?;
        // Another start that wants the same file may be writing it at this moment: the file is what is wanted when it holds the text, whoever wrote it.
        if crate::atomic_file::write(&path, text.as_bytes(), crate::atomic_file::PRIVATE).is_err() && !holds_it() {
            return None;
        }
    }
    Some(path)
}

/// `path` as ONE word that PowerShell (5.1 and 7), cmd and a POSIX shell (Git Bash) all hand to the program as it stands: with a slash for a backslash (a bare backslash is an escape to
/// a POSIX shell, and Windows takes both), bare when every sign of it is a letter, a digit or one of `/ : . _ - ~`, and in double quotes when it has spaces as well. A sign that any of
/// them reads for itself (`$` and the backtick of PowerShell, `%` of cmd, `!` and the single quote of a POSIX shell, `&`, `;`, `(`) leaves no word, and so no flag.
pub(super) fn shell_safe_word(path: &Path) -> Option<String> {
    let text = path.to_str()?.replace('\\', "/");
    let plain = |sign: char| sign.is_alphanumeric() || matches!(sign, '/' | ':' | '.' | '_' | '-' | '~');
    if text.is_empty() || !text.chars().all(|sign| plain(sign) || sign == ' ') {
        return None;
    }
    Some(if text.contains(' ') { format!("\"{text}\"") } else { text })
}

/// Where the program ends in `body` (a start line without its end of line) when the line is plainly one session of Claude Code at a prompt that no word
/// of its own has taken in hand; none otherwise.
fn a_session_of_claude(body: &str) -> Option<usize> {
    if !crate::agents::one_simple_command(body) {
        return None;
    }
    let end = end_of_program(body)?;
    let own = shell_words(&body[end..]).iter().any(|word| LEAVE_ALONE.contains(&word.split_once('=').map_or(word.as_str(), |(name, _)| name)));
    (!own).then_some(end)
}

/// The byte where the program of `body` ends, when it is `claude` (or a path to it) after any `NAME=value` words, and none of them names the folder of the
/// agent's files, which is then not the one that is read here.
fn end_of_program(body: &str) -> Option<usize> {
    let mut at = 0;
    loop {
        let start = at + (body[at..].len() - body[at..].trim_start().len());
        if start >= body.len() {
            return None;
        }
        let end = body[start..].find(char::is_whitespace).map_or(body.len(), |n| start + n);
        let word = &body[start..end];
        if word.contains('=') && !word.starts_with('/') && !word.starts_with('.') {
            if word.starts_with("CLAUDE_CONFIG_DIR=") {
                return None;
            }
            at = end;
            continue;
        }
        return (crate::os_paths::last_part(word) == "claude").then_some(end);
    }
}

/// The words of a line that `one_simple_command` has passed, as a shell hands them to a program: split where there is white space outside quotes, with
/// the quotes taken away.
fn shell_words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut open = false;
    let mut quote: Option<char> = None;
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        match (quote, ch) {
            (Some(opener), _) if ch == opener => quote = None,
            (Some('"'), '\\') | (None, '\\') => {
                if let Some(next) = chars.next() {
                    word.push(next);
                    open = true;
                }
            }
            (Some(_), _) => word.push(ch),
            (None, '\'' | '"') => {
                quote = Some(ch);
                open = true;
            }
            (None, _) if ch.is_whitespace() => {
                if open {
                    words.push(std::mem::take(&mut word));
                    open = false;
                }
            }
            (None, _) => {
                word.push(ch);
                open = true;
            }
        }
    }
    if open {
        words.push(word);
    }
    words
}

/// The mode that the person has chosen, when the dialog could come to a session started now and no settings of the folder outrank the flag that holds
/// it; none otherwise.
fn mode_to_hold(folder: Option<&str>) -> Option<String> {
    // A test that has not taken a home of its own reads none of the person's files.
    #[cfg(any(test, test_support))]
    if !crate::procinfo::home_is_pinned_in_test() {
        return None;
    }
    // A folder that the person moved Claude Code's to with a variable of their shell is the one its settings are in, whether or not this process has the variable (`moved_homes`).
    let moved = environment("CLAUDE_CONFIG_DIR").or_else(|| crate::moved_homes::from_the_shell("CLAUDE_CONFIG_DIR").and_then(|way| way.into_string().ok()));
    let (dir, config) = match moved.filter(|dir| !dir.is_empty()) {
        Some(dir) => (PathBuf::from(&dir), PathBuf::from(&dir).join(".claude.json")),
        None => {
            let home = crate::procinfo::home()?;
            (home.join(".claude"), home.join(".claude.json"))
        }
    };
    let settings = dir.join("settings.json");
    let mode = json_of(&settings)?.pointer("/permissions/defaultMode")?.as_str()?.to_string();
    // A mode is a plain word: it is put inside quotes on a line that a shell reads.
    if mode == "auto" || mode.is_empty() || !mode.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return None;
    }
    if !matches!(json_of(&config)?.get(SEEN), None | Some(Value::Bool(false))) {
        return None;
    }
    if let Some(folder) = folder
        && folder_sets_a_mode(Path::new(folder), &settings)
    {
        return None;
    }
    Some(mode)
}

/// Whether the settings that stand in the folder itself (the project's and the local ones) set a mode, or are there and cannot be read, so that nothing is
/// known of what they set. The person's own file is not the project's when the folder is the place that it stands in (the home, with its `.claude`).
fn folder_sets_a_mode(folder: &Path, own_file: &Path) -> bool {
    ["settings.json", "settings.local.json"].iter().any(|name| {
        let file = folder.join(".claude").join(name);
        if !file.exists() || same_file(&file, own_file) {
            return false;
        }
        json_of(&file).is_none_or(|json| json.pointer("/permissions/defaultMode").is_some())
    })
}

fn same_file(a: &Path, b: &Path) -> bool {
    matches!((std::fs::canonicalize(a), std::fs::canonicalize(b)), (Ok(a), Ok(b)) if a == b)
}

#[cfg(test)]
mod hostile_tests;
