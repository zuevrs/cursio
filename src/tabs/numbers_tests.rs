//! The numbers that the tabs show while ⌘ is held (`tab_numbers`, `build117` t6): which tab each key goes to and which number each tab wears are
//! ONE rule, so that a number never says a key that goes somewhere else. The window's part (the hold, the chips) is `workspace/tab_numbers_tests.rs`.

use super::*;

#[test]
fn a_key_goes_to_the_tab_in_its_place_and_the_ninth_to_the_last() {
    let shown = [4, 7, 2, 9];
    assert_eq!(tab_for_key(&shown, 0), Some(4));
    assert_eq!(tab_for_key(&shown, 3), Some(9));
    assert_eq!(tab_for_key(&shown, 4), None, "there is no fifth");
    assert_eq!(tab_for_key(&shown, 8), Some(9), "the highest key goes to the last tab, however few there are");
    // b900: the keys go to any `Copy` place (the list counts the rows of other computers too), so an empty list says what it is a list of.
    assert_eq!(tab_for_key::<usize>(&[], 0), None);
    assert_eq!(tab_for_key::<usize>(&[], 8), None);
    let twelve: Vec<usize> = (0..12).collect();
    assert_eq!(tab_for_key(&twelve, 7), Some(7));
    assert_eq!(tab_for_key(&twelve, 8), Some(11), "the ninth key is the last of twelve, not the ninth");
}

#[test]
fn up_to_nine_tabs_every_tab_wears_its_place_and_beyond_nine_the_first_eight_and_the_last_do() {
    assert_eq!(key_numbers::<usize>(&[]), []);
    assert_eq!(key_numbers(&[5]), [(5, 1)]);
    assert_eq!(key_numbers(&[3, 1, 2]), [(3, 1), (1, 2), (2, 3)], "the order is the one the keys count in");
    let nine: Vec<usize> = (0..9).collect();
    assert_eq!(key_numbers(&nine).len(), 9);
    assert_eq!(key_numbers(&nine).last(), Some(&(8, 9)));
    let twelve: Vec<usize> = (0..12).collect();
    let numbers = key_numbers(&twelve);
    assert_eq!(numbers.len(), 9, "only nine of twelve are numbered");
    assert_eq!(&numbers[..8], &(0..8).map(|ix| (ix, ix as u8 + 1)).collect::<Vec<_>>()[..], "the first eight are one to eight");
    assert_eq!(numbers[8], (11, 9), "the last wears the nine, since the nine goes to it");
    assert!(numbers.iter().all(|(tab, _)| !(8..11).contains(tab)), "the tabs between have no number: no key goes to them");
}

#[test]
fn a_number_is_the_key_that_goes_to_its_tab_for_every_count_of_tabs_and_every_order() {
    for count in 0..40usize {
        // The order of the keys is not the order of the tabs: a list that groups by project puts them in another.
        for order in [(0..count).collect::<Vec<_>>(), (0..count).rev().collect(), (0..count).map(|ix| (ix * 7) % count.max(1)).collect::<Vec<_>>()] {
            let mut seen = order.clone();
            seen.sort_unstable();
            seen.dedup();
            if seen.len() != order.len() {
                continue;
            }
            let numbers = key_numbers(&order);
            for (tab, number) in &numbers {
                assert!((1..=9).contains(number), "{count} tabs: {number}");
                assert_eq!(tab_for_key(&order, usize::from(*number) - 1), Some(*tab), "{count} tabs: the number {number} on tab {tab} says a key that goes elsewhere");
            }
            let mut digits: Vec<u8> = numbers.iter().map(|(_, number)| *number).collect();
            digits.sort_unstable();
            digits.dedup();
            assert_eq!(digits.len(), numbers.len(), "{count} tabs: a number is worn by one tab only");
            // And every tab that a key goes to wears a number.
            for key in 0..9 {
                if let Some(tab) = tab_for_key(&order, key) {
                    assert!(numbers.iter().any(|(worn, _)| *worn == tab), "{count} tabs: key {} goes to tab {tab}, which has no number", key + 1);
                }
            }
        }
    }
}
