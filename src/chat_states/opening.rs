//! What the page of a Thread that is being opened says and offers, for a wait of a given age: one calm state in the place of a tile, a spinner, a title, a counter and bars.
//!
//! The page is ONE block: the bars of the rows that are coming, and one dim line under them. This is the table of when each line is said, as arithmetic of a duration: it reads no clock
//! (whoever draws is told how old the wait is, `Terminal::start_age`) and draws nothing, so that a test can walk it with a clock of its own. `States::loading` draws what it says and decides
//! nothing of its own.
//!
//! - the first `quiet_start::LOADING_AFTER` (400 ms): nothing, so that a session that comes at once shows no page at all;
//! - from there: `Opening Claude Code…`, or `Loading 12 of 340 messages` once rows have come;
//! - from `wait_ladder::STILL_AT` (10 s): `Still opening Claude Code…`, with no count of seconds yet;
//! - from `wait_ladder::WAYS_AT` (30 s): the seconds, and with them the ways out of a session that is slow to open (`Try again`, and `Open in Terminal` where the agent has a screen). A count of
//!   seconds is shown only where there is something to do about a long wait.
//!
//! A session that another program holds is no wait but a problem: it has its own card from the first moment, and is not in this table.

use crate::thread_states::{loading_words_for, opening_words, still_opening_words};
use crate::wait_ladder::{Wait, Way, wait_ladder};
use std::time::Duration;

/// The one line under the bars.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Line {
    /// The agent is being opened for a session that has no rows yet.
    Opening,
    /// The same, for a wait that has gone on (`wait_ladder::STILL_AT`).
    Still,
    /// The same with the whole seconds that it has gone on, from `wait_ladder::WAYS_AT`.
    StillFor(u64),
    /// Rows have come: how many, and how many there are when the agent said it; with the seconds from `wait_ladder::WAYS_AT`.
    Rows { loaded: usize, total: Option<u64>, secs: Option<u64> },
}

impl Line {
    /// The words of the line for the agent `who` (the window's own, in its language).
    pub(super) fn words(self, who: &str) -> String {
        match self {
            Line::Opening => opening_words(who),
            Line::Still => still_opening_words(who, None),
            Line::StillFor(secs) => still_opening_words(who, Some(secs)),
            Line::Rows { loaded, total, secs } => {
                let counted = loading_words_for(who, None, None, loaded, total);
                match secs {
                    Some(secs) => format!("{counted} \u{b7} {}", crate::elapsed::took_secs(secs)),
                    None => counted,
                }
            }
        }
    }
}

/// What the page shows for a wait of one age.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Page {
    /// The one line under the bars.
    pub line: Line,
    /// The ways out that stand under it: none before `wait_ladder::WAYS_AT`.
    pub ways: &'static [Way],
}

impl Page {
    /// The ways that stand under the line for an agent that has a screen of its own to go to (`screen`) or has none: `Open in Terminal` is no way out of the wait of an agent that has nowhere to
    /// send a person (dsh without the profile of its screen, or on another Computer), as it is not on the card of a session that cannot be shown. `Try again` is a way of every agent.
    pub(super) fn doors(&self, screen: bool) -> Vec<Way> {
        self.ways.iter().copied().filter(|way| screen || *way != Way::OpenInTerminal).collect()
    }
}

