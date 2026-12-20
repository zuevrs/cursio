//! What the screen way of the strip is for each way that a Thread stands to the share (`press_of`): the words and the press of the bar's own button, and none of the rights. The way in a drawn
//! strip, and the list that it opens, are the window's (`window_tests`).

use super::*;
use crate::screen::attended_ui::Intent;

#[test]
fn where_nothing_is_shown_the_way_only_opens_the_list_of_what_to_show_and_is_not_lit() {
    for asking in [false, true] {
        let free = press_of(Stand::Free, asking);
        assert!(free.takes_back.is_none() && !free.lit, "{asking}: nothing is taken back where nothing is held, and nothing is lit");
        assert_eq!(free.tip, tr!("Show a window"));
    }
}

#[test]
fn where_another_thread_shows_something_the_way_opens_the_list_that_says_so_and_takes_nothing_from_it() {
    for asking in [false, true] {
        let taken = press_of(Stand::Taken, asking);
        assert!(taken.takes_back.is_none() && !taken.lit, "{asking}: the share is not this Thread's to take back");
    }
}

#[test]
fn where_this_thread_shows_something_the_way_is_lit_and_takes_it_back_as_the_bar_does() {
    assert_eq!(press_of(Stand::Mine, true), Press { tip: tr!("Cancel"), lit: true, takes_back: Some(Intent::Cancel) }, "a question that is asked is cancelled");
    assert_eq!(press_of(Stand::Mine, false), Press { tip: tr!("Stop showing"), lit: true, takes_back: Some(Intent::Stop) }, "a share that goes on is stopped");
}

#[test]
fn the_way_never_gives_anything_to_the_agent_it_asks_for_a_list_or_takes_back() {
    for how in [Stand::Free, Stand::Mine, Stand::Taken] {
        for asking in [false, true] {
            let takes_back = press_of(how, asking).takes_back;
            assert!(matches!(takes_back, None | Some(Intent::Cancel | Intent::Stop)), "{how:?} {asking}: {takes_back:?} is no press of the strip's");
        }
    }
}
