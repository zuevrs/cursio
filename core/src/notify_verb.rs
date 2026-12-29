//! `cursio notify TEXT`: what the words of a banner that a program asked for may be, how a banner names the tab it is about, and how
//! often one pane may ask.
//!
//! This is not in `notify.rs` because the SESSION SERVER decides the words and the count: it is the one place that sees every call of
//! every `cursio notify` (each is a new process, which keeps nothing), and the headless build, which has the server and no window module,
//! must make the same choice. The window only says what the server let through (`workspace::attention::banner_told`, `notify::Kind::Told`).

use crate::graphemes;
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

/// The most letters of a banner's text: what a person reads in a banner at a glance. A text of more is cut and ends with an ellipsis,
/// which is one of the letters.
pub const TEXT_LETTERS: usize = 200;

/// The most letters of a banner's title.
pub const TITLE_LETTERS: usize = 80;

/// How many banners one pane may ask for in `SPAN`; the next is dropped and the command says so (a program in a loop must not fill the
/// screen with banners, and an agent that is told it was refused knows to stop).
pub const PER_SPAN: usize = 5;

/// The span of that count.
pub const SPAN: Duration = Duration::from_secs(60);

/// A character that never reaches a banner and that `wire::tidy` leaves in: the unseen ones that take no room or turn the text round
/// (`graphemes::is_unseen`), but not the two joiners (U+200C, U+200D) that hold a family of emoji or a letter of some scripts together:
/// without them the family is four faces. A banner of nothing but these has no words.
fn is_unseen_mark(ch: char) -> bool {
    graphemes::is_unseen(ch) && !matches!(ch, '\u{200c}' | '\u{200d}')
}

/// The words made fit for a banner (`wire::tidy`, which the messages of agents and the titles of panes go through too: one line, a control
/// is a space, the characters that turn a line round are out, runs of space are one, and a text of more than `most` letters is cut on a
/// whole cluster with an ellipsis, so a family, a flag or a letter with its accents is never torn) and without the unseen marks. Nothing
/// here reads markup: the words are the characters that came, and the system's banner and the window show them as they are. Empty when
/// there are no words. `most` is at least 1.
pub fn plain(words: &str, most: usize) -> String {
    if words.chars().any(is_unseen_mark) {
        let seen: String = words.chars().filter(|ch| !is_unseen_mark(*ch)).collect();
        return crate::wire::tidy(&seen, most.max(1)).unwrap_or_default();
    }
    crate::wire::tidy(words, most.max(1)).unwrap_or_default()
}

/// What stands between the title that a caller gave and the name of the tab in `banner_title`: a middle dot with a space on each side.
const JOINT: &str = " \u{b7} ";

/// What a banner says over its text. From a pane it names the tab, so that a person who is looking elsewhere knows whose it is: the tab
/// alone, or the title the caller gave with the tab after it (`Build done · api`). A banner from no pane has the title it was given, and
/// `Cursio` when it was given none.
pub fn banner_title(tab: Option<&str>, title: Option<&str>) -> String {
    let title = title.map(str::trim).filter(|title| !title.is_empty());
    match (tab.map(str::trim).filter(|tab| !tab.is_empty()), title) {
        (Some(tab), Some(title)) => format!("{title}{JOINT}{tab}"),
        (Some(tab), None) => tab.to_string(),
        (None, Some(title)) => title.to_string(),
        (None, None) => "Cursio".to_string(),
    }
}

/// A banner's title taken apart as `banner_title` put it together: what the program said, and the name of the tab after the last middle dot.
/// A system banner that has a picture shows the tab under the title as its own line (`notify::picture`), where the one line is cut short
/// on a narrow banner. A title with no middle dot, or with nothing on one side of it, is all title. Where a tab's own name holds a middle dot
/// the split falls inside the name, and the two lines still read as the one did.
pub fn title_and_tab(title: &str) -> (&str, Option<&str>) {
    match title.rsplit_once(JOINT) {
        Some((words, tab)) if !words.trim().is_empty() && !tab.trim().is_empty() => (words.trim_end(), Some(tab.trim_start())),
        _ => (title, None),
    }
}

