//! The next filter of the palette (b3577, Cursor's `cyclePaletteFilterNext`): Command-] goes on to the next narrowing that has a chip (the whole list, the commands, the agents and
//! sessions, the tabs, the files, the history) and Command-[ goes back, with the words that were typed after the prefix kept, and the narrowings that have no chip (`set `, the words of the
//! Threads, the text of the files, the help) are left for the whole list. The keys are walked in a window by `workspace/palette_filter_tests.rs`.

use super::goto::{Narrow, stepped_query};

#[test]
fn the_filters_go_round_in_the_order_of_the_chips_and_back_again() {
    let mut seen = vec![Narrow::All];
    for _ in 0..6 {
        seen.push(seen.last().unwrap().next_filter(true));
    }
    assert_eq!(seen, [Narrow::All, Narrow::Commands, Narrow::Agents, Narrow::Tabs, Narrow::Files, Narrow::History, Narrow::All]);
    let mut back = vec![Narrow::All];
    for _ in 0..6 {
        back.push(back.last().unwrap().next_filter(false));
    }
    assert_eq!(back, [Narrow::All, Narrow::History, Narrow::Files, Narrow::Tabs, Narrow::Agents, Narrow::Commands, Narrow::All]);
    for forward in [true, false] {
        for filter in Narrow::FILTERS {
            assert_eq!(filter.next_filter(forward).next_filter(!forward), filter, "a step and its step back are the same place");
        }
    }
}

#[test]
fn a_narrowing_that_has_no_chip_goes_to_the_whole_list_either_way() {
    for odd in [Narrow::Words, Narrow::Text, Narrow::Settings, Narrow::Help] {
        assert!(!Narrow::FILTERS.contains(&odd), "{odd:?} is no filter");
        assert_eq!(odd.next_filter(true), Narrow::All, "{odd:?} forward");
        assert_eq!(odd.next_filter(false), Narrow::All, "{odd:?} back");
    }
    assert!(Narrow::FILTERS.iter().all(|filter| *filter == Narrow::All || filter.has_chip()), "what the keys walk over are the narrowings that show a chip");
    assert_eq!(Narrow::FILTERS.iter().filter(|filter| filter.prefix().is_none()).count(), 1, "only the whole list is typed with no prefix");
    assert_eq!(Narrow::FILTERS[1..], Narrow::PREFIXED[..5], "the ring is the list of the prefixes in the order that the help gives them, up to the two that show no chip");
}

#[test]
fn the_words_after_the_prefix_are_kept_and_the_prefix_is_the_next_one() {
    assert_eq!(stepped_query("bell", true), ">bell");
    assert_eq!(stepped_query(">bell", true), "@bell");
    assert_eq!(stepped_query("/card", true), "!card");
    assert_eq!(stepped_query("!card", true), "card");
    assert_eq!(stepped_query("card", false), "!card");
    assert_eq!(stepped_query(">", true), "@");
    assert_eq!(stepped_query("", true), ">");
    assert_eq!(stepped_query("set bell", true), "bell", "`set ` is no chip: its words go to the whole list");
    assert_eq!(stepped_query("\"said this", true), "said this");
    assert_eq!(stepped_query("? ", true), "", "the help has no words to keep");
    assert_eq!(stepped_query("  >bell", true), "@bell", "a blank before the prefix is not a word");
}

#[test]
fn six_steps_come_back_to_where_they_began_and_a_prefix_that_the_words_would_spoil_is_passed_over() {
    for forward in [true, false] {
        let mut query = "bell".to_string();
        for _ in 0..6 {
            query = stepped_query(&query, forward);
        }
        assert_eq!(query, "bell", "forward {forward}");
    }
    // The words begin with a prefix of their own: said with no prefix they would be taken for the commands, so the whole list is passed over and the next one is the commands again.
    assert_eq!(stepped_query("!>x", true), ">>x");
    assert_eq!(stepped_query(">>x", true), "@>x");
    assert_eq!(stepped_query("@>x", false), ">>x");
}
