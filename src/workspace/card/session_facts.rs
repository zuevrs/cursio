//! The card that comes up where the pointer rests on an earlier session of the Sessions list (b3371): the title whole, and under it the facts of the session
//! as lines of their own, as Cursor's list says where an agent runs and what it is. Which folder it was in, which computer, the worktree when it was in one,
//! the agent with the model that did most of it, and where Cursio had the session from. Each is a short line in the window's words and none is a button.
//!
//! This file knows no window: `rows` is told the facts and says the lines, so that the words are read and tried without one. `session_row` finds the facts
//! and `widgets::tip_facts_of` draws the card.

use crate::graphemes;
use crate::widgets::TIP_LINE_CHARS;

/// How many letters of a name a line keeps, when `own` is the line with no name in it (`In `, `In the worktree `), so that the whole line stays within the
/// `TIP_LINE_CHARS` that a card keeps of a line. The words of the line are counted as the window says them: a Russian line has longer ones than an English one.
/// A longer name loses its middle (`graphemes::middle`), not its end: what the person looks for is where a name begins and how it ends.
fn most(own: String) -> usize {
    TIP_LINE_CHARS.saturating_sub(own.chars().count())
}

/// Where Cursio had the session from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum Kept {
    /// The agent keeps the session in files of its own, and Cursio read them.
    Files,
    /// The agent kept no file that is read (Cursor Agent, OpenCode): it said it had the session when it was asked.
    Asked,
}

/// What is known of a session when its row is drawn.
#[derive(Clone, Copy, Debug)]
pub(in crate::workspace) struct Facts<'a> {
    /// The folder it was in, as it is said to a person (`projects::shown`): the home folder is `~`.
    pub(in crate::workspace) folder: &'a str,
    /// The computer it is on: its name, or what this Mac is called.
    pub(in crate::workspace) computer: &'a str,
    /// The name of the worktree its folder is in, when it is in one.
    pub(in crate::workspace) worktree: Option<&'a str>,
    /// The agent and the model that did most of it, in one line (`model_line::line`): the agent alone where no model is known.
    pub(in crate::workspace) agent: Option<&'a str>,
    pub(in crate::workspace) kept: Kept,
}

