//! What the page of a Thread that is being opened says and offers, for a wait of a given age: one calm state in the place of a tile, bars, a title and a counter: one small spinner, and under it
//! one dim line and one door.
//!
//! The page is ONE block. A session that opens is a START, and it climbs the rungs of the line of a new Thread's start (`wait_ladder`), so that the one wait has one clock wherever it is drawn. This
//! is the table of when each part is said, as arithmetic of a duration: it reads no clock (whoever draws is told how old the wait is, `Terminal::start_age`) and draws nothing, so that a test can
//! walk it with a clock of its own. `States::loading` draws what it says and decides nothing of its own.
//!
//! - the first `quiet_start::LOADING_AFTER` (400 ms): nothing, so that a session that comes at once shows no page at all;
//! - from there: the spinner alone;
//! - from `wait_ladder::SAYS_AT` (3 s): `Opening Claude Code…`, or `Loading 12 of 340 messages` once rows have come;
//! - from the count of a start (`wait_ladder::COUNT_AT`, 6 s; the first second for an agent whose first start is a minute long): the seconds, as the line of a start says them;
//! - from `wait_ladder::DOOR_AT` (10 s): the one door, `Stop waiting`.
//!
//! A session that another program holds is no wait but a problem: it has its own card from the first moment, and is not in this table.

use crate::thread_states::{loading_words_for, opening_words};
use crate::wait_ladder::{SAYS_AT, Wait, Way, wait_ladder};
use std::time::Duration;

/// The one line under the spinner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Line {
    /// The agent is being opened for a session that has no rows yet; with the whole seconds that it has gone on, from the count of a start.
    Opening { secs: Option<u64> },
    /// Rows have come: how many, and how many there are when the agent said it; with the seconds from the count of a start.
    Rows { loaded: usize, total: Option<u64>, secs: Option<u64> },
}

