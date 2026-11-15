//! What a window tells omp of its look. The hello is answered in the server, which has no window, and it says `dark: true` for every one of them
//! (`Tsp::new`), so omp drew itself in its dark colours in a light window and never heard that the person had turned the look over. omp's own
//! events have a word for it (`{ ev: "theme", dark }`), and the window says it when it draws a surface and again when its look changes, as it
//! says `motion` (`omp_motion_tests`).

use super::omp_fixtures::*;
use super::*;

#[test]
fn a_window_says_whether_it_is_dark_for_each_new_surface_and_again_when_that_changes() {
    // (what it has said: surfaces opened, whether dark) (opened now) (dark now) -> what is said.
    let table = [
        (None, 0, true, None, "nothing is open, so there is no one to tell"),
        (None, 0, false, None, "dark or light"),
        (None, 1, true, Some(true), "the first surface: said, though the hello said dark for every window"),
        (None, 1, false, Some(false), "the first surface of a light window, which the hello never said"),
        (Some((1, true)), 1, true, None, "said, and nothing changed"),
        (Some((1, false)), 1, false, None, "the same, in a light window"),
        (Some((1, true)), 1, false, Some(false), "the person turned the look light while the surface was open"),
        (Some((1, false)), 1, true, Some(true), "and dark again"),
        (Some((1, false)), 2, false, Some(false), "a new surface is told again: the program that began again has not heard"),
        (Some((3, true)), 4, true, Some(true), "and so is one that follows in a dark window"),
    ];
    for (told, opened, dark, due, why) in table {
        assert_eq!(events::theme_due(told, opened, dark), due, "{why}");
    }
}

#[test]
fn the_theme_event_is_the_protocols_own_word_and_carries_no_surface() {
    assert_eq!(said(&events::theme(true)), [json!({ "ev": "theme", "dark": true })]);
    assert_eq!(said(&events::theme(false)), [json!({ "ev": "theme", "dark": false })]);
}
