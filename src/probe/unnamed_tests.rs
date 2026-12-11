//! What is built with `unnamed` has no control known by a name, and the flag does not outlive the building.

use super::*;

#[test]
fn what_is_built_unnamed_has_no_name_and_what_is_built_after_it_has() {
    assert!(unnamed(|| mark(|| "going".to_string())).is_none(), "nothing built there is known by a name");
    assert!(mark(|| "stays".to_string()).is_some(), "the flag is put back when the building is over");
}

#[test]
fn a_building_that_panics_does_not_leave_the_flag_set() {
    let panicked = std::panic::catch_unwind(|| unnamed(|| panic!("a card that cannot be built")));
    assert!(panicked.is_err());
    assert!(mark(|| "after".to_string()).is_some(), "a card built after the failed one is known by its name");
}

#[test]
fn a_building_inside_a_building_gives_the_flag_back_as_it_found_it() {
    let (inner, outer) = unnamed(|| {
        let inner = unnamed(|| mark(|| "inner".to_string()));
        (inner, mark(|| "outer".to_string()))
    });
    assert!(inner.is_none() && outer.is_none(), "still unnamed after an inner building ended");
}
