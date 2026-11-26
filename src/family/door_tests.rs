//! The door that a helper's row offers (`Door`, `Bar::with_doors`): the window knows which tab each helper is in and tells the roster, and the roster draws one button for a
//! helper that has a door. Plain functions of what the window said, so no window is opened; the window's own choice of the door is `workspace/roster_card_tests.rs`'s.

use super::*;
use crate::rail::Look;

fn kin(pane: u32, name: &str, look: Look) -> Kin {
    Kin { pane, name: name.into(), look, said: None, offers: None, how: None, mark: None, held: None }
}

#[test]
fn a_bar_offers_each_helper_the_door_the_window_gave_it_and_none_to_the_others() {
    let bar = Bar::new(vec![kin(4, "builder", Look::Working), kin(5, "scout", Look::Done), kin(6, "tester", Look::Waiting)], None)
        .with_doors(vec![(4, Door::Beside), (6, Door::ToTab)]);
    assert_eq!(bar.door_of(4), Some(Door::Beside));
    assert_eq!(bar.door_of(6), Some(Door::ToTab));
    assert_eq!(bar.door_of(5), None, "a helper the window gave no door has none");
    assert_eq!(bar.door_of(99), None, "a pane that is not in the roster has none");
}

#[test]
fn a_bar_that_was_given_no_doors_has_none() {
    let bar = Bar::new(vec![kin(4, "builder", Look::Working)], None);
    assert_eq!(bar.door_of(4), None);
    assert!(Bar::default().doors.is_empty());
}

#[test]
fn the_doors_do_not_change_who_is_listed_or_in_which_order() {
    let kids = vec![kin(4, "builder", Look::Working), kin(5, "scout", Look::Done), kin(6, "tester", Look::Waiting)];
    let plain = Bar::new(kids.clone(), None);
    let with = Bar::new(kids, None).with_doors(vec![(4, Door::Beside), (5, Door::Beside), (6, Door::Beside)]);
    assert_eq!(plain.kids, with.kids);
    assert_eq!(plain.head(), with.head());
    assert_eq!(plain.asking(), with.asking());
    // What asks comes first, as it does in every list of agents.
    assert_eq!(with.kids.iter().map(|kin| kin.pane).collect::<Vec<_>>(), vec![6, 5, 4]);
}

#[test]
fn each_door_has_its_own_word_and_its_own_tip() {
    for door in [Door::Beside, Door::ToTab] {
        assert!(!door.word().is_empty());
        assert!(!door.tip().is_empty());
    }
    assert_ne!(Door::Beside.word(), Door::ToTab.word());
    assert_ne!(Door::Beside.tip(), Door::ToTab.tip());
}
