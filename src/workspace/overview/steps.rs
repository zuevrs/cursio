//! What a card says of the time and of the work of its agent, as plain functions: the last few steps it took (kept as a
//! ring of four, fed from what the hooks and the conversations already tell), how long ago each was, and the words of the
//! foot of a card (`Waiting for 4m`). The window only asks and lays out.

use crate::rail;
use std::collections::VecDeque;
use std::time::Instant;

/// How many steps a tab keeps and the grown card shows.
pub(in crate::workspace) const KEPT: usize = 4;
/// The most letters one step is kept with: the card shows it on one line and cuts it where the room ends.
const MOST_LETTERS: usize = 80;

/// The last steps an agent took, oldest first, each with the moment this window saw it. Four at most, so that a tab that has
/// worked all day keeps no more than a tab that has just begun.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::workspace) struct Steps {
    kept: VecDeque<(Instant, String)>,
}

impl Steps {
    /// Notes a step, in plain words on one line. What says what the last step said is the same step and is not noted again;
    /// what is only blanks is no step. Whether it was noted.
    pub(in crate::workspace) fn note(&mut self, text: &str, now: Instant) -> bool {
        let words = one_line(text);
        if words.is_empty() || self.kept.back().is_some_and(|(_, last)| *last == words) {
            return false;
        }
        if self.kept.len() == KEPT {
            self.kept.pop_front();
        }
        self.kept.push_back((now, words));
        true
    }

    /// The steps, oldest first.
    pub(in crate::workspace) fn list(&self) -> impl Iterator<Item = (&Instant, &str)> {
        self.kept.iter().map(|(when, text)| (when, text.as_str()))
    }

    pub(in crate::workspace) fn is_empty(&self) -> bool {
        self.kept.is_empty()
    }

    /// The newest step.
    #[cfg(test)]
    pub(in crate::workspace) fn last(&self) -> Option<&str> {
        self.kept.back().map(|(_, text)| text.as_str())
    }
}

/// The first line of what was said, the blanks in it made single and the whole cut to what a card has room for.
fn one_line(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("");
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= MOST_LETTERS {
        return line;
    }
    let mut cut = crate::graphemes::head(&line, MOST_LETTERS - 1).to_string();
    cut.push('\u{2026}');
    cut
}

/// What a card or a hover says of how long an agent has been as it is, beside the glyph: the one place that decides it, for the
/// Board. `look` is how the run stands and is never softened for what the person has seen: a run that failed
/// says `Stopped just now` in every column, in the first before it is looked at and in Review or Done after, since `Done` is what a
/// run that went well says. The first column is also where an agent that ended while nobody looked stands, and that one is not waiting
/// for anything: it says `Done` and how long ago, with the same word in the three trays that can hold it (the tray says why the card
/// stands there, the foot how the agent stands: S3-6, the foot said `finished` where the Sessions list said `Done`). An agent that has said nothing (`Look::Idle`: no turn behind it) has finished nothing and is `Idle`, not `Done`. None
/// when nothing is known of how long (a shell in a tab has no agent to ask).
pub(in crate::workspace) fn foot_words(column: super::Column, look: Option<rail::Look>, secs: Option<u64>) -> Option<String> {
    use super::Column;
    use crate::elapsed::{ago, span};
    let secs = secs?;
    Some(match (column, look) {
        (_, Some(rail::Look::Error)) => tr_f!("Stopped {}", ago(secs)),
        (Column::NeedsInput, Some(rail::Look::Waiting)) => tr_f!("Waiting for {}", span(secs)),
        // An agent at work says so in whatever tray its card stands in (a pane that rang puts it in the first, with what wants a look): it
        // is not `Done`, which is what the last arm says.
        (Column::Working, _) | (_, Some(rail::Look::Working)) => tr_f!("{} for {}", rail::Look::Working.word(), span(secs)),
        // Under a minute there is nothing to say of how long (as the tip of a tab in the rail has it): the word alone.
        (_, Some(rail::Look::Idle)) if secs < 60 => rail::Look::Idle.word().to_string(),
        (_, Some(rail::Look::Idle)) => tr_f!("{} for {}", rail::Look::Idle.word(), span(secs)),
        (Column::NeedsInput | Column::ReviewReady | Column::IdleDone, _) => format!("{} {}", rail::Look::Done.word(), ago(secs)),
    })
}

/// `words`, the foot of a card, with how far the plan of its agent has come after them (`Working for 4m · Plan 3/7`), where the agent is a Thread
/// with a plan at work (`rail::Agent::plan`: steps done, steps in all). It is the chip's own `Plan 3/7` (`chat::Progress::words`), in one place
/// more. A card with no plan, and the card of an agent in a terminal, which has none to count, say what they said; a foot with no words has none
/// to add a plan to.
pub(in crate::workspace) fn foot_with_plan(words: String, plan: Option<(usize, usize)>) -> String {
    match plan {
        Some((done, of)) if !words.is_empty() => tr_f!("{words} \u{b7} Plan {done}/{of}", words = words, done = done, of = of),
        _ => words,
    }
}

