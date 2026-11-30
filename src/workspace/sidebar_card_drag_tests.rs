//! When the card of a row of the list may show (`card_may_show`, b4494): not while a tab is carried, and again once it is let go. Logic only: where the card stands and how big it is are the window's.

use super::*;

#[test]
fn a_rows_card_goes_as_a_carry_begins_and_may_come_back_when_it_is_over() {
    assert!(card_may_show(false, false, false), "a row at rest may have its card");
    assert!(!card_may_show(false, false, true), "a tab is carried: the card does not stay over the list under its ghost");
    assert!(card_may_show(false, false, false), "the carry is over: the card may show again");
}

#[test]
fn what_kept_the_card_away_before_the_carry_still_does() {
    assert!(!card_may_show(true, false, false), "a name is typed in the row");
    assert!(!card_may_show(false, true, false), "a menu of the tabs is open");
    assert!(!card_may_show(true, true, true), "all three at once");
}
