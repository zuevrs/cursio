//! The arithmetic of the select's list (`select_side`, `build169_settings_kit_select` k2): which side of its chip the list opens on, and how
//! tall it is allowed to be there. The rest of the select (what it draws, the keys) is read off a window in
//! `settings_ui/window_tests/select.rs`.

use super::*;

#[test]
fn a_list_that_fits_under_its_chip_opens_there_whole() {
    assert_eq!(select_side(200.0, 90.0, 300.0, 500.0), (true, 200.0));
    // Exactly the room it has is room enough.
    assert_eq!(select_side(200.0, 90.0, 200.0, 500.0), (true, 200.0));
}

#[test]
fn a_list_that_does_not_fit_under_but_fits_over_its_chip_opens_over_it_whole() {
    assert_eq!(select_side(200.0, 90.0, 150.0, 500.0), (false, 200.0));
    assert_eq!(select_side(200.0, 90.0, 199.0, 200.0), (false, 200.0));
}

#[test]
fn a_list_that_fits_neither_side_takes_the_side_with_more_room_and_is_cut_to_it() {
    assert_eq!(select_side(400.0, 90.0, 250.0, 180.0), (true, 250.0));
    assert_eq!(select_side(400.0, 90.0, 180.0, 250.0), (false, 250.0));
    // Level: under the chip, where a list is read from the top.
    assert_eq!(select_side(400.0, 90.0, 200.0, 200.0), (true, 200.0));
}

#[test]
fn a_list_is_never_cut_to_less_than_its_least_and_never_made_taller_than_it_wants() {
    // No room at all on either side: the least, under the chip.
    assert_eq!(select_side(400.0, 90.0, 30.0, 20.0), (true, 90.0));
    assert_eq!(select_side(400.0, 90.0, 20.0, 30.0), (false, 90.0));
    // A list that wants less than the least is not stretched to it.
    assert_eq!(select_side(60.0, 90.0, 30.0, 20.0), (true, 60.0));
}

// b3240: a chip at the foot of a page that scrolls in a window 600 by 640 had 79 points of the page under it and 108 over it for a list that wants
// 140, and the list was cut to the 108 with its fourth word under the edge. The window has the room the page has not.
#[test]
fn a_list_that_fits_a_side_of_the_page_stays_in_the_page_whatever_the_window_has() {
    // Under the chip, in the page.
    assert_eq!(select_place(140.0, 90.0, (150.0, 100.0), (900.0, 900.0)), (true, 140.0));
    // Over it, in the page, where under it is short.
    assert_eq!(select_place(140.0, 90.0, (79.0, 300.0), (900.0, 900.0)), (false, 140.0));
}

#[test]
fn a_list_that_fits_neither_side_of_the_page_goes_by_the_window_and_is_whole_there() {
    // The foot of the page at 600 by 640: 79 under, 108 over, in the page; 118 under, 470 over, in the window.
    assert_eq!(select_place(140.0, 90.0, (79.0, 108.0), (118.0, 470.0)), (false, 140.0));
    // Where the window has it under the chip, it opens under it, as a list does.
    assert_eq!(select_place(140.0, 90.0, (79.0, 108.0), (200.0, 470.0)), (true, 140.0));
    // The window too is short: the side with more room, cut to it, never to less than the least.
    assert_eq!(select_place(140.0, 90.0, (79.0, 108.0), (100.0, 120.0)), (false, 120.0));
    assert_eq!(select_place(140.0, 90.0, (10.0, 20.0), (30.0, 20.0)), (true, 90.0));
}

#[test]
fn with_no_page_the_place_is_the_side_that_select_side_gives() {
    for wanted in [60.0, 140.0, 400.0] {
        for below in [0.0, 30.0, 150.0, 500.0] {
            for above in [0.0, 30.0, 150.0, 500.0] {
                assert_eq!(select_place(wanted, 90.0, (below, above), (below, above)), select_side(wanted, 90.0, below, above), "{wanted} {below} {above}");
            }
        }
    }
}

#[test]
fn a_list_is_its_rows_at_the_pitch_of_a_menu_and_the_room_of_its_card_over_and_under() {
    assert_eq!(select_height(0), 2.0 * SELECT_PAD);
    assert_eq!(select_height(5), 5.0 * MENU_PITCH + 2.0 * SELECT_PAD);
}

#[test]
fn a_chip_with_no_choice_says_the_words_it_is_given_and_not_nothing() {
    let options: Vec<SharedString> = ["Red", "Green", "Blue", "Black"].into_iter().map(SharedString::from).collect();
    let none = SharedString::from("None");
    assert_eq!(chip_words(&options, Some(1), Some(&none)).to_string(), "Green", "the option that is chosen is what the chip says");
    assert_eq!(chip_words(&options, Some(1), None).to_string(), "Green");
    assert_eq!(chip_words(&options, None, Some(&none)).to_string(), "None", "no option is chosen: the words that were given");
    assert_eq!(chip_words(&options, Some(9), Some(&none)).to_string(), "None", "an index that is no option is no choice");
    assert_eq!(chip_words(&options, None, None).to_string(), "", "without words of its own the chip is as it was");
}
