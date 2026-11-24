//! Buttons that are off until a person turns them on (`Button::opt_in`: the head's `pane-rename` and `pane-reset`): which lists leave them off, how turning one on is written and read
//! back, and that no other button's way of being hidden changed.

use super::*;

fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| word.to_string()).collect()
}

#[test]
fn a_tool_that_is_off_until_turned_on_is_off_in_every_list_that_does_not_say_plus_its_name() {
    for hidden in [
        Hidden::default(),
        Hidden::calm(Place::Pane),
        Hidden::of(Place::Pane, None),
        Hidden::of(Place::Pane, Some(&[])),
        Hidden::saved(&strings(&["pane-zoom", "pane-switch"])),
        // Its plain id is the word that hides a button, and a tool that is off already is not helped by it.
        Hidden::saved(&strings(&["pane-rename", "pane-reset"])),
    ] {
        assert!(hidden.has("pane-rename") && hidden.has("pane-reset"), "{hidden:?} leaves a tool on that nobody turned on");
    }
    assert!(!Hidden::saved(&strings(&["+pane-reset"])).has("pane-reset"), "the word that turns it on");
    assert!(Hidden::saved(&strings(&["+pane-reset"])).has("pane-rename"), "and only that tool");
}

#[test]
fn turning_a_tool_on_writes_a_plus_and_off_takes_it_out_and_the_rest_of_the_list_stays() {
    let hidden = Hidden::saved(&strings(&["pane-zoom", "a-later-button"]));
    let on = hidden.with("pane-rename", false);
    assert!(!on.has("pane-rename") && on.has("pane-zoom"));
    assert_eq!(on.written(), ["pane-zoom", "a-later-button", "+pane-rename"], "the list as it was, and the word at its end");
    assert_eq!(on.with("pane-rename", false).written(), on.written(), "turned on twice it is written once");
    assert_eq!(on.with("pane-rename", true).written(), hidden.written(), "turned off it is taken out again");
    // Hiding a button that is a choice of the usual kind is what it was.
    assert_eq!(hidden.with("pane-float", true).written(), ["pane-zoom", "a-later-button", "pane-float"]);
    assert!(hidden.with("pane-float", true).has("pane-float"));
}

#[test]
fn the_tools_are_buttons_of_the_head_a_person_may_choose_and_no_calm_set_or_plain_list_counts_them_as_hidden() {
    for id in ["pane-rename", "pane-reset"] {
        let button = button(id).expect("the table knows the tool");
        assert!(button.opt_in && button.hideable && button.place == Place::Pane, "{id}");
        assert!(!calm_ids(Place::Pane).iter().any(|calm| calm == id), "{id} is not in the calm set: it was never on");
        assert!(buttons(Place::Pane).any(|other| other.id == id));
        assert!(offered(Place::Pane, false).any(|other| other.id == id) && offered(Place::Pane, true).any(|other| other.id == id), "{id} has a row in Customize View");
        assert!(can_hide(id));
    }
    // The buttons that were there before are not tools: nothing about them changed.
    assert!(BUTTONS.iter().filter(|button| button.opt_in).map(|button| button.id).eq(["pane-rename", "pane-reset"]));
    assert!(!Hidden::default().has("pane-zoom") && Hidden::calm(Place::Pane).has("pane-zoom"));
}
