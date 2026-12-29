//! The line of a script that says what it does. An agent that runs a script as ONE command puts all of its lines in the call (Cursor's unified program: `SCRATCH=...`, `cd /tmp/work`, then the work),
//! and a row, a pill, a line and the words of the hooks say the first of them, which is often no more than the set-up of the rest. The lines that only set a script up are not what it does: the blank
//! ones, the comments, `set ...`, `export ...`, `cd DIR` and a bare assignment. The first line that is left says it (`command_words` asks `after_setup_lines` for that, as it asks for the shell
//! round a command and the assignments and the folder before it on ONE line), and a script with no such line is said by its first line, cut as a title is.

use super::{after_assignment, command_words};
use crate::graphemes;

/// The most characters of a script's title, which is one line: what a row says of a command is one line whatever the agent wrote (`child::MOST_PURPOSE` is as long).
pub const MOST_SCRIPT_TITLE: usize = 200;

/// The line of a script that says what it does, cut to `MOST_SCRIPT_TITLE`: the first line that is no set-up of the others, and the first line there is where every line is one.
pub fn script_title(script: &str) -> &str {
    let line = command_words(script).lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
    graphemes::head(line, MOST_SCRIPT_TITLE)
}

/// What follows the lines that only set a script up, from the first line that does something: none where the script begins with such a line (nothing is left out), and none where nothing
/// else is in it (a script of nothing but a set-up is said whole).
pub(super) fn after_setup_lines(text: &str) -> Option<&str> {
    let mut at = 0;
    while at < text.len() {
        let end = text[at..].find('\n').map_or(text.len(), |found| at + found);
        let line = text[at..end].trim();
        if !line.is_empty() && !sets_up(line) {
            break;
        }
        at = (end + 1).min(text.len());
    }
    let rest = text[at..].trim_start();
    (at > 0 && !rest.is_empty()).then_some(rest)
}

/// Whether a line, with the white space round it taken off, does nothing but set up what follows it. A line that goes on in the next one (a backslash at its end) or that says another
/// command after the set-up (`&&`, `;`, `||`, a pipe) is not one: it is read as the command it is.
fn sets_up(line: &str) -> bool {
    !line.ends_with('\\') && (line.starts_with('#') || is_set(line) || is_export(line) || is_cd(line) || is_assignments(line))
}

/// What follows `word` and a space, where the line begins with that.
fn after_word<'a>(line: &'a str, word: &str) -> Option<&'a str> {
    line.strip_prefix(word).filter(|rest| rest.starts_with(char::is_whitespace)).map(str::trim_start)
}

/// A line of `set` that gives the shell an option (`set -e`, `set -euo pipefail`, `set +x`): `set` alone, and `set` with a command after it, are no set-up.
fn is_set(line: &str) -> bool {
    after_word(line, "set").is_some_and(|rest| rest.starts_with(['-', '+'])) && !line.contains([';', '&', '|', '<', '>', '(', ')', '`', '$'])
}

/// A line of `export` that says only names and assignments (`export CI=1`, `export PATH="$PWD/bin:$PATH" LANG`), with a comment after them where there is one.
fn is_export(line: &str) -> bool {
    let Some(mut rest) = after_word(line, "export") else { return false };
    let mut named = false;
    loop {
        rest = rest.trim_start();
        if rest.is_empty() || rest.starts_with('#') {
            return named;
        }
        if let Some(after) = after_assignment(rest) {
            (rest, named) = (after, true);
            continue;
        }
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let word = &rest[..end];
        let is_flag = word.starts_with('-');
        if !is_flag && !word.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_') {
            return false;
        }
        (rest, named) = (&rest[end..], named || !is_flag);
    }
}

/// A line of `cd` and ONE folder, in quotes or not, with nothing after it but a comment: `cd /tmp/work`, `cd "$SCRATCH"`, `cd -`. A folder that is put together (`$(dirname "$0")`) is read as
/// the command it is.
fn is_cd(line: &str) -> bool {
    let Some(rest) = after_word(line, "cd") else { return false };
    let end = match rest.chars().next() {
        None => return false,
        Some(quote @ ('\'' | '"')) => match rest[1..].find(quote) {
            Some(found) => found + 2,
            None => return false,
        },
        Some(_) => rest.find(char::is_whitespace).unwrap_or(rest.len()),
    };
    let (folder, after) = (&rest[..end], rest[end..].trim());
    !folder.contains([';', '&', '|', '<', '>', '(', ')', '`']) && (after.is_empty() || after.starts_with('#'))
}

/// A line of nothing but assignments (`SCRATCH=/tmp/x`, `A=1 B="two words"`), with a comment after them where there is one: an assignment with a command after it (`CI=1 cargo test`) is that command.
fn is_assignments(line: &str) -> bool {
    let mut rest = line;
    loop {
        match after_assignment(rest) {
            Some(after) => rest = after.trim_start(),
            None => return false,
        }
        if rest.is_empty() || rest.starts_with('#') {
            return true;
        }
    }
}
