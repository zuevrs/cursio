//! A readout of the panes that a Manager began never says `0` of a kind that it has none of: a part of a head or of a line that has none leaves its kind out, and what has nothing to count
//! says so in words and not in a number. The readouts are plain functions of the looks of the panes, so every set of up to two panes of each look is walked, with no window.

use super::*;
use crate::manager::Count;
use crate::rail::Look;

/// Whether the words count nothing: a lone `0` where a number stands (`0 failed`, `0 need you`), and not the zero inside `10`.
fn says_zero(words: &str) -> bool {
    words.split(|c: char| !c.is_ascii_digit()).any(|part| part == "0")
}

/// Every set of looks that has from none to two panes of each look, in a fixed order.
fn every_set() -> Vec<Vec<Look>> {
    let looks = [Look::Working, Look::Waiting, Look::Error, Look::Done, Look::Idle];
    let mut sets: Vec<Vec<Look>> = vec![Vec::new()];
    for look in looks {
        sets = sets.into_iter().flat_map(|set| (0..=2).map(move |n| set.iter().copied().chain(std::iter::repeat_n(look, n)).collect())).collect();
    }
    sets
}

fn kin(pane: u32, look: Look) -> Kin {
    Kin { pane, name: format!("helper {pane}"), look, said: None, offers: None, how: None, mark: None, held: None }
}

#[test]
fn a_count_of_the_panes_leaves_out_every_kind_that_it_has_none_of_and_never_says_zero() {
    for set in every_set() {
        let count = counted(&set);
        let words = count.words();
        assert!(!says_zero(&words), "{set:?} said {words:?}");
        assert!(!words.trim().is_empty(), "{set:?} said nothing, where a count that has nothing to count says so in words");
    }
    // The count of nothing is the one that says it in words.
    assert!(!Count::default().words().is_empty());
}

#[test]
fn the_line_over_the_panes_of_a_slot_and_the_head_of_the_roster_never_say_zero() {
    for set in every_set().into_iter().filter(|set| !set.is_empty()) {
        let line = started_words(&set);
        assert!(!says_zero(&line), "{set:?} said {line:?}");
        let kids: Vec<Kin> = set.iter().enumerate().map(|(at, look)| kin(at as u32 + 1, *look)).collect();
        let bar = Bar::new(kids, None);
        for words in [bar.head(), bar.folded_head(), bar.over_words().unwrap_or_default()] {
            assert!(!says_zero(&words), "{set:?} said {words:?}");
        }
    }
}

#[test]
fn a_roster_of_no_panes_has_no_head_to_say_a_zero_in() {
    let bar = Bar::new(Vec::new(), None);
    assert!(bar.head().is_empty() && bar.folded_head().is_empty() && bar.over_words().is_none());
}
