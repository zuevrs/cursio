//! What the card says of a computer that cannot be reached (`Gone::words`): what it had, why ssh could not reach it, and what Cursio does about it,
//! in the three lines of the card (`SAID_LINES`). The card's ellipsis eats what does not fit, and the end of the line of why is the exit of the
//! command that failed (` (exit 255)`, as `shell::watching::why_of` ends it), the one thing in it that a person looks for. So a line that is too
//! long for the card is cut in its words, and the exit stays.

use super::*;
use crate::testkit::hostile;

/// What `shell::watching::why_of` makes of a line of `letters` letters in all: plain words, then ` (exit N)`.
fn why_of_letters(letters: usize, code: i32) -> String {
    let exit = format!(" (exit {code})");
    let said = "the session server there did not answer within fifteen seconds so nothing could be asked of it ";
    let mut words: Vec<char> = said.chars().cycle().take(letters - exit.chars().count()).collect();
    // The words of a line that was trimmed end in a letter.
    if let Some(last) = words.last_mut().filter(|last| **last == ' ') {
        *last = 'x';
    }
    format!("{}{exit}", words.into_iter().collect::<String>())
}

/// The entry of a computer that cannot be reached, with `why` as the line that ssh's own words made.
fn gone(why: Option<&str>, agents: usize, waiting: usize, heard: bool, stuck: bool) -> Gone {
    Gone { last_seen_secs: heard.then_some(90), agents, waiting, why: why.map(str::to_string), stuck }
}

/// Every opening and closing of the card: no agents, one, one that waits, several, several that wait; a computer that has been reached and one
/// that never was; Cursio asking again and Cursio waiting for a person.
fn each_frame(mut work: impl FnMut(usize, usize, bool, bool)) {
    for (agents, waiting) in [(0, 0), (1, 0), (1, 1), (3, 0), (3, 2), (12, 12)] {
        for heard in [true, false] {
            for stuck in [false, true] {
                work(agents, waiting, heard, stuck);
            }
        }
    }
}

/// What the card says round the line of why when there is one agent that has not waited: the opening and the closing, so that a test can
/// take the line out of what was said.
const OPENING: &str = "It had 1 agent then. ";
const CLOSING: &str = ". Cursio asks again by itself.";

#[test]
fn a_why_with_its_exit_is_said_in_the_three_lines_of_the_card_with_the_exit_at_its_end() {
    each_frame(|agents, waiting, heard, stuck| {
        for code in [1, 255, -1, i32::MIN] {
            let exit = format!(" (exit {code})");
            for letters in exit.chars().count() + 1..=crate::farwatch::MOST_WHY {
                let why = why_of_letters(letters, code);
                let said = gone(Some(&why), agents, waiting, heard, stuck).words();
                let at = format!("{letters} letters, exit {code}, {agents} agents of which {waiting} wait, heard {heard}, stuck {stuck}: {said:?}");
                assert!(said.contains(&format!("{exit}. Cursio ")), "the exit is gone: {at}");
                assert!(lines_of(&said, usize::MAX) <= SAID_LINES, "{} lines: {at}", lines_of(&said, usize::MAX));
            }
        }
    });
}

#[test]
fn a_why_that_fits_or_has_no_exit_to_keep_is_said_as_it_was() {
    let said = |why: &str| gone(Some(why), 1, 0, true, false).words();
    let plain = |why: &str| format!("{OPENING}{why}{CLOSING}");
    // Said whole where it fits.
    let sixty = why_of_letters(60, 255);
    for why in ["Connection refused (exit 255)", "no answer in 15 s", sixty.as_str()] {
        assert_eq!(said(why), plain(why));
    }
    // The room is what is left of the three lines after the words round the line: the longest line that fits is whole, and one letter more is cut.
    let room = SAID_ROOM - plain("").chars().count();
    let fits = why_of_letters(room, 255);
    assert_eq!(said(&fits), plain(&fits), "{room} letters fit");
    let over = why_of_letters(room + 1, 255);
    assert_ne!(said(&over), plain(&over), "and one letter more does not");
    // A long line that does not end in an exit is the card's own to cut, as it was: its ellipsis takes the end.
    let no_exit = "ab ".repeat(46);
    // A word of the line that looks like the start of an exit does not make the end of it one.
    let in_the_middle = format!("{} (exit 3) and {}", "w".repeat(40), "v".repeat(70));
    for why in [no_exit.as_str(), in_the_middle.as_str()] {
        assert!(why.chars().count() > room);
        assert_eq!(said(why), plain(why));
    }
}

#[test]
fn a_why_of_130_letters_with_its_exit_is_cut_in_its_words_and_the_exit_is_what_follows_the_cut() {
    let why = why_of_letters(130, 255);
    let said = gone(Some(&why), 1, 0, true, false).words();
    let shown = said.strip_prefix(OPENING).and_then(|rest| rest.strip_suffix(CLOSING)).expect("the words round the line are as they were");
    let start = shown.strip_suffix("\u{2026} (exit 255)").unwrap_or_else(|| panic!("no exit at the end of {shown:?}"));
    assert!(why.starts_with(start), "{shown:?} does not begin as {why:?} does");
    // It fills the room and no more (a blank at the cut is not kept).
    let letters = said.chars().count();
    assert!(letters <= SAID_ROOM && letters + 1 >= SAID_ROOM, "{letters} of {SAID_ROOM} letters of room");
}

#[test]
fn the_words_of_a_why_are_cut_where_a_whole_cluster_ends_and_the_exit_stays() {
    // The cut is after as many letters as the room has for the words: what is left of it after the words round the line, the exit and the mark.
    let round = gone(Some(""), 1, 0, true, false).words().chars().count();
    let most = SAID_ROOM - round - " (exit 255)".chars().count() - 1;
    hostile::each_cluster_at_the_cut(most, "tail of the words that is long enough for a cut (exit 255)", |what, line, kept| {
        let said = gone(Some(line), 1, 0, true, false).words();
        assert!(said.contains(&format!(". {kept}\u{2026} (exit 255). Cursio ")), "{what}: {said:?}");
    });
}

#[test]
fn whatever_script_a_why_is_in_it_is_cut_between_clusters_and_keeps_its_exit() {
    let room = SAID_ROOM - gone(Some(""), 1, 0, true, false).words().chars().count();
    hostile::each_cut(0, |text, _| {
        let why = format!("{} (exit 255)", hostile::long_of(text, 200));
        let said = gone(Some(&why), 1, 0, true, false).words();
        let shown = said.strip_prefix(OPENING).and_then(|rest| rest.strip_suffix(CLOSING)).expect("the words round the line are as they were");
        hostile::assert_cut_ends(&why, room, shown);
        assert!(shown.ends_with(" (exit 255)"), "the exit is gone from {shown:?}");
    });
}
