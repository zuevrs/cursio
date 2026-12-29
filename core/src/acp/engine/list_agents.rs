//! What Claude Code's own `/list-agents` prints into a Thread: the person's OTHER live Claude sessions, one row each, with the state, the name, the FOLDER the session works in and
//! how long ago it began (`  [idle]  ·  name  ·  /Users/alex/work/shop  ·  started 15h ago`, in one message of the answer to the command; the real run of 2026-12-05 listed
//! thirteen). The folders are other projects' paths, with the person's home folder in each, and a Thread is a page that is shown, copied and shared: the rows are told with the state, the
//! name and the age, and the folder is left out. The count and every other line of the answer stand as the agent said them.
//!
//! Only the rows of that answer are changed: a Claude Code Thread, the turn that began with `/list-agents`, the lines that begin with a state in brackets and have a path between
//! their dots. What does not have that shape is told as it came, so a new wording of the answer shows its folders again rather than losing words.

use super::*;

/// The command whose answer is changed.
const COMMAND: &str = "list-agents";

/// What stands between the parts of a row.
const DOT: char = '\u{b7}';

/// Whether a part of a row is the path of a folder: absolute (`/`, `~/`, `C:\`) with a name after the slash, and on one line.
fn is_a_folder(part: &str) -> bool {
    let part = part.trim();
    if part.contains('\n') {
        return false;
    }
    let below = part.strip_prefix('/').or_else(|| part.strip_prefix("~/")).or_else(|| part.strip_prefix("~\\"));
    if below.is_some_and(|below| below.chars().next().is_some_and(|ch| !ch.is_whitespace())) {
        return true;
    }
    let bytes = part.as_bytes();
    bytes.len() > 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && matches!(bytes[2], b'\\' | b'/')
}

/// The answer with the folder taken out of each row of sessions; none where no row had one.
pub(super) fn without_folders(answer: &str) -> Option<String> {
    let mut changed = false;
    let lines: Vec<String> = answer
        .split('\n')
        .map(|line| {
            // A row of sessions begins with the state in brackets; a line that is something else (the session's own name, the count) is never touched.
            if !line.trim_start().starts_with('[') || !line.contains(DOT) {
                return line.to_string();
            }
            let parts: Vec<&str> = line.split(DOT).collect();
            let kept: Vec<&str> = parts.iter().copied().filter(|part| !is_a_folder(part)).collect();
            if kept.len() == parts.len() {
                return line.to_string();
            }
            changed = true;
            kept.join(&DOT.to_string())
        })
        .collect();
    changed.then(|| lines.join("\n"))
}

impl Engine {
    /// The update with the folders left out of its words, when it is the answer of `/list-agents` that Claude Code gave to the turn that began with it.
    pub(super) fn without_folders_of(&self, update: &Value) -> Option<Value> {
        if self.turn_command.as_deref() != Some(COMMAND) || text(update, "sessionUpdate") != Some("agent_message_chunk") {
            return None;
        }
        if !self.vendor().is_some_and(|card| card.id == crate::vendors::VendorId::Claude) {
            return None;
        }
        let kept = without_folders(update.get("content").and_then(|content| text(content, "text"))?)?;
        let mut update = update.clone();
        update["content"]["text"] = json!(kept);
        Some(update)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_loses_the_folder_between_its_dots_and_keeps_its_state_name_and_age_as_they_were_spaced() {
        let answer = "  [idle]  \u{b7}  shop-3  \u{b7}  /Users/alex/work/shop  \u{b7}  started 15h ago";
        assert_eq!(without_folders(answer).as_deref(), Some("  [idle]  \u{b7}  shop-3  \u{b7}  started 15h ago"));
    }

    #[test]
    fn a_folder_with_spaces_in_it_a_home_folder_and_a_drive_are_folders_too_and_a_name_that_is_a_command_is_not() {
        for folder in ["/private/tmp/live/api helper", "~/code/app", "~\\code\\app", "C:\\Users\\alex\\code", "d:/work/app"] {
            let row = format!("[busy] \u{b7} api \u{b7} {folder} \u{b7} started 2d ago");
            assert_eq!(without_folders(&row).as_deref(), Some("[busy] \u{b7} api \u{b7} started 2d ago"), "{folder}");
        }
        for part in ["/", "/ x", "loop", "started 2d ago", "[idle]", "x:y", "a/b", "~", "C:"] {
            assert!(!is_a_folder(part), "{part:?}");
        }
        // A part that is a word with a slash in front of it is a path as far as a person can tell: the rows of this answer have no such name, and the folder is the part that was asked to go.
        assert!(is_a_folder("/loop"));
    }

    #[test]
    fn only_a_row_that_begins_with_its_state_is_changed_and_the_other_lines_stand_whole() {
        let answer = "This session: x1-a7 [10d00d] (the name other sessions use to message it)\n\nOther Claude sessions (2):\n  [idle]  \u{b7}  a  \u{b7}  /Users/alex/a  \u{b7}  started 1h ago\r\n  [idle]  \u{b7}  b  \u{b7}  started 2h ago\nNote \u{b7} /Users/alex/notes is not a row";
        let kept = without_folders(answer).expect("one row had a folder");
        assert_eq!(
            kept,
            "This session: x1-a7 [10d00d] (the name other sessions use to message it)\n\nOther Claude sessions (2):\n  [idle]  \u{b7}  a  \u{b7}  started 1h ago\r\n  [idle]  \u{b7}  b  \u{b7}  started 2h ago\nNote \u{b7} /Users/alex/notes is not a row"
        );
    }

    #[test]
    fn an_answer_with_no_folder_in_a_row_is_none_so_that_a_new_wording_is_told_as_it_came() {
        for answer in ["", "No other sessions.", "  [idle]  \u{b7}  b  \u{b7}  started 2h ago", "[idle] /Users/alex/a", "text \u{b7} /Users/alex/a"] {
            assert_eq!(without_folders(answer), None, "{answer:?}");
        }
    }
}