/// What a card or a row says in place of the state's word for a helper at work that has shown nothing for `minutes` whole minutes (the server
/// says it from 15, `server_quiet`): `Quiet 15 min`. It says only what is known. A script that shortened the limit sees `Quiet` for none.
pub(in crate::workspace) fn quiet_words(minutes: u64) -> String {
    if minutes == 0 { tr!("Quiet").to_string() } else { tr_f!("Quiet {minutes} min", minutes = minutes) } // words-allow: the owner's own words, `Quiet 15 min`: whole minutes of silence the server measured, not an `elapsed` span
}

/// What a card or a row says in place of the state's word for a helper whose Worktree changed a file that another helper's did too (the server
/// says who, `server_overlap`): `Same file as tester`. It says only what is known; the first path is in the card's detail (`same_file_detail`).
/// A name of a helper is cut at a whole grapheme.
pub(in crate::workspace) fn same_file_words(name: &str) -> String {
    const MOST: usize = 24;
    let one: String = name.trim().chars().map(|letter| if letter.is_control() { ' ' } else { letter }).collect();
    let head = crate::graphemes::head(&one, MOST);
    let cut = if head.len() < one.len() { "\u{2026}" } else { "" };
    tr_f!("Same file as {head}{cut}", head = head, cut = cut)
}

/// The line of a grown card that says which file: `Both changed src/x.rs`, the path from its end when it is long.
pub(in crate::workspace) fn same_file_detail(path: &str) -> String {
    const MOST: usize = 60;
    let one: String = path.chars().map(|letter| if letter.is_control() { '?' } else { letter }).collect();
    let tail = crate::graphemes::tail(&one, MOST);
    let cut = if tail.len() < one.len() { "\u{2026}" } else { "" };
    tr_f!("Both changed {cut}{tail}", cut = cut, tail = tail)
}

/// The word that a card of a family says at the end of its title for how its own agent stands, because its tray is its family's and not
/// its own: the five words that every list of agents uses (`activity::state_word`: `Needs you`, `Working`, `Failed`, `Done`, `Idle`). `look`
/// is what the panes of the tab make of it (what asks, failed or works: `Stand::look`) and `rest` how the agent of its front pane stands
/// when none of those is so (it finished, or has said nothing); a tab with no agent at all is idle. Where `foot_words` says how long, this
/// says only how, so that a tray that holds a whole family can be read card by card.
pub(in crate::workspace) fn state_word(look: Option<rail::Look>, rest: Option<rail::Look>) -> &'static str {
    look.or(rest).unwrap_or(rail::Look::Idle).word()
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod plan_foot_tests;
#[cfg(test)]
mod tests {
    use super::super::Column;
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_ring_keeps_the_last_four_steps_oldest_first() {
        let start = Instant::now();
        let mut steps = Steps::default();
        for (n, word) in ["Read a.rs", "Edited a.rs", "Ran cargo test", "Edited b.rs", "Ran cargo clippy"].into_iter().enumerate() {
            assert!(steps.note(word, start + Duration::from_secs(n as u64)));
        }
        let kept: Vec<&str> = steps.list().map(|(_, text)| text).collect();
        assert_eq!(kept, ["Edited a.rs", "Ran cargo test", "Edited b.rs", "Ran cargo clippy"]);
        assert_eq!(steps.last(), Some("Ran cargo clippy"));
    }

    #[test]
    fn a_step_that_says_what_the_last_said_is_one_step_and_blanks_are_none() {
        let now = Instant::now();
        let mut steps = Steps::default();
        assert!(!steps.note("   \n  ", now));
        assert!(steps.note("Ran  cargo\ttest", now));
        assert!(!steps.note("Ran cargo test", now));
        assert!(steps.note("Edited lib.rs", now));
        assert!(steps.note("Ran cargo test", now), "the same words after others are a step again");
        assert_eq!(steps.list().count(), 3);
        assert!(!steps.is_empty());
    }

    #[test]
    fn a_step_is_one_line_cut_to_what_a_card_has_room_for() {
        let now = Instant::now();
        let mut steps = Steps::default();
        steps.note("first line\nsecond line", now);
        assert_eq!(steps.last(), Some("first line"));
        let long = "x".repeat(300);
        steps.note(&long, now);
        let last = steps.last().unwrap();
        assert_eq!(last.chars().count(), MOST_LETTERS);
        assert!(last.ends_with('\u{2026}'));
        // Not a letter is split in the middle: words in other scripts are cut at a letter.
        let russian = "\u{43f}\u{43e}\u{447}\u{438}\u{43d}\u{438} ".repeat(40);
        steps.note(&russian, now);
        assert!(steps.last().unwrap().chars().count() <= MOST_LETTERS);
    }

