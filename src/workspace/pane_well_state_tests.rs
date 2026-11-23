//! The chevron of a tab's pane well (`b3340`): when a row has one. The rule is one function of three facts and needs no window.

use super::each_rows::has_chevron;

#[test]
fn a_tab_of_several_panes_has_the_chevron_under_the_pointer_and_while_its_well_is_open_and_not_at_rest() {
    assert!(!has_chevron(3, false, false), "at rest the row is as it was: no chevron");
    assert!(has_chevron(3, true, false), "the pointer is on the row");
    assert!(has_chevron(2, false, true), "an open well keeps its chevron, as the heading of a fold does, so that the way to put the panes away is in sight");
    assert!(has_chevron(2, true, true));
}

#[test]
fn a_tab_of_one_pane_has_nothing_to_open_and_so_no_chevron_whatever_the_pointer_does() {
    for (pointed, open) in [(false, false), (true, false), (false, true), (true, true)] {
        assert!(!has_chevron(1, pointed, open), "one pane, pointed {pointed}, open {open}");
        assert!(!has_chevron(0, pointed, open), "no pane, pointed {pointed}, open {open}");
    }
}