/// The lines of the card, in the order they are read: the folder, the computer, the worktree (only for a session that was in one), the agent with its model
/// (only when there is a word to say) and where Cursio had it from. A line is never longer than a card keeps of a line.
pub(in crate::workspace) fn rows(facts: &Facts<'_>) -> Vec<String> {
    let mut rows = Vec::with_capacity(5);
    rows.push(tr_f!("In {folder}", folder = graphemes::middle(facts.folder, most(tr_f!("In {folder}", folder = "")))));
    rows.push(crate::this_computer::on(&graphemes::middle(facts.computer, most(tr_f!("On {name}", name = "")))));
    if let Some(name) = facts.worktree.filter(|name| !name.is_empty()) {
        let room = most(tr_f!("In the worktree {name}", name = ""));
        rows.push(tr_f!("In the worktree {name}", name = graphemes::middle(name, room)));
    }
    if let Some(agent) = facts.agent.filter(|agent| !agent.is_empty()) {
        rows.push(graphemes::middle(agent, TIP_LINE_CHARS));
    }
    rows.push(
        match facts.kept {
            Kept::Files => tr!("Kept by the agent in its own files"),
            Kept::Asked => tr!("Told by the agent when asked"),
        }
        .to_string(),
    );
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> Facts<'static> {
        Facts { folder: "~/work/api", computer: "This Mac", worktree: None, agent: Some("Claude Code, Sonnet 5.5"), kept: Kept::Files }
    }

    /// The last line of the card, which says where Cursio had the session from, for one of the two ways. The words of it are the window's: what is tried here is which line it is, and that
    /// the two ways do not say the same.
    fn kept_line(kept: Kept) -> String {
        rows(&Facts { kept, ..facts() }).pop().expect("the card always ends with where the session was read from")
    }

    #[test]
    fn the_card_lists_the_folder_the_computer_the_agent_with_its_model_and_where_it_was_read_from() {
        let rows = rows(&facts());
        assert_eq!(rows.len(), 4, "a session that was in no worktree has no line for one: {rows:?}");
        assert!(rows[0].contains("~/work/api"), "the folder first: {rows:?}");
        // Mended to the new fact: this Mac is said as a sentence says it (`On this Mac`), not as the name of a list put after `On`.
        assert!(rows[1].contains("this Mac"), "then the computer: {rows:?}");
        assert_eq!(rows[2], "Claude Code, Sonnet 5.5", "the agent's own words, with the model, as `model_line` gives them");
        assert_eq!(rows[3], kept_line(Kept::Files), "and where it was read from, last");
    }

    #[test]
    fn the_line_of_the_computer_says_this_mac_as_a_sentence_does_in_every_language_and_a_named_one_by_its_name() {
        let line = |computer: &str| rows(&Facts { computer, ..facts() })[1].clone();
        assert_eq!((line("This Mac").as_str(), line("devbox").as_str()), ("On this Mac", "On devbox"));
        let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
        assert_eq!((line(crate::this_computer::in_a_list()).as_str(), line("devbox").as_str()), ("На этом Mac", "На devbox"));
    }

    #[test]
    fn a_session_in_a_worktree_says_which_between_the_computer_and_the_agent() {
        let rows = rows(&Facts { worktree: Some("fix-loader"), ..facts() });
        assert_eq!(rows.len(), 5, "{rows:?}");
        assert!(rows[2].contains("fix-loader"), "{rows:?}");
        assert_eq!(rows[3], "Claude Code, Sonnet 5.5");
    }

    #[test]
    fn a_file_that_was_read_and_an_agent_that_was_asked_are_said_differently_and_a_missing_agent_or_worktree_leaves_no_empty_line() {
        assert_ne!(kept_line(Kept::Files), kept_line(Kept::Asked), "two ways of knowing a session are two lines");
        let rows = rows(&Facts { kept: Kept::Asked, agent: None, worktree: Some(""), ..facts() });
        assert_eq!(rows.len(), 3, "the folder, the computer and where it came from: {rows:?}");
        assert_eq!(rows[2], kept_line(Kept::Asked));
        assert!(rows.iter().all(|row| !row.trim().is_empty()), "{rows:?}");
        let rows = super::rows(&Facts { agent: Some(""), ..facts() });
        assert_eq!(rows.len(), 3, "an agent with no words has no line: {rows:?}");
    }

    #[test]
    fn a_long_folder_or_name_loses_its_middle_and_no_line_is_longer_than_a_card_keeps_of_a_line() {
        let folder = "~/projects/a-very-long-name-of-a-company/clients/the-new-api-server/crates/loader";
        let computer = "The workstation of the whole design team in the old building";
        let worktree = "fix-the-loader-so-that-it-reads-every-session-file-again";
        let agent = "Claude Code, a model whose name runs on and on and on and on";
        let rows = rows(&Facts { folder, computer, worktree: Some(worktree), agent: Some(agent), kept: Kept::Files });
        assert_eq!(rows.len(), 5);
        for row in &rows {
            assert!(row.chars().count() <= TIP_LINE_CHARS, "{} letters in {row:?}", row.chars().count());
        }
        assert!(rows[0].contains("~/projects/") && rows[0].ends_with("/loader"), "the folder keeps both ends: {}", rows[0]);
        assert!(rows[0].contains('\u{2026}'), "and a mark where the middle went: {}", rows[0]);
    }

    #[test]
    fn in_russian_too_no_line_is_longer_than_a_card_keeps_of_a_line_and_a_long_name_keeps_its_end() {
        let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
        let folder = "~/projects/a-very-long-name-of-a-company/clients/the-new-api-server/crates/loader";
        let computer = "The workstation of the whole design team in the old building";
        let worktree = "fix-the-loader-so-that-it-reads-every-session-file-again";
        let rows = rows(&Facts { folder, computer, worktree: Some(worktree), ..facts() });
        for row in &rows {
            assert!(row.chars().count() <= TIP_LINE_CHARS, "{} letters in {row:?}", row.chars().count());
        }
        assert!(rows[2].ends_with("-again"), "the worktree keeps how its name ends: {}", rows[2]);
    }
}