impl Line {
    /// The words of the line for the agent `who` (the window's own, in its language). The seconds follow as the line of a start says them (`Opening Claude Code… 7s`), and a count of rows
    /// takes them after a point, as the line of a turn does (`Loading 12 of 340 messages · 7s`).
    pub(super) fn words(self, who: &str) -> String {
        match self {
            Line::Opening { secs } => {
                let words = opening_words(who);
                match secs {
                    Some(secs) => format!("{words} {}", crate::elapsed::took_secs(secs)),
                    None => words,
                }
            }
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
    /// The one line under the spinner: none while the spinner stands alone.
    pub line: Option<Line>,
    /// The ways out that stand under the line: none before `wait_ladder::DOOR_AT`.
    pub ways: &'static [Way],
}

/// What the page of a session that is asked for shows when the wait is `age` old, or none while the quiet of the open is on (`quiet_start::loading_young_for`: `kept` is whether this run
/// has it, `starting` whether the agent is on its way up). `up` is whether the program that a press of the door is told to is up (`Terminal::program_is_up`): a page that is drawn before the
/// program has said a word has no door, for a press would be typed into the shell. `loaded` rows have come, of `total` where the agent said how many. `count_from` is the age from which this
/// agent's start says its seconds (`chat_ui::count_from_for`): the first words never come later than it.
pub(super) fn page_at(age: Duration, kept: bool, starting: bool, up: bool, loaded: usize, total: Option<u64>, count_from: Duration) -> Option<Page> {
    if crate::quiet_start::loading_young_for(kept, starting, age) {
        return None;
    }
    let secs = (age >= count_from).then_some(age.as_secs());
    let says = age >= SAYS_AT.min(count_from);
    let line = says.then_some(match loaded {
        0 => Line::Opening { secs },
        loaded => Line::Rows { loaded, total, secs },
    });
    let ways = if up { wait_ladder(Wait::Loading, age).ways } else { &[] };
    Some(Page { line, ways })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quiet_start::LOADING_AFTER;
    use crate::wait_ladder::{COUNT_AT, DOOR_AT};

    const MS: Duration = Duration::from_millis(1);
    const SECOND: Duration = Duration::from_secs(1);
    /// The first second of the count of an agent whose first start is a minute long (`chat_ui::cards::LONG_COUNT_FROM`).
    const LONG: Duration = SECOND;
    /// The one door of the page (mended to the new fact: it is the way that gives a start up, `StopWaiting`, where it was the `Stop` of the ladder).
    const DOOR: &[Way] = &[Way::StopWaiting];

    /// When each part is said: the age of the wait (a clock of the test's own, stepped by hand) and what has come, against what shows. The same table for a session that has no rows and for one
    /// that has some; nothing in it is a word, a size or a gap.
    #[test]
    fn what_the_page_shows_is_one_table_of_the_age_of_the_wait() {
        let none = None;
        let opening = |secs: Option<u64>| Some(Line::Opening { secs });
        let rows = |loaded: usize, total: Option<u64>, secs: Option<u64>| Some(Line::Rows { loaded, total, secs });
        let page = |line: Option<Line>, ways: &'static [Way]| Some(Page { line, ways });
        // (age, rows come, total, what shows) for a run that keeps the quiet, with the agent on its way up and the ordinary count of six seconds.
        let table: Vec<(Duration, usize, Option<u64>, Option<Page>)> = vec![
            (Duration::ZERO, 0, none, None),
            (LOADING_AFTER - MS, 0, none, None),
            // The spinner stands alone from the end of the quiet to the third second.
            (LOADING_AFTER, 0, none, page(None, &[])),
            (SAYS_AT - MS, 0, none, page(None, &[])),
            (SAYS_AT, 0, none, page(opening(None), &[])),
            (COUNT_AT - MS, 0, none, page(opening(None), &[])),
            (COUNT_AT, 0, none, page(opening(Some(6)), &[])),
            (DOOR_AT - MS, 0, none, page(opening(Some(9)), &[])),
            (DOOR_AT, 0, none, page(opening(Some(10)), DOOR)),
            (DOOR_AT + 4 * SECOND + 600 * MS, 0, none, page(opening(Some(14)), DOOR)),
            (3600 * SECOND, 0, none, page(opening(Some(3600)), DOOR)),
            // Rows that have come are the line, at any age from the third second; the seconds and the door are the ones that the line without rows has.
            (Duration::ZERO, 12, Some(340), None),
            (LOADING_AFTER, 12, Some(340), page(None, &[])),
            (SAYS_AT - MS, 12, Some(340), page(None, &[])),
            (SAYS_AT, 12, Some(340), page(rows(12, Some(340), None), &[])),
            (COUNT_AT, 12, none, page(rows(12, none, Some(6)), &[])),
            (DOOR_AT - MS, 12, Some(340), page(rows(12, Some(340), Some(9)), &[])),
            (DOOR_AT, 340, Some(340), page(rows(340, Some(340), Some(10)), DOOR)),
        ];
        for (age, loaded, total, shown) in table {
            assert_eq!(page_at(age, true, true, true, loaded, total, COUNT_AT), shown, "a wait of {age:?} with {loaded} rows of {total:?}");
        }
    }

    /// An agent whose first start is a minute long has its count from the first second, as the line of its start has it, and its first words come with it and not after: the person is
    /// shown from the beginning that the seconds are being counted and the open is not stuck. Its door is the same as every agent's.
    #[test]
    fn an_agent_whose_first_start_is_long_counts_from_its_first_second_and_has_the_same_door() {
        let at = |age: Duration| page_at(age, true, true, true, 0, None, LONG).expect("a page");
        assert_eq!(at(LOADING_AFTER).line, None, "the quiet is the same");
        assert_eq!(at(LONG - MS).line, None, "and the spinner stands alone until the count");
        assert_eq!(at(LONG).line, Some(Line::Opening { secs: Some(1) }), "the words come with the count");
        assert_eq!(at(DOOR_AT - MS).ways, &[] as &[Way]);
        assert_eq!(at(DOOR_AT).ways, DOOR);
    }

    /// Where the quiet is not kept (a scripted run, a unit test) the page is drawn from the first frame; and an agent that is not on its way up has no start to be quiet about.
    #[test]
    fn the_quiet_is_the_only_thing_that_holds_the_page_back() {
        assert_eq!(page_at(Duration::ZERO, false, true, true, 0, None, COUNT_AT), Some(Page { line: None, ways: &[] }), "no quiet in this run: the spinner is there from the first frame");
        assert!(page_at(Duration::ZERO, true, false, true, 0, None, COUNT_AT).is_some(), "the agent is not starting: nothing to be quiet about");
        assert_eq!(page_at(Duration::ZERO, true, true, true, 0, None, COUNT_AT), None);
    }

    /// A page that is drawn before the program has said a word (the pane of a Thread is drawn from its first frame, `Terminal::thread_at_once`) has the same words and seconds and no door at any age: a press of
    /// `Stop waiting` would be typed into the shell that is starting the program.
    #[test]
    fn a_page_drawn_before_the_program_is_up_has_no_door_at_any_age_and_the_same_words() {
        for ms in (0..130_000).step_by(250) {
            let age = Duration::from_millis(ms);
            let before = page_at(age, true, true, false, 0, None, COUNT_AT);
            let after = page_at(age, true, true, true, 0, None, COUNT_AT);
            assert_eq!(before.map(|page| page.line), after.map(|page| page.line), "at {ms} ms the words are the same, door or none");
            assert!(before.is_none_or(|page| page.ways.is_empty()), "at {ms} ms: nothing offers a press to the shell");
        }
    }

    /// The point of the page: the door never stands without the words and the seconds beside it, so that a person who is offered `Stop waiting` can see how long the wait was, at every age and
    /// for a count that begins at the first second as well as for one that begins at the sixth.
    #[test]
    fn the_door_never_stands_without_the_words_and_the_seconds_of_the_wait() {
        for count_from in [COUNT_AT, LONG] {
            for ms in (0..130_000).step_by(250) {
                let Some(page) = page_at(Duration::from_millis(ms), true, true, true, 0, None, count_from) else { continue };
                if page.ways.is_empty() {
                    continue;
                }
                assert!(matches!(page.line, Some(Line::Opening { secs: Some(_) })), "at {ms} ms the door has its seconds beside it: {page:?}");
            }
        }
    }

    /// A stand-in agent that never answers, walked through the whole line on a clock that the test steps by hand: what the person is shown at the ages that matter, and that one door stands
    /// from the tenth second to the last, the one that ends the wait (`chat::Input::StopWaiting`, which the engine already ends a start by in `Phase::Init` and `Phase::Session`).
    #[test]
    fn an_agent_that_never_answers_is_shown_a_spinner_then_words_then_seconds_then_the_door_and_never_a_blank_page() {
        let mut shown = Vec::new();
        for secs in [0u64, 1, 2, 3, 5, 6, 9, 10, 30, 120, 600, 3600] {
            let page = page_at(Duration::from_secs(secs), true, true, true, 0, None, COUNT_AT);
            shown.push((secs, page.map(|page| (page.line.is_some(), matches!(page.line, Some(Line::Opening { secs: Some(_) })), !page.ways.is_empty()))));
        }
        // (age, (words, seconds, door)): at 0 s the quiet of the open is on and nothing shows; every later age of this walk is past it.
        let expected = [
            (0, None),
            (1, Some((false, false, false))),
            (2, Some((false, false, false))),
            (3, Some((true, false, false))),
            (5, Some((true, false, false))),
            (6, Some((true, true, false))),
            (9, Some((true, true, false))),
            (10, Some((true, true, true))),
            (30, Some((true, true, true))),
            (120, Some((true, true, true))),
            (600, Some((true, true, true))),
            (3600, Some((true, true, true))),
        ];
        assert_eq!(shown, expected);
    }
}
