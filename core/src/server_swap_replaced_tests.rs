//! The panes that a pane took the place of go over with it when the server turns into another build (`PaneState::replaced`): a layout written before the change still names one of them, and the window
//! finds the pane that stands there by it (`PaneInfo::replaced`). The panes are the server's test panes (no program), and no second program is put over anything.

use super::*;
use crate::testkit::scratch;

/// What the file of a hand-over says of pane 5 after it took the place of the panes 2 and 3.
fn state_of_a_pane_that_replaced_two() -> state::PaneState {
    let dir = scratch::fresh("swap-replaced-state");
    let server = Server::new_test_server();
    server.remember_in(&dir);
    let _thread = server.add_test_pane(5, None, "cursio", Some("chat"));
    let pane = server.pane(5).expect("the pane");
    pane.took_the_place_of(&[2, 3]);
    let mut inner = lock(&pane.inner);
    let (state, _screen) = pane.state_of(&mut inner, None, None);
    drop(inner);
    let _ = std::fs::remove_dir_all(&dir);
    state
}

#[test]
fn the_panes_that_a_pane_took_the_place_of_are_in_what_is_handed_over() {
    let state = state_of_a_pane_that_replaced_two();
    assert_eq!(state.replaced, [2, 3], "the file names the places that the pane stands in");
    let back: state::PaneState = serde_json::from_value(serde_json::to_value(&state).expect("it is written")).expect("it reads back");
    assert_eq!(back.replaced, [2, 3], "and they are there when the other build reads it");
}

#[test]
fn a_file_that_an_older_build_wrote_has_no_places_and_reads_all_the_same() {
    let state = state_of_a_pane_that_replaced_two();
    let mut json = serde_json::to_value(&state).expect("it is written");
    json.as_object_mut().expect("a pane is an object").remove("replaced");
    let old: state::PaneState = serde_json::from_value(json).expect("a pane without the field reads, so the layout of the file needs no new number");
    assert!(old.replaced.is_empty(), "it forgot them, as that build did");
}