/// What the page of a session that is asked for shows when the wait is `age` old, or none while the quiet of the open is on (`quiet_start::loading_young_for`: `kept` is whether this run
/// has it, `starting` whether the agent is on its way up). `loaded` rows have come, of `total` where the agent said how many.
pub(super) fn page_at(age: Duration, kept: bool, starting: bool, loaded: usize, total: Option<u64>) -> Option<Page> {
    if crate::quiet_start::loading_young_for(kept, starting, age) {
        return None;
    }
    let rung = wait_ladder(Wait::Loading, age);
    let secs = (!rung.ways.is_empty()).then(|| age.as_secs());
    let line = match (loaded, secs) {
        (0, Some(secs)) => Line::StillFor(secs),
        (0, None) if rung.still.is_some() => Line::Still,
        (0, None) => Line::Opening,
        (loaded, secs) => Line::Rows { loaded, total, secs },
    };
    Some(Page { line, ways: rung.ways })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quiet_start::LOADING_AFTER;
    use crate::wait_ladder::{STILL_AT, WAYS_AT};

    const MS: Duration = Duration::from_millis(1);
    const SECOND: Duration = Duration::from_secs(1);
    const WAYS: &[Way] = &[Way::TryAgain, Way::OpenInTerminal];

    /// When each line is said: the age of the wait (a clock of the test's own, stepped by hand) and what has come, against what shows. The same table for a session that has no rows and for one
    /// that has some; nothing in it is a word, a size or a gap.
    #[test]
    fn what_the_page_shows_is_one_table_of_the_age_of_the_wait() {
        let none = None;
        let rows = |loaded: usize, total: Option<u64>, secs: Option<u64>| Some(Page { line: Line::Rows { loaded, total, secs }, ways: if secs.is_some() { WAYS } else { &[] } });
        let page = |line: Line, ways: &'static [Way]| Some(Page { line, ways });
        // (age, rows come, total, what shows) for a run that keeps the quiet, with the agent on its way up.
        let table: Vec<(Duration, usize, Option<u64>, Option<Page>)> = vec![
            (Duration::ZERO, 0, none, None),
            (LOADING_AFTER - MS, 0, none, None),
            (LOADING_AFTER, 0, none, page(Line::Opening, &[])),
            (3 * SECOND, 0, none, page(Line::Opening, &[])),
            (STILL_AT - MS, 0, none, page(Line::Opening, &[])),
            (STILL_AT, 0, none, page(Line::Still, &[])),
            (WAYS_AT - MS, 0, none, page(Line::Still, &[])),
            (WAYS_AT, 0, none, page(Line::StillFor(30), WAYS)),
            (WAYS_AT + 4 * SECOND + 600 * MS, 0, none, page(Line::StillFor(34), WAYS)),
            (3600 * SECOND, 0, none, page(Line::StillFor(3600), WAYS)),
            // Rows that have come are the line, at any age past the quiet; the seconds wait for the ways, as they do for the line that has no rows.
            (Duration::ZERO, 12, Some(340), None),
            (LOADING_AFTER, 12, Some(340), rows(12, Some(340), None)),
            (STILL_AT, 12, none, rows(12, none, None)),
            (WAYS_AT - MS, 12, Some(340), rows(12, Some(340), None)),
            (WAYS_AT, 340, Some(340), rows(340, Some(340), Some(30))),
        ];
        for (age, loaded, total, shown) in table {
            assert_eq!(page_at(age, true, true, loaded, total), shown, "a wait of {age:?} with {loaded} rows of {total:?}");
        }
    }

    /// Where the quiet is not kept (a scripted run, a unit test) the page is drawn from the first frame; and an agent that is not on its way up has no start to be quiet about.
    #[test]
    fn the_quiet_is_the_only_thing_that_holds_the_page_back() {
        assert_eq!(page_at(Duration::ZERO, false, true, 0, None).map(|page| page.line), Some(Line::Opening), "no quiet in this run");
        assert_eq!(page_at(Duration::ZERO, true, false, 0, None).map(|page| page.line), Some(Line::Opening), "the agent is not starting: nothing to be quiet about");
        assert_eq!(page_at(Duration::ZERO, true, true, 0, None), None);
    }

    /// The ways of a long wait are the ladder's own for a session that loads, and a count of seconds never stands without them.
    #[test]
    fn a_count_of_seconds_never_stands_without_a_way_out_beside_it() {
        for ms in (0..130_000).step_by(250) {
            let page = page_at(Duration::from_millis(ms), true, true, 0, None);
            let Some(page) = page else { continue };
            let counted = matches!(page.line, Line::StillFor(_) | Line::Rows { secs: Some(_), .. });
            assert_eq!(counted, !page.ways.is_empty(), "at {ms} ms the seconds and the ways come together: {page:?}");
        }
    }

    /// `Open in Terminal` is a way only where the agent has a screen to go to, `Try again` is a way of every agent, and before its time neither is.
    #[test]
    fn the_terminal_is_no_way_out_of_the_wait_of_an_agent_that_has_no_screen() {
        let late = page_at(WAYS_AT, true, true, 0, None).expect("a page");
        assert_eq!(late.doors(true), vec![Way::TryAgain, Way::OpenInTerminal]);
        assert_eq!(late.doors(false), vec![Way::TryAgain]);
        let young = page_at(WAYS_AT - MS, true, true, 0, None).expect("a page");
        assert!(young.doors(true).is_empty() && young.doors(false).is_empty());
    }
}
