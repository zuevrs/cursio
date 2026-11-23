//! What omp 19 says when it opens or writes another file than the one it was given, and how a Thread reads it.
//!
//! omp keeps a conversation in a file, and a file that another omp holds open for writing is not written to by a second one: the second
//! begins a new file with the same entries (a continuation: its header says whose, `continuationOf`) and writes there. The words below are
//! omp's own, read from its program with `strings` (not run); two kinds of line say it:
//! - at a RESUME (`omp --resume OLD`): the session that the person asked for went on in another file, so omp opens the file with the newest
//!   turn and says so on its error output, in one of four wordings (how the two files relate, and how many there are). The Thread that
//!   asked is in the new file now and keeps its id: it is the same conversation, and nothing is wrong (`resumed_in`);
//! - at the first WRITE of a session that another process holds (or that changed under omp, or that another program keeps writing to): omp
//!   saves to a new file, and says so as a `notice` frame and on its error output, in one of three wordings (`is_write_redirect`).
//!
//! Neither is for a person: the Thread goes on in the new file without a word. What stays a failure is omp's other line,
//! `Error: Session "ID" not found`, which no file answers.

/// The id of the session that omp resumed in place of the one it was asked for, when `line` is its word for that; `None` for any other line.
///
/// The four wordings end in `resuming <file>.` (the last also names how many other files there are), and the file is omp's own, a path that
/// ends in `<time>_<id>.jsonl`; the id is what stands between the last `_` and the extension, so a blank or a dash in the folder's name
/// cannot move it.
pub(crate) fn resumed_in(line: &str) -> Option<&str> {
    let line = line.trim();
    let after = line.strip_prefix("Session ")?;
    let said = after.rsplit_once("; resuming ")?.1;
    let stem = said.trim_end().strip_suffix('.').unwrap_or(said.trim_end()).strip_suffix(".jsonl")?;
    let id = stem.rsplit_once('_')?.1;
    (!id.is_empty() && id.len() <= 80 && id.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')).then_some(id)
}

/// Whether `line` is one of omp's words about a redirect, of either kind, in the form that a log keeps it (cut, made inert, maybe with a
/// key taken out of it): what a failure shows under its words leaves such a line out, for it says nothing of what went wrong.
pub(crate) fn is_redirect_talk(line: &str) -> bool {
    let line = line.trim();
    (line.starts_with("Session ") && line.contains("; resuming ")) || is_write_redirect(line)
}

/// Whether `words` are omp's notice that it saves this session to another file from now on: the file that it was in is open for writing in
/// another process, or it changed on disk, or another program kept writing to it. omp's persistence FAILURES are other words
/// (`Session persistence failed: ...`) and are not these.
pub(crate) fn is_write_redirect(words: &str) -> bool {
    let words = words.trim();
    let open_elsewhere = words.starts_with("Session ")
        && words.contains(" is open for writing in another omp process, so this session now saves to ")
        && words.ends_with(" instead of mixing its entries into that file.");
    let replaced = words.starts_with("Session ")
        && words.contains(" changed on disk and no longer reads as this session; it is left untouched and this session now saves to ")
        && words.ends_with('.');
    let contested = words.starts_with("Another program kept writing to session ")
        && words.contains("; it is left to that writer and this session now saves to ")
        && words.ends_with('.');
    open_elsewhere || replaced || contested
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = "~/.omp/agent/sessions/-work-app-/2026-11-22T15-20-00-000Z_0195a000-0000-7000-8000-00000000a1d0.jsonl";
    const NEW: &str = "~/.omp/agent/sessions/-work-app-/2026-11-22T15-25-26-757Z_0195a000-0000-7000-8000-00000000ba5e.jsonl";
    const NEW_ID: &str = "0195a000-0000-7000-8000-00000000ba5e";

    /// The four wordings of the line at a resume, as omp's program builds them (`Mte`).
    fn at_a_resume() -> [String; 4] {
        [
            format!("Session {NEW}, which {OLD} continues, has the newest turn of their conversation; resuming {NEW}."),
            format!("Session {NEW}, another copy of the conversation in {OLD}, has its newest turn; resuming {NEW}."),
            format!("Session {OLD} went on in 2 other files; resuming the one with the newest turn, {NEW}."),
            format!("Session {OLD} went on in {NEW}; resuming {NEW}."),
        ]
    }

    #[test]
    fn each_of_the_four_wordings_at_a_resume_names_the_session_omp_went_to() {
        for line in at_a_resume() {
            assert_eq!(resumed_in(&line), Some(NEW_ID), "{line}");
            assert!(is_redirect_talk(&line), "{line}");
        }
    }

    #[test]
    fn a_folder_with_blanks_dots_and_underscores_does_not_move_the_id() {
        let file = "/Users/a b/My_Project.v2/.omp/agent/sessions/--Users-a b-My_Project.v2--/2026-11-22T15-25-26-757Z_0195a0ba.jsonl";
        let line = format!("Session /Users/a b/x/2026-11-22T15-20-00-000Z_old.jsonl went on in {file}; resuming {file}.");
        assert_eq!(resumed_in(&line), Some("0195a0ba"));
        assert_eq!(resumed_in(&format!("  {line}  ")), Some("0195a0ba"), "a line is read as it is kept, with its ends trimmed");
    }

    #[test]
    fn the_line_that_says_a_session_is_not_there_and_every_other_line_name_no_session_omp_went_to() {
        for line in [
            "Error: Session \"019a0000-0000-7000-8000-000000000000\" not found. Run `omp --resume` without an argument to pick from recent sessions, or `omp` to start a new one.",
            "Session loaded",
            "Session x went on; resuming",
            "Session x went on in y; resuming y.",
            "Session x went on in y.jsonl; resuming y.jsonl.",
            "resuming 2026_abc.jsonl.",
            "Session x; resuming ./_.jsonl.",
            "Session x; resuming a/b_c d.jsonl.",
            "",
        ] {
            assert_eq!(resumed_in(line), None, "{line:?}");
        }
    }

    #[test]
    fn the_three_wordings_at_a_write_are_told_from_omps_failures_and_from_the_ones_at_a_resume() {
        let open_elsewhere = format!("Session {OLD} is open for writing in another omp process, so this session now saves to {NEW} instead of mixing its entries into that file.");
        let replaced = format!("Session {OLD} changed on disk and no longer reads as this session; it is left untouched and this session now saves to {NEW}.");
        let contested = format!("Another program kept writing to session {OLD}; it is left to that writer and this session now saves to {NEW}.");
        for words in [&open_elsewhere, &replaced, &contested] {
            assert!(is_write_redirect(words), "{words}");
            assert!(is_redirect_talk(words), "{words}");
            assert_eq!(resumed_in(words), None, "the notice at a write names no session that was resumed: {words}");
        }
        for failure in [
            "Session persistence failed: disk full. Writes are retried; unsaved entries stay in memory until the store accepts them again.",
            "Session persistence is still failing at shutdown: disk full. The session transcript is not durable; unsaved entries are lost.",
            "Session is open",
            "Another program kept writing",
        ] {
            assert!(!is_write_redirect(failure), "{failure}");
            assert!(!is_redirect_talk(failure), "{failure}");
        }
        for line in at_a_resume() {
            assert!(!is_write_redirect(&line), "{line}");
        }
    }
}
