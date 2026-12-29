//! The briefing as a flag on the start line that Cursio makes for an agent's own screen (`delivery.flag`, the slice of the card that says which agents take it).
//!
//! omp's and pi's own `--help` list `--append-system-prompt` as adding "text or file contents" to the system prompt. So a start of their screen that Cursio makes (a new tab, Continue, a
//! Task, an Automation, `agent start`: no one place builds those lines, and every one of them ends at the typing in `Server::start_pane`) carries that flag after the program, with the PATH
//! of a file of Cursio's own that holds the briefing and never the text: a long text on a line is read by a person and by a shell, and breaks both. The file is `briefing/append-system-prompt.md`
//! in the data folder, made when it is wanted and left as it is while it holds the same bytes (`atomic_file`: whole or not at all). Nothing of the person's is written: no file in a project and no
//! edit of the agent's own settings.
//!
//! The words are not made here. They are `Config::session_note`, the very text that the start hook prints for the agents that have a hook and that `cursio hint --start` prints for the extension of
//! pi, so that the same switches give the same bytes on every channel and `tell_agents` decides: with it off there is no flag and no file (the one line that asks for a name is the note while only
//! `agents_name_tabs` is on, as it is for the hook). The flag is added only where every one of these holds:
//! - the line is plainly one start: one simple command, any `NAME=value` words, then the program of the agent's own screen, by its name or a path to it, of an agent whose card names a flag;
//! - what follows the program is nothing, a flag, or a quoted word (the prompt that Cursio always writes in quotes): a bare word there is a command of the agent's own (`omp login`), which takes
//!   flags of its own and is left as it is;
//! - the line has no such flag of its own (`--append-system-prompt` or `--append-system-prompt=...`): a person's words are never added to.
//!
//! A start that the person types by hand is never seen here, and a Thread, whose engine starts the agent as a child process, is told by the first-turn note and has no line at all. It is done
//! where the line is typed (after `auto_nudge`, before the fence puts itself in front of the program) because no one place builds a start line.

use super::auto_nudge::shell_safe_word;
use std::path::Path;

/// The file of the briefing, in the folder `briefing` of the data folder.
pub(super) const FILE: &str = "append-system-prompt.md";

/// `line`, the text that is typed to start a pane's program, as it goes out: with the flag and the path of the briefing file after the program when this is a start of an agent whose card
/// names a flag and the person lets agents be told (`Config::session_note`); else as it is. The settings are read only for a line that names such an agent.
pub fn guarded(line: String) -> String {
    if start_of(line.trim_end_matches(['\r', '\n'])).is_none() {
        return line;
    }
    let note = crate::config::Config::load().0.session_note();
    guarded_in(line, note.as_deref(), &crate::config::data_dir())
}

/// `guarded` for the note and the data folder that are given: the note is none where agents are not told, and then the line is as it was.
pub(super) fn guarded_in(line: String, note: Option<&str>, data: &Path) -> String {
    let body = line.trim_end_matches(['\r', '\n']);
    let tail = &line[body.len()..];
    let (Some(start), Some(note)) = (start_of(body), note) else {
        return line;
    };
    // A path that would need another quoting gives no flag, and so does a file that cannot be made: a path that names no file would be taken for TEXT by the agent and told to its model.
    let path = data.join("briefing").join(FILE);
    let Some(word) = shell_safe_word(&path).filter(|_| holds(&path, note)) else {
        return line;
    };
    format!("{} {} {word}{}{tail}", &body[..start.after], start.flag, &body[start.after..])
}

/// Whether the file at `path` holds `note`, made when it is not there and left as it is while it holds the same bytes. Another start that wants the same file may be writing it at this moment: the
/// file is what is wanted when it holds the note, whoever wrote it. False where it cannot be made.
fn holds(path: &Path, note: &str) -> bool {
    let holds_it = || std::fs::read(path).ok().as_deref() == Some(note.as_bytes());
    holds_it() || crate::atomic_file::write(path, note.as_bytes(), crate::atomic_file::PRIVATE).is_ok() || holds_it()
}

/// Where a start that takes the flag has its program, and the flag its card names.
struct Start {
    /// The byte where the program's word ends: what the flag goes after.
    after: usize,
    flag: &'static str,
}

/// What `body` (a start line without its end of line) starts, when it is plainly one start of the screen of an agent whose card names a flag (the top of this file says what plainly is).
fn start_of(body: &str) -> Option<Start> {
    if !crate::agents::one_simple_command(body) {
        return None;
    }
    let mut from = 0;
    while let Some((begin, end)) = next_word(body, from) {
        let word = &body[begin..end];
        if is_assignment(word) {
            from = end;
            continue;
        }
        let card = super::by_binary(word)?.spec();
        let flag = card.delivery.flag.flag()?;
        // The program of the agent's screen and no other of its programs: an adapter that a card names as well (`pi-acp`) is no start of the screen.
        let program = super::without_program_extension(crate::os_paths::last_part(word.trim_matches(['"', '\''])));
        if !program.eq_ignore_ascii_case(card.tui_binary) {
            return None;
        }
        let after: Vec<&str> = std::iter::successors(next_word(body, end), |(_, stop)| next_word(body, *stop)).map(|(first, stop)| &body[first..stop]).collect();
        // A bare word first is a command of the agent's own, or a prompt that nobody quoted: neither is a session that takes a flag in front of it.
        if after.first().is_some_and(|first| !first.starts_with(['-', '\'', '"'])) {
            return None;
        }
        // The person's own flag stays the only one: the page of pi says that its flag repeats and the page of omp does not, so a line that has one is never given a second.
        if after.iter().any(|word| *word == flag || word.strip_prefix(flag).is_some_and(|rest| rest.starts_with('='))) {
            return None;
        }
        return Some(Start { after: end, flag });
    }
    None
}

/// Whether `word` is a `NAME=value` that goes in front of a program: a name of letters, digits and `_` that does not begin with a digit.
fn is_assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| name.chars().next().is_some_and(|first| first.is_ascii_alphabetic() || first == '_') && name.chars().all(|sign| sign.is_ascii_alphanumeric() || sign == '_'))
}

/// The word of `text` that begins at or after `from`: where it begins and where it ends. White space outside quotes ends a word, and a backslash takes the next sign with it.
fn next_word(text: &str, from: usize) -> Option<(usize, usize)> {
    let begin = from + (text[from..].len() - text[from..].trim_start().len());
    if begin >= text.len() {
        return None;
    }
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (offset, ch) in text[begin..].char_indices() {
        match (quote, ch) {
            _ if escaped => escaped = false,
            (None | Some('"'), '\\') => escaped = true,
            (Some(open), _) if ch == open => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(ch),
            (None, _) if ch.is_whitespace() => return Some((begin, begin + offset)),
            (None, _) => {}
        }
    }
    Some((begin, text.len()))
}
