//! What the bar's Board button and the head of the first tray say of what waits for the person: a table of the sentences (none, one, many; with
//! and without the cards of a manager's family) and the one number that they both share.

use super::*;
use crate::activity::Stand::{self, *};
use Column::*;

/// The tabs as the window places them: a tab that is only unread is in the first tray by its `column` and rests under Done by its
/// `plain` (no window gives it the first tray's `plain`: a tab whose own state is that calls for the person by itself, build144).
fn laid(tabs: &[(Column, Stand, Option<usize>)]) -> Laid {
    let placed: Vec<Placed> = tabs
        .iter()
        .map(|&(column, stand, head)| Placed { column, plain: if stand == Unread { IdleDone } else { column }, stand, head, shell: false })
        .collect();
    lay_out(&placed)
}

#[test]
fn five_tabs_need_you() {
    let table = [
        ((0, 0), "Nothing waits for you"),
        ((1, 0), "1 tab needs you"),
        ((2, 0), "2 tabs need you"),
        ((5, 0), "5 tabs need you"),
        ((0, 1), "1 to review"),
        ((0, 4), "4 to review"),
        ((1, 2), "1 tab needs you, 2 to review"),
        ((5, 3), "5 tabs need you, 3 to review"),
    ];
    for ((asking, review), words) in table {
        assert_eq!(Alerts { asking, review }.words(), words, "{asking} asking, {review} to review");
    }
}

#[test]
fn no_sentence_of_the_alerts_says_that_a_tab_asks_for_the_person() {
    for asking in 0..=12 {
        for review in 0..=3 {
            let words = Alerts { asking, review }.words();
            assert!(!words.contains("ask"), "{words:?} (it is the person who is asked, and the tab that needs him)");
            assert_eq!(words.contains("1 tab needs you"), asking == 1, "{words:?}: one tab is `1 tab needs you`, and many are never `1 tab`");
        }
    }
}

#[test]
fn the_head_of_the_first_tray_says_the_number_that_the_bar_says_with_a_manager_s_cards_in_the_tray_and_without() {
    // Without a family: the head, the bar and the cards are one number.
    let plain = laid(&[(NeedsInput, NeedsYou, None), (NeedsInput, Failed, None), (Working, Running, None)]);
    assert_eq!((plain.head(0), Alerts::of(&plain).asking, plain.by_col[0].len()), (2, 2, 2));
    // With a manager: 0 is the manager (left unseen), 1 and 2 finished under it, 3 asks. Four cards lie in the tray, one of them calls
    // for the person, and the head and the bar both say one; the head says of how many (`1 of 4`), so that it can be counted against the
    // cards, and nothing of whose the other three are (each of them says how it stands itself).
    let family = laid(&[(NeedsInput, Unread, None), (IdleDone, Done, Some(0)), (IdleDone, Done, Some(0)), (NeedsInput, NeedsYou, Some(0))]);
    assert_eq!(family.by_col[0].len(), 4, "the whole family lies in the first tray");
    assert_eq!((family.head(0), Alerts::of(&family).asking), (1, 1));
    assert_eq!(head_words(NeedsInput, family.head(0)), "Needs you 1");
    assert_eq!(head_as_drawn(NeedsInput, family.head(0), family.by_col[0].len()), "Needs you 1 of 4");
    assert_eq!(Alerts::of(&family).words(), "1 tab needs you");
    // A family that nothing asks in has each of its cards for what it says itself, as before.
    let rests = laid(&[(Working, Running, None), (IdleDone, Done, Some(0))]);
    assert_eq!((rests.head(0), Alerts::of(&rests).asking, Alerts::of(&rests).words().as_str()), (0, 0, "Nothing waits for you"));
}

#[test]
fn a_head_never_adds_words_after_its_pill() {
    for slot in 0..4 {
        for count in [0, 1, 2, 14] {
            let words = head_words(Column::ALL[slot], count);
            assert_eq!(words, format!("{} {count}", Column::ALL[slot].label()), "a head is its word and its number");
            assert!(!words.contains("manager"), "{words:?}");
        }
    }
}