    #[test]
    fn the_foot_says_what_the_column_does_not() {
        use rail::Look;
        // MENDED to the new fact (sentence case, as `Working for` and `Done` are): the two foot lines that began with a small letter begin with a capital.
        assert_eq!(foot_words(Column::NeedsInput, Some(Look::Waiting), Some(240)).as_deref(), Some("Waiting for 4m"));
        assert_eq!(foot_words(Column::NeedsInput, Some(Look::Error), Some(240)).as_deref(), Some("Stopped 4m ago"));
        assert_eq!(
            foot_words(Column::NeedsInput, None, Some(2)).as_deref(),
            // S3-6: the one word for an agent that ended its turn well is `Done` (it said `finished`), the age after it.
            Some("Done just now"),
            "an agent that ended while nobody looked stands in the first column, and it is not waiting for anything"
        );
        // MENDED to the new fact (the one way to say Working): an agent at work is `Working` on the Board as in every list of agents (`words_running`: an agent works, a process runs), and said `running`.
        assert_eq!(foot_words(Column::Working, Some(Look::Working), Some(20)).as_deref(), Some("Working for 20s"));
        assert_eq!(foot_words(Column::ReviewReady, None, Some(7200)).as_deref(), Some("Done 2h ago"));
        assert_eq!(foot_words(Column::IdleDone, None, None), None);
    }

    #[test]
    fn the_foot_says_done_with_the_word_of_every_list_of_agents_and_idle_for_an_agent_that_has_finished_nothing() {
        use rail::Look;
        // The word is the one table's (`Look::word`), so the foot and the Sessions list cannot drift apart again.
        for column in [Column::NeedsInput, Column::ReviewReady, Column::IdleDone] {
            let words = foot_words(column, Some(Look::Done), Some(300)).unwrap();
            assert_eq!(words, format!("{} 5m ago", Look::Done.word()), "{}", column.label());
            assert!(!words.contains("finished"), "{words}");
        }
        // An agent that has said nothing has no turn behind it: it is not `Done`, in whatever tray its card stands, and it says for how
        // long it has been so, as `waiting for` does, once that is a minute or more (the tip of a tab in the rail says no seconds either).
        for column in [Column::NeedsInput, Column::ReviewReady, Column::IdleDone] {
            assert_eq!(foot_words(column, Some(Look::Idle), Some(300)).as_deref(), Some("Idle for 5m"), "{}", column.label());
            assert_eq!(foot_words(column, Some(Look::Idle), Some(2)).as_deref(), Some("Idle"), "{}", column.label());
        }
        assert_eq!(foot_words(Column::IdleDone, Some(Look::Idle), None), None, "a card with no agent to ask has none");
    }

    /// The inputs of the card of the Board, which has a foot: the column the tab lies in and the look its card stands in (`Stand::look`,
    /// which a failure keeps whether or not it was seen).
    #[test]
    fn a_run_that_failed_says_stopped_in_every_column_before_and_after_it_was_seen() {
        use rail::Look::{Done, Error, Waiting, Working};
        // MENDED to the new fact: `Stopped` and `Waiting for` begin with a capital, as every other line of the foot does.
        let table = [
            ("board, failed and not seen (first column)", Column::NeedsInput, Some(Error), Some(2), Some("Stopped just now")),
            ("board, failed and seen (changes to look over)", Column::ReviewReady, Some(Error), Some(2), Some("Stopped just now")),
            ("board, failed and seen (nothing left to look over)", Column::IdleDone, Some(Error), Some(125), Some("Stopped 2m ago")),
            ("board, failed and seen, hours later", Column::ReviewReady, Some(Error), Some(7200), Some("Stopped 2h ago")),
            // The views say one word, `Done`, for an agent that ended well (S3-6; they said `finished`).
            ("board, asks", Column::NeedsInput, Some(Waiting), Some(2), Some("Waiting for 2s")),
            ("board, ended well and not seen", Column::NeedsInput, Some(Done), Some(2), Some("Done just now")),
            ("board, at work", Column::Working, Some(Working), Some(2), Some("Working for 2s")),
            ("board, at work and a pane of it rang (first column)", Column::NeedsInput, Some(Working), Some(2), Some("Working for 2s")),
            ("board, ended well and seen", Column::ReviewReady, None, Some(2), Some("Done just now")),
            ("board, done", Column::IdleDone, None, Some(2), Some("Done just now")),
            ("board, a shell has no agent to ask", Column::IdleDone, None, None, None),
            ("board, a failure that nobody can tell the age of", Column::NeedsInput, Some(Error), None, None),
        ];
        for (view, column, look, secs, words) in table {
            assert_eq!(foot_words(column, look, secs).as_deref(), words, "{view}");
        }
    }
}