/// What the server says of one request for a banner, as the limit of a pane decided it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Told: the pane has banners left in this span.
    Allowed,
    /// Dropped: the pane has asked for `PER_SPAN` banners within `SPAN`.
    Dropped,
}

/// How often each pane asked lately. A call from no pane counts as the pane of one more, nameless, so that a script outside Cursio is held
/// to the same count as a pane.
#[derive(Debug, Default)]
pub struct Pace {
    asked: HashMap<Option<u32>, VecDeque<Instant>>,
}

impl Pace {
    /// Counts one request of `pane` at `now` when it is within the limit, and says whether it was. A dropped request is not counted: a pane
    /// that keeps asking is let through again as soon as its oldest banner is a `SPAN` old, and not later.
    pub fn ask(&mut self, pane: Option<u32>, now: Instant) -> Verdict {
        // Panes that were quiet for a span are forgotten, so that the table does not hold a pane that has been gone for a day.
        self.asked.retain(|_, times| times.back().is_some_and(|last| now.saturating_duration_since(*last) < SPAN));
        let times = self.asked.entry(pane).or_default();
        while times.front().is_some_and(|first| now.saturating_duration_since(*first) >= SPAN) {
            times.pop_front();
        }
        if times.len() >= PER_SPAN {
            return Verdict::Dropped;
        }
        times.push_back(now);
        Verdict::Allowed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::hostile;

    const FAMILY: &str = "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}";
    const ELLIPSIS: &str = "\u{2026}";

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn a_short_plain_text_is_kept_as_it_is() {
        assert_eq!(plain("Build done", TEXT_LETTERS), "Build done");
        assert_eq!(plain("  tests   passed \t  in 4s \n", TEXT_LETTERS), "tests passed in 4s", "runs of space are one, ends are trimmed");
    }

    #[test]
    fn nothing_is_left_of_a_text_that_has_no_words() {
        for words in ["", "   ", "\n\r\t", "\u{1b}[31m\u{7}\u{8}", "\u{202e}\u{200b}\u{feff}"] {
            let left = plain(words, TEXT_LETTERS);
            // The escape keeps its `[31m`, which is a word like any other: a terminal's colour is no markup of ours, and only the control goes.
            assert!(!left.chars().any(char::is_control), "{words:?} -> {left:?}");
        }
        assert_eq!(plain("", TEXT_LETTERS), "");
        assert_eq!(plain("   ", TEXT_LETTERS), "");
        assert_eq!(plain("\u{202e}\u{200b}\u{feff}", TEXT_LETTERS), "", "the unseen ones alone say nothing");
    }

    #[test]
    fn controls_and_the_marks_that_turn_text_round_are_taken_out_and_a_newline_is_a_space() {
        assert_eq!(plain("one\ntwo\r\nthree\tfour", TEXT_LETTERS), "one two three four");
        assert_eq!(plain("a\u{7}b\u{1b}c\u{0}d\u{7f}e\u{9b}f", TEXT_LETTERS), "a b c d e f", "bell, escape, nul, delete and a C1 control are spaces");
        assert_eq!(plain("file\u{202e}gpj.exe", TEXT_LETTERS), "filegpj.exe", "a right-to-left override would turn the end of a name round");
        assert_eq!(plain("a\u{2066}b\u{2069}c\u{200f}d", TEXT_LETTERS), "abcd");
    }

    #[test]
    fn markup_is_the_characters_that_came() {
        let words = "**bold** <b>x</b> [link](http://a.b) `code` # head &amp; \\n";
        assert_eq!(plain(words, TEXT_LETTERS), words, "no markup is read, and none is taken out");
    }

    #[test]
    fn a_text_of_exactly_the_most_is_whole_and_one_more_is_cut_with_an_ellipsis() {
        let exact = "a".repeat(TEXT_LETTERS);
        assert_eq!(plain(&exact, TEXT_LETTERS), exact);
        let cut = plain(&"a".repeat(TEXT_LETTERS + 1), TEXT_LETTERS);
        assert_eq!(cut.chars().count(), TEXT_LETTERS, "the ellipsis is one of the letters");
        assert!(cut.ends_with(ELLIPSIS), "{cut}");
        assert_eq!(cut, format!("{}{ELLIPSIS}", "a".repeat(TEXT_LETTERS - 1)));
    }

    #[test]
    fn a_text_of_a_hundred_kilobytes_is_cut_to_the_most_without_reading_it_all() {
        let huge = "word ".repeat(20_000);
        assert!(huge.len() >= 100_000);
        let cut = plain(&huge, TEXT_LETTERS);
        assert_eq!(cut.chars().count(), TEXT_LETTERS);
        assert!(cut.ends_with(ELLIPSIS));
        let one_word = "x".repeat(100_000);
        let cut = plain(&one_word, TEXT_LETTERS);
        assert_eq!(cut.chars().count(), TEXT_LETTERS);
    }

    #[test]
    fn a_cut_never_tears_a_family_a_flag_or_a_letter_with_its_accents() {
        for tail in [FAMILY, "\u{1F1F7}\u{1F1FA}", "e\u{301}\u{302}", "\u{1F44D}\u{1F3FD}"] {
            // The cluster stands where the cut falls: every place within a few letters of it.
            for pad in TEXT_LETTERS - 8..=TEXT_LETTERS + 2 {
                let text = format!("{}{tail}{}", "a".repeat(pad), "b".repeat(20));
                let cut = plain(&text, TEXT_LETTERS);
                assert!(cut.chars().count() <= TEXT_LETTERS, "{pad} {tail:?}");
                assert!(cut.ends_with(ELLIPSIS), "{pad} {tail:?}");
                let kept = cut.trim_end_matches(ELLIPSIS);
                // What was kept ends on a whole cluster: either the tail is all there, or none of it is.
                let torn = kept.contains(tail.chars().next().unwrap()) && !kept.contains(tail);
                assert!(!torn, "the cluster {tail:?} was torn at {pad}: {kept:?}");
            }
        }
    }

    #[test]
    fn a_family_of_emoji_in_a_short_text_keeps_its_joiners() {
        let words = format!("done {FAMILY}");
        assert_eq!(plain(&words, TEXT_LETTERS), words, "the joiner is no unseen mark to take out");
    }

    #[test]
    fn the_hostile_texts_of_the_suite_are_cut_and_made_plain_without_a_panic() {
        for (name, words) in hostile::texts() {
            for most in [1, 2, 7, TITLE_LETTERS, TEXT_LETTERS] {
                let left = plain(&words, most);
                assert!(left.chars().count() <= most.max(1), "`{name}` at {most}: {left:?}");
                assert!(!left.chars().any(char::is_control), "`{name}` at {most}: {left:?}");
                assert!(!left.chars().any(|ch| crate::graphemes::is_unseen(ch) && !matches!(ch, '\u{200c}' | '\u{200d}')), "`{name}` at {most}");
                assert_eq!(left, plain(&left, most), "made plain twice is made plain once: `{name}` at {most}");
            }
        }
    }

    #[test]
    fn a_banner_from_a_pane_names_its_tab_and_one_from_no_pane_says_cursio() {
        assert_eq!(banner_title(Some("api"), None), "api");
        assert_eq!(banner_title(Some("api"), Some("Build done")), "Build done \u{b7} api");
        assert_eq!(banner_title(None, Some("Build done")), "Build done");
        assert_eq!(banner_title(None, None), "Cursio");
        assert_eq!(banner_title(Some("  "), Some("  ")), "Cursio", "blanks name nothing");
    }

    #[test]
    fn a_title_that_banner_title_joined_is_taken_apart_again() {
        for (tab, title) in [("api", "Build done"), ("web app", "Tests: 3 failed"), ("\u{1f600}", "Deploy \u{2192} prod")] {
            let joined = banner_title(Some(tab), Some(title));
            assert_eq!(title_and_tab(&joined), (title, Some(tab)), "{joined:?}");
        }
        // With no title given the tab alone is the title, and there is no tab to split off.
        assert_eq!(title_and_tab(&banner_title(Some("api"), None)), ("api", None));
        assert_eq!(title_and_tab(&banner_title(None, Some("Build done"))), ("Build done", None));
        // A dot with nothing on one side of it, or with no space round it, joins nothing.
        for whole in ["", "\u{b7} api", " \u{b7} api", "Build \u{b7} ", "Build \u{b7}", "Build\u{b7}api", "a \u{b7}  "] {
            assert_eq!(title_and_tab(whole), (whole, None), "{whole:?}");
        }
        // A tab whose own name holds a middle dot is split inside its name, and no word is lost.
        let joined = banner_title(Some("api \u{b7} v2"), Some("Build done"));
        let (words, tab) = title_and_tab(&joined);
        assert_eq!((words, tab), ("Build done \u{b7} api", Some("v2")));
        assert_eq!(format!("{words}{JOINT}{}", tab.unwrap_or_default()), joined);
    }

    #[test]
    fn a_pane_may_ask_five_times_in_a_minute_and_the_sixth_is_dropped() {
        let (mut pace, start) = (Pace::default(), Instant::now());
        for n in 0..PER_SPAN as u64 {
            assert_eq!(pace.ask(Some(3), start + secs(n)), Verdict::Allowed, "ask {n}");
        }
        assert_eq!(pace.ask(Some(3), start + secs(10)), Verdict::Dropped, "the sixth");
        assert_eq!(pace.ask(Some(3), start + secs(59)), Verdict::Dropped, "and still, a second before the first is a minute old");
        assert_eq!(pace.ask(Some(3), start + secs(60)), Verdict::Allowed, "a minute after the first it is let through again");
    }

    #[test]
    fn a_dropped_request_is_not_counted_and_does_not_hold_the_pane_longer() {
        let (mut pace, start) = (Pace::default(), Instant::now());
        for _ in 0..PER_SPAN {
            pace.ask(Some(1), start);
        }
        for second in 1..30 {
            assert_eq!(pace.ask(Some(1), start + secs(second)), Verdict::Dropped);
        }
        assert_eq!(pace.ask(Some(1), start + secs(60)), Verdict::Allowed, "the dropped ones did not move the minute on");
    }

    #[test]
    fn each_pane_has_its_own_count_and_so_has_a_call_from_no_pane() {
        let (mut pace, start) = (Pace::default(), Instant::now());
        for _ in 0..PER_SPAN {
            assert_eq!(pace.ask(Some(1), start), Verdict::Allowed);
        }
        assert_eq!(pace.ask(Some(1), start), Verdict::Dropped);
        assert_eq!(pace.ask(Some(2), start), Verdict::Allowed, "another pane is not held back by it");
        for _ in 0..PER_SPAN {
            assert_eq!(pace.ask(None, start), Verdict::Allowed);
        }
        assert_eq!(pace.ask(None, start), Verdict::Dropped, "no pane is a pane of its own");
        assert_eq!(pace.ask(Some(2), start), Verdict::Allowed);
    }

    #[test]
    fn a_pane_that_was_quiet_for_a_minute_is_forgotten() {
        let (mut pace, start) = (Pace::default(), Instant::now());
        for pane in 0..50 {
            pace.ask(Some(pane), start);
        }
        assert_eq!(pace.asked.len(), 50);
        pace.ask(Some(99), start + SPAN);
        assert_eq!(pace.asked.len(), 1, "only the pane that asked now is kept");
    }

    #[test]
    fn a_clock_that_runs_back_does_not_panic() {
        let (mut pace, start) = (Pace::default(), Instant::now() + secs(100));
        pace.ask(Some(1), start);
        assert_eq!(pace.ask(Some(1), start - secs(50)), Verdict::Allowed);
    }
}
